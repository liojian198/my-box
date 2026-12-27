use crate::{
    calculate::{self, Cpu, Rates},
    platform::{self, Query, Reading, Result},
    Availability::{self, Failed, Timeout, Unsupported, Warming},
    Batch, Metric, MetricSample,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{sleep_until, Instant},
};

const PERIOD: Duration = Duration::from_millis(500);
#[cfg(test)]
mod tests;
const REGULAR: Duration = Duration::from_millis(150);
const SLOW: Duration = Duration::from_secs(5);
const FAST: [Query; 4] = [Query::Cpu, Query::Ram, Query::Network, Query::Disk];
const GPU: [Metric; 3] = [Metric::Gpu, Metric::Vram, Metric::GpuTemp];

/// 本次运行的匿名诊断。超时读取按任务计，影响轮次按来源和发布轮次计。
#[derive(Default, Clone, Debug)]
pub struct Diagnostics {
    pub planned: u64,
    pub published: u64,
    pub missed: u64,
    pub last_seq: u64,
    pub timeouts: BTreeMap<String, u64>,
    pub affected: BTreeMap<String, u64>,
    pub failures: BTreeMap<String, u64>,
    pub started_at: u64,
    pub published_at: u64,
    pub schedule_lag: Duration,
}

type Latest = Option<Arc<Batch>>;
/// 每个订阅只保留最新一批，慢读不会阻塞其他订阅或采集。
pub struct Subscription {
    rx: watch::Receiver<Latest>,
    last: Option<u64>,
    skipped: u64,
}
impl Subscription {
    pub fn skipped(&self) -> u64 {
        self.skipped
    }
    /// 第一批以订阅时的最新值为准。停采后返回 None。
    pub async fn recv(&mut self) -> Option<Arc<Batch>> {
        self.rx.changed().await.ok()?;
        let batch = self.rx.borrow_and_update().clone()?;
        if let Some(last) = self.last {
            self.skipped += batch.seq.saturating_sub(last + 1);
        }
        self.last = Some(batch.seq);
        Some(batch)
    }
}

type Sender = mpsc::UnboundedSender<Event>;
type Probe = Arc<dyn Fn(Query, u64, Sender) -> bool + Send + Sync>;
enum Event {
    Started(Query, u64, Instant),
    Completed(Query, u64, Result<Reading>),
}

fn native_probe() -> Probe {
    // 每个槽最多一个阻塞任务。旧运行结束时只留下忙标志和系统调用，
    // 避免等待卡死驱动，也不占用 Tokio 的阻塞线程池。
    let busy = Arc::new(Mutex::new(BTreeSet::new()));
    Arc::new(move |q, id, tx| {
        if !busy.lock().unwrap().insert(q.clone()) {
            return false;
        }
        let (slot, out, occupied) = (q.clone(), tx.clone(), busy.clone());
        let spawned = std::thread::Builder::new().spawn(move || {
            let _ = out.send(Event::Started(slot.clone(), id, Instant::now()));
            let result = platform::read(&slot);
            occupied.lock().unwrap().remove(&slot);
            let _ = out.send(Event::Completed(slot, id, result));
        });
        if spawned.is_err() {
            busy.lock().unwrap().remove(&q);
            let _ = tx.send(Event::Completed(q, id, Err(Failed)));
        }
        true
    })
}

struct Run {
    latest: watch::Sender<Latest>,
    task: JoinHandle<()>,
}
impl Drop for Run {
    fn drop(&mut self) {
        self.task.abort();
        self.latest.send_replace(None);
    }
}

/// 由单一宿主持有。创建及订阅在启用了时间驱动的 Tokio 运行时中完成。
pub struct MetricCollector {
    probe: Probe,
    run: Option<Run>,
    stats: Arc<Mutex<Diagnostics>>,
}
impl Default for MetricCollector {
    fn default() -> Self {
        Self::new()
    }
}
impl MetricCollector {
    pub fn new() -> Self {
        Self {
            probe: native_probe(),
            run: None,
            stats: Default::default(),
        }
    }
    pub fn diagnostics(&self) -> Diagnostics {
        self.stats.lock().unwrap().clone()
    }
    /// 首次订阅创建采集周期。后续订阅复用该周期。
    pub fn subscribe(&mut self) -> Subscription {
        if self.run.is_none() {
            self.stats = Default::default();
            let (latest, _) = watch::channel(None);
            let worker = Worker::new(self.probe.clone());
            let task = tokio::spawn(worker.collect(latest.clone(), self.stats.clone()));
            self.run = Some(Run { latest, task });
        }
        let mut rx = self.run.as_ref().unwrap().latest.subscribe();
        if rx.borrow().is_some() {
            rx.mark_changed()
        }
        Subscription {
            rx,
            last: None,
            skipped: 0,
        }
    }
    /// 等待协调器退出，停止所有订阅。重启时使用新的来源号与基线。
    pub async fn stop(&mut self) {
        if let Some(mut run) = self.run.take() {
            run.task.abort();
            let result = (&mut run.task).await;
            if let Err(err) = result {
                if err.is_panic() {
                    std::panic::resume_unwind(err.into_panic())
                }
            }
        }
    }
}
fn utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(crate::model::MAX_SAFE as u128) as u64
}

struct Pending {
    id: u64,
    deadline: Option<Instant>,
}
struct Worker {
    probe: Probe,
    generation: u64,
    token: u64,
    observations: u64,
    gpu_ids: BTreeMap<String, u64>,
    no_card: Availability,
    pending: BTreeMap<Query, Pending>,
    slow: BTreeMap<Query, MetricSample>,
    cpu: Cpu,
    rates: [Rates; 2],
    diag: Diagnostics,
}

impl Worker {
    fn new(probe: Probe) -> Self {
        static RUN: AtomicU64 = AtomicU64::new(1);
        Self {
            probe,
            generation: RUN.fetch_add(1, Ordering::Relaxed),
            token: 0,
            observations: 0,
            gpu_ids: Default::default(),
            no_card: Warming,
            pending: Default::default(),
            slow: Default::default(),
            cpu: Default::default(),
            rates: Default::default(),
            diag: Default::default(),
        }
    }

    fn key(&self, q: &Query) -> String {
        match q {
            Query::Cpu => "cpu".into(),
            Query::Ram => "ram".into(),
            Query::Network => "network".into(),
            Query::Disk => "disk".into(),
            Query::Cards => "cards".into(),
            Query::Sensor(m, id) => format!(
                "{m:?}-{}",
                self.gpu_ids.get(id).copied().unwrap_or_default()
            ),
        }
    }
    fn sample(
        &mut self,
        m: Metric,
        source: &str,
        at: u64,
        v: Result<platform::Sensor>,
    ) -> MetricSample {
        self.observations += 1;
        let (availability, value, memory_kind) = match v {
            Ok((n, k)) if m.accepts(n) && (m == Metric::Vram) == k.is_some() => {
                (Availability::Ok, Some(n), k)
            }
            Ok(_) | Err(Availability::Ok) => (Failed, None, None),
            Err(status) => (status, None, None),
        };
        MetricSample {
            sample_id: format!("{}-{}", self.generation, self.observations),
            metric_name: m,
            source: format!("{}-{source}", self.generation),
            sampled_at: at,
            unit: m.unit(),
            memory_kind,
            availability,
            value,
        }
    }

    fn regular(
        &mut self,
        q: &Query,
        r: Result<Reading>,
        now: Instant,
        at: u64,
        out: &mut Vec<MetricSample>,
    ) {
        let (metrics, source): (&[Metric], _) = match q {
            Query::Cpu => (&Metric::BASIC[0..1], "host"),
            Query::Ram => (&Metric::BASIC[1..2], "host"),
            Query::Network => (&Metric::BASIC[2..4], "net"),
            Query::Disk => (&Metric::BASIC[4..6], "disk"),
            _ => unreachable!(),
        };
        let i = usize::from(*q == Query::Disk);
        let values = match (q, r) {
            (Query::Cpu, Ok(Reading::Pair(b, t))) => [self.cpu.update(b, t), Err(Failed)],
            (Query::Ram, Ok(Reading::Pair(t, a))) => [calculate::ram(t, a), Err(Failed)],
            (Query::Network | Query::Disk, Ok(Reading::Devices(set))) => {
                self.rates[i].update(now, set)
            }
            (_, err) => {
                if *q == Query::Cpu {
                    self.cpu = Cpu::default()
                }
                if matches!(q, Query::Network | Query::Disk) {
                    self.rates[i] = Rates::default()
                }
                [Err(err.err().unwrap_or(Failed)); 2]
            }
        };
        if values[..metrics.len()]
            .iter()
            .any(|r| matches!(r, Err(Failed | Availability::Denied)))
        {
            *self.diag.failures.entry(self.key(q)).or_default() += 1;
        }
        for (m, value) in metrics.iter().zip(values) {
            out.push(self.sample(*m, source, at, value.map(|v| (v, None))));
        }
    }

    fn start(&mut self, q: Query, tx: &Sender, deadline: Option<Instant>) {
        if self.pending.contains_key(&q) {
            return;
        }
        self.token += 1;
        if (self.probe)(q.clone(), self.token, tx.clone()) {
            self.pending.insert(
                q,
                Pending {
                    id: self.token,
                    deadline,
                },
            );
        }
    }
    fn slow_result(&mut self, q: Query, result: Result<Reading>, at: u64, tx: &Sender) {
        match q {
            Query::Cards => {
                let cards = match result {
                    Ok(Reading::Cards(ids)) => {
                        self.no_card = Unsupported;
                        ids
                    }
                    e => {
                        self.no_card = e.err().unwrap_or(Failed);
                        if matches!(self.no_card, Failed | Availability::Denied) {
                            *self.diag.failures.entry("cards".into()).or_default() += 1
                        }
                        vec![]
                    }
                };
                self.gpu_ids.retain(|k, _| cards.contains(k));
                for id in cards {
                    if !self.gpu_ids.contains_key(&id) {
                        self.token += 1;
                        self.gpu_ids.insert(id, self.token);
                    }
                }
                let keep = |key: &Query| match key {
                    Query::Sensor(m, id) if *m != Metric::CpuTemp => self.gpu_ids.contains_key(id),
                    _ => true,
                };
                self.pending.retain(|k, _| keep(k));
                self.slow.retain(|k, _| keep(k));
                for k in self.sensor_keys() {
                    if !self.slow.contains_key(&k) {
                        self.start(k, tx, None)
                    }
                }
            }
            Query::Sensor(m, ref id) => {
                let source = if m == Metric::CpuTemp {
                    "host".into()
                } else {
                    let Some(n) = self.gpu_ids.get(id) else {
                        return;
                    };
                    format!("gpu{n}")
                };
                let v = result.and_then(|r| {
                    if let Reading::Sensor(v) = r {
                        Ok(v)
                    } else {
                        Err(Failed)
                    }
                });
                let s = self.sample(m, &source, at, v);
                if matches!(s.availability, Failed | Availability::Denied) {
                    *self.diag.failures.entry(self.key(&q)).or_default() += 1;
                }
                self.slow.insert(q, s);
            }
            _ => unreachable!(),
        }
    }
    fn sensor_keys(&self) -> Vec<Query> {
        let mut keys = vec![Query::Sensor(Metric::CpuTemp, String::new())];
        for card in self.gpu_ids.keys() {
            keys.extend(GPU.map(|m| Query::Sensor(m, card.clone())));
        }
        keys
    }

    fn expire_slow(&mut self, tx: &Sender) {
        let now = Instant::now();
        let expired: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, v)| v.deadline.is_some_and(|d| d <= now))
            .map(|(q, _)| q.clone())
            .collect();
        for q in expired {
            if self.pending.remove(&q).is_some() {
                *self.diag.timeouts.entry(self.key(&q)).or_default() += 1;
                self.slow_result(q, Err(Timeout), utc(), tx);
            }
        }
    }
    fn add_slow(&mut self, tx: &Sender, out: &mut Vec<MetricSample>) {
        for q in self.sensor_keys() {
            if !self.slow.contains_key(&q) {
                self.slow_result(q.clone(), Err(Warming), utc(), tx);
            }
            let s = &self.slow[&q];
            if s.availability == Timeout {
                *self.diag.affected.entry(self.key(&q)).or_default() += 1
            }
            out.push(s.clone());
        }
        if self.gpu_ids.is_empty() {
            if self.no_card == Timeout {
                *self.diag.affected.entry("cards".into()).or_default() += 1
            }
            for m in GPU {
                out.push(self.sample(m, "probe", utc(), Err(self.no_card)))
            }
        }
    }

    async fn collect(mut self, latest: watch::Sender<Latest>, stats: Arc<Mutex<Diagnostics>>) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut next = Instant::now();
        loop {
            // 对调度滞后按计划时间计数，不补发错过的轮次。
            let now = Instant::now();
            let skipped =
                (now.saturating_duration_since(next).as_millis() / PERIOD.as_millis()) as u64;
            self.diag.missed += skipped;
            self.diag.planned += skipped + 1;
            next += Duration::from_millis(skipped * 500);
            self.diag.schedule_lag = now.saturating_duration_since(next);
            self.diag.started_at = utc();
            let cutoff = next + REGULAR;
            next += PERIOD;
            self.expire_slow(&tx);
            let mut waiting = BTreeSet::from(FAST);
            if now < cutoff {
                for query in FAST {
                    self.start(query, &tx, None)
                }
            }
            self.start(Query::Cards, &tx, None);
            for query in self.sensor_keys() {
                self.start(query, &tx, None)
            }
            let mut samples = Vec::new();
            let mut completed = None;
            let mut published = false;
            loop {
                self.expire_slow(&tx);
                if !published && (waiting.is_empty() || Instant::now() >= cutoff) {
                    let at = utc();
                    for q in std::mem::take(&mut waiting) {
                        let key = self.key(&q);
                        if self.pending.remove(&q).is_some() {
                            *self.diag.timeouts.entry(key.clone()).or_default() += 1;
                        }
                        *self.diag.affected.entry(key).or_default() += 1;
                        self.regular(&q, Err(Timeout), Instant::now(), at, &mut samples);
                    }
                    self.add_slow(&tx, &mut samples);
                    self.diag.published += 1;
                    self.diag.last_seq = self.diag.published;
                    self.diag.published_at = utc();
                    *stats.lock().unwrap() = self.diag.clone();
                    let b = Batch {
                        seq: self.diag.last_seq,
                        completed_at: completed.unwrap_or(at),
                        samples: std::mem::take(&mut samples),
                    };
                    latest.send_replace(Some(Arc::new(b)));
                    published = true;
                }
                if published && Instant::now() >= next {
                    break;
                }
                let mut wake = if published { next } else { cutoff };
                for p in self.pending.values() {
                    if let Some(deadline) = p.deadline {
                        wake = wake.min(deadline)
                    }
                }
                tokio::select! {
                    biased;
                    _=sleep_until(wake)=>continue,
                    Some(event)=rx.recv()=>{
                        let now=Instant::now();
                        match event{
                            Event::Started(q,id,start)=>{
                                if !FAST.contains(&q){
                                    if let Some(p)=self.pending.get_mut(&q).filter(|p|p.id==id){
                                        p.deadline=Some(start+SLOW);
                                    }
                                }
                            }
                            Event::Completed(q,id,result)=>{
                                let Some(p)=self.pending.get(&q).filter(|p|p.id==id) else {continue};
                                if p.deadline.is_some_and(|d|d<=now){continue}
                                let at=utc();
                                if FAST.contains(&q){
                                    if now>=cutoff {continue}
                                    waiting.remove(&q);
                                    self.pending.remove(&q);
                                    self.regular(&q,result,now,at,&mut samples);
                                    completed=Some(at);
                                }else{
                                    self.pending.remove(&q);
                                    self.slow_result(q,result,at,&tx);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

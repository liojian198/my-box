use crate::{audio::*, model::*, store::Store, trust::DeviceTrust};
use phonebox_metrics::Batch;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::{
    sync::{mpsc, watch},
    time::{Duration, Instant},
};
pub type Shared = Arc<Mutex<SessionHub>>;

pub struct Link {
    pub sid: String,
    pub pair: String,
    pub events: mpsc::Receiver<Value>,
    pub latest: watch::Receiver<Option<Arc<Batch>>>,
    pub closed: watch::Receiver<Option<Fault>>,
    last: u64,
    revision: u64,
    device: Value,
    output: Value,
}
struct Peer {
    session: PanelSession,
    events: mpsc::Sender<Value>,
    closed: watch::Sender<Option<Fault>>,
    alias: String,
    last_batch: u64,
}

impl Link {
    pub fn initial(&mut self) -> Outcome<Value> {
        let batch = self
            .latest
            .borrow_and_update()
            .clone()
            .ok_or("unavailable")?;
        self.last = batch.seq;
        Ok(
            json!({"type":"snapshot","sessionId":self.sid,"revision":self.revision,"state":{"device":self.device,"batch":*batch,"output":self.output}}),
        )
    }
    pub fn delta(&mut self, changes: Value) -> Value {
        let base = self.revision;
        self.revision += 1;
        if let Some(device) = changes.get("device") {
            self.device = device.clone()
        }
        if let Some(output) = changes.get("output") {
            self.output = output.clone()
        }
        json!({"type":"delta","sessionId":self.sid,"base":base,"revision":self.revision,"changes":changes})
    }
    pub fn metrics(&mut self) -> Option<Value> {
        let b = self.latest.borrow_and_update().clone()?;
        if b.seq <= self.last {
            return None;
        }
        self.last = b.seq;
        Some(self.delta(json!({"batch":*b})))
    }
}
pub struct SessionHub {
    pub trust: DeviceTrust,
    pub audio: AudioControl,
    peers: HashMap<String, Peer>,
    latest: watch::Sender<Option<Arc<Batch>>>,
    queue: mpsc::Sender<AudioCommand>,
    pub stopped: bool,
    pub diagnostics: mpsc::Sender<Value>,
}
impl SessionHub {
    pub fn new(
        store: Store,
        diagnostics: mpsc::Sender<Value>,
    ) -> (Shared, mpsc::Receiver<AudioCommand>) {
        let (queue, rx) = mpsc::channel(128);
        (
            Arc::new(Mutex::new(Self {
                trust: DeviceTrust::new(store),
                audio: AudioControl::default(),
                peers: HashMap::new(),
                latest: watch::channel(None).0,
                queue,
                stopped: false,
                diagnostics,
            })),
            rx,
        )
    }
    pub fn publish(&self, b: Arc<Batch>) -> bool {
        if self.stopped || b.validate().is_err() {
            return false;
        }
        let _ = self
            .diagnostics
            .try_send(json!({"event":"sample","batch":b.seq,"completedAt":b.completed_at}));
        self.latest.send_replace(Some(b));
        true
    }
    pub fn attach(&mut self, key: &str, resumed: bool) -> Outcome<Link> {
        if self.stopped || self.latest.borrow().is_none() {
            return Err("unavailable");
        }
        let device = self
            .trust
            .store
            .data
            .devices
            .get(key)
            .ok_or("revoked")?
            .device();
        self.close(key, "replaced");
        let sid = id();
        let t = Instant::now();
        let session = PanelSession {
            session_id: sid.clone(),
            pairing_id: key.into(),
            state: Phase::Syncing,
            revision: 0,
            counters: Counters {
                restore: resumed as u64,
                ..Default::default()
            },
            sent_count: 0,
            last_heartbeat_at: t,
            last_valid_at: t,
            high_water: 0,
        };
        let (events, rx) = mpsc::channel(64);
        let (closed, done) = watch::channel(None);
        let alias = id();
        let _ = self
            .diagnostics
            .try_send(json!({"event":if resumed{"resume"}else{"connect"},"session":alias}));
        self.peers.insert(
            key.into(),
            Peer {
                session,
                events,
                closed,
                alias,
                last_batch: 0,
            },
        );
        Ok(Link {
            sid,
            pair: key.into(),
            events: rx,
            latest: self.latest.subscribe(),
            closed: done,
            last: 0,
            revision: 0,
            device,
            output: json!(self.audio.output),
        })
    }
    pub fn sent(&mut self, link: &Link, v: &Value) {
        if let Some(p) = self
            .peers
            .get_mut(&link.pair)
            .filter(|p| p.session.session_id == link.sid)
        {
            let s = &mut p.session;
            s.state = Phase::Live;
            s.revision = link.revision;
            let b = v
                .pointer("/changes/batch/seq")
                .or_else(|| v.pointer("/state/batch/seq"))
                .and_then(Value::as_u64);
            if let Some(n) = b {
                if p.last_batch > 0 {
                    s.counters.skipped += n.saturating_sub(p.last_batch + 1)
                }
                p.last_batch = n;
                s.sent_count += 1;
                let _=self.diagnostics.try_send(json!({"event":"sent","session":p.alias,"batch":n,"time":now(),"sentCount":s.sent_count,"skipped":s.counters.skipped}));
            }
        }
    }
    pub fn valid(&mut self, key: &str, sid: &str, heartbeat: bool) -> Outcome<()> {
        let s = &mut self.peers.get_mut(key).ok_or("revoked")?.session;
        if s.session_id != sid || s.state != Phase::Live {
            return Err("invalid");
        }
        s.last_valid_at = Instant::now();
        if heartbeat {
            s.last_heartbeat_at = s.last_valid_at
        };
        Ok(())
    }
    pub fn stale(&self, key: &str) -> bool {
        self.peers
            .get(key)
            .is_none_or(|p| p.session.last_valid_at.elapsed() >= Duration::from_secs(15))
    }
    pub fn disconnect(&mut self, key: &str, sid: &str) {
        if self
            .peers
            .get(key)
            .is_some_and(|p| p.session.session_id == sid)
        {
            self.close(key, "closed")
        }
    }
    pub fn close(&mut self, key: &str, reason: Fault) {
        if let Some(mut p) = self.peers.remove(key) {
            self.audio.clear_session(&p.session.session_id);
            p.session.state = Phase::Closed;
            p.session.counters.disconnect += 1;
            p.closed.send_replace(Some(reason));
            let c = p.session.counters;
            let _=self.diagnostics.try_send(json!({"event":"disconnect","session":p.alias,"sent":p.session.sent_count,"skipped":c.skipped,"denied":c.denied,"timeout":c.timeout,"failed":c.failed,"restored":c.restore}));
        }
    }
    pub fn shutdown(&mut self) {
        self.stopped = true;
        self.trust.invalidate("expired");
        for key in self.peers.keys().cloned().collect::<Vec<_>>() {
            self.close(&key, "closed")
        }
    }
    fn notify(&mut self, key: &str, v: Value) {
        if self
            .peers
            .get(key)
            .is_some_and(|p| p.events.try_send(v).is_err())
        {
            self.close(key, "overflow")
        }
    }
    pub fn update(&mut self, key: &str, rev: u64, grant: Option<Grant>) -> Outcome<()> {
        if let Some(p) = self.trust.update(key, rev, grant)? {
            self.notify(key, json!({"device":p.device()}))
        } else {
            self.close(key, "revoked")
        }
        Ok(())
    }
    fn broadcast(&mut self) {
        let v = json!({"output":self.audio.output});
        for key in self.peers.keys().cloned().collect::<Vec<_>>() {
            self.notify(&key, v.clone());
        }
    }
    fn allowed(&self, c: &AudioCommand) -> Outcome<()> {
        if self.stopped || self.trust.store.damaged {
            return Err("denied");
        }
        let peer = self.peers.get(&c.pairing_id).ok_or("denied")?;
        let p = self
            .trust
            .store
            .data
            .devices
            .get(&c.pairing_id)
            .ok_or("denied")?;
        permit(c, p, &peer.session.session_id, self.audio.output.as_ref())
    }
    pub fn control(&mut self, c: AudioCommand) {
        let key = &c.pairing_id;
        let Some(peer) = self
            .peers
            .get_mut(key)
            .filter(|p| p.session.session_id == c.origin_session_id)
        else {
            return;
        };
        let v = match self.audio.begin(&c, &mut peer.session.high_water) {
            Ok(None) => match self.allowed(&c) {
                Ok(()) if self.queue.try_send(c.clone()).is_ok() => return,
                Ok(()) => self.audio.finish(&c, Err("unavailable")),
                Err(e) => self.audio.finish(&c, Err(e)),
            },
            Ok(Some(v)) => v,
            Err(e) => json!({"status":e}),
        };
        self.result(&c, v);
    }
    fn result(&mut self, c: &AudioCommand, mut v: Value) {
        if let Some(p) = self
            .peers
            .get_mut(&c.pairing_id)
            .filter(|p| p.session.session_id == c.origin_session_id)
        {
            let ctr = &mut p.session.counters;
            match v["status"].as_str() {
                Some("denied") => ctr.denied += 1,
                Some("timeout") => ctr.timeout += 1,
                Some("failed" | "unavailable") => ctr.failed += 1,
                _ => (),
            }
            let _=self.diagnostics.try_send(json!({"event":"control","session":p.alias,"commandSeq":c.command_seq,"status":v["status"],"revision":v.pointer("/output/revision"),"time":now()}));
            v["type"] = json!("result");
            v["requestId"] = json!(c.request_id);
            v["sessionId"] = json!(c.origin_session_id);
            self.notify(&c.pairing_id, v)
        }
    }
}

/// 单一后台任务持有音频后端，阻塞平台调用不持有会话锁。
pub async fn audio_worker<B: Backend>(
    shared: Shared,
    mut rx: mpsc::Receiver<AudioCommand>,
    mut backend: B,
) {
    let mut poll = tokio::time::interval(Duration::from_millis(500));
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let cmd = tokio::select! {c=rx.recv()=>match c{Some(c)=>Some(c),None=>return},_=poll.tick()=>None};
        let state = shared.clone();
        if state.lock().unwrap().stopped {
            return;
        }
        let work = tokio::task::spawn_blocking(move || {
            let r = if let Some(c) = &cmd {
                let check = state.lock().unwrap().allowed(c);
                check.and_then(|_| backend.access(Some((&c.output_id, c.action))))
            } else {
                backend.access(None)
            };
            let refresh = if cmd.is_some() && r.is_err() {
                Some(backend.access(None).ok())
            } else {
                None
            };
            (backend, cmd, r, refresh)
        })
        .await;
        let Ok((next, c, r, refresh)) = work else {
            shared.lock().unwrap().shutdown();
            return;
        };
        backend = next;
        let mut hub = shared.lock().unwrap();
        if let Some(c) = c {
            let result = hub.audio.finish(&c, r);
            if result["status"] == "ok" || refresh.is_some_and(|x| hub.audio.observe(x, false)) {
                hub.broadcast()
            }
            hub.result(&c, result);
        } else if hub.audio.observe(r.ok(), false) {
            hub.broadcast()
        }
    }
}
#[cfg(test)]
mod tests;

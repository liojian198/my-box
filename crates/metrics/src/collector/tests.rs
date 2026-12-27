use super::*;
use crate::MemoryKind;
use std::sync::atomic::AtomicUsize;

fn fake(delay: impl Fn(&Query, usize) -> u64 + Send + Sync + 'static) -> MetricCollector {
    let calls = Mutex::new(BTreeMap::new());
    let probe: Probe = Arc::new(move |q, id, tx| {
        let mut calls = calls.lock().unwrap();
        let count = calls.entry(q.clone()).or_insert(0usize);
        *count += 1;
        let n = *count;
        let millis = delay(&q, n);
        if millis == u64::MAX {
            return false;
        }
        tx.send(Event::Started(q.clone(), id, Instant::now()))
            .unwrap();
        tokio::spawn(async move {
            if millis == u64::MAX - 1 {
                let _ = tx.send(Event::Completed(q, id, Err(Availability::Denied)));
                return;
            }
            if millis != 0 {
                tokio::time::sleep(Duration::from_millis(millis)).await
            }
            let r = match &q {
                Query::Cpu => Reading::Pair(n as u64, 2 * n as u64),
                Query::Ram => Reading::Pair(100, n as u64),
                Query::Network | Query::Disk => {
                    Reading::Devices(BTreeMap::from([("sensitive".into(), (1, 2))]))
                }
                Query::Cards => Reading::Cards(vec!["secret".into()]),
                Query::Sensor(m, _) => {
                    Reading::Sensor((n as f64, (*m == Metric::Vram).then_some(MemoryKind::Shared)))
                }
            };
            let _ = tx.send(Event::Completed(q, id, Ok(r)));
        });
        true
    });
    MetricCollector {
        probe,
        run: None,
        stats: Default::default(),
    }
}
fn get(b: &Batch, m: Metric) -> &MetricSample {
    b.samples.iter().find(|s| s.metric_name == m).unwrap()
}

#[tokio::test(start_paused = true)]
async fn early_close() {
    let mut c = fake(|_, _| 20);
    let start = Instant::now();
    let mut rx = c.subscribe();
    let first = rx.recv().await.unwrap();
    assert_eq!(start.elapsed(), Duration::from_millis(20));
    assert_eq!(get(&first, Metric::Cpu).availability, Warming);
    let b = rx.recv().await.unwrap();
    assert_eq!(get(&b, Metric::Cpu).value, Some(50.));
    assert_eq!(get(&b, Metric::Vram).memory_kind, Some(MemoryKind::Shared));
    assert!(!serde_json::to_string(&b.samples)
        .unwrap()
        .contains("secret"));
    b.validate().unwrap();
    c.stop().await;
}
#[tokio::test(start_paused = true)]
async fn deadline_wins_tie() {
    let mut c = fake(|q, _| if q == &Query::Disk { 150 } else { 20 });
    let start = Instant::now();
    let mut rx = c.subscribe();
    let b = rx.recv().await.unwrap();
    assert_eq!(start.elapsed(), REGULAR);
    assert_eq!(get(&b, Metric::DiskRead).availability, Timeout);
    assert_eq!(get(&b, Metric::DiskWrite).value, None);
    assert_eq!(get(&b, Metric::Ram).availability, Availability::Ok);
    assert_eq!(c.diagnostics().timeouts["disk"], 1);
}
#[tokio::test(start_paused = true)]
async fn isolate_temperature() {
    let mut c = fake(|q, n| {
        if matches!(q, Query::Sensor(Metric::GpuTemp, _)) && n == 2 {
            5500
        } else {
            10
        }
    });
    let mut rx = c.subscribe();
    rx.recv().await.unwrap();
    let b = rx.recv().await.unwrap();
    let first = get(&b, Metric::GpuTemp).clone();
    assert_eq!(first.value, Some(1.));
    for _ in 0..9 {
        let b = rx.recv().await.unwrap();
        assert_eq!(first.sample_id, get(&b, Metric::GpuTemp).sample_id);
        assert_eq!(first.sampled_at, get(&b, Metric::GpuTemp).sampled_at);
    }
    let b = rx.recv().await.unwrap();
    assert_eq!(get(&b, Metric::GpuTemp).availability, Timeout);
    assert!(get(&b, Metric::Gpu).value.unwrap() > 1.);
    assert!(get(&b, Metric::Vram).value.unwrap() > 1.);
}
#[tokio::test(start_paused = true)]
async fn busy_does_not_count_twice() {
    let mut c = fake(|q, n| match (q, n) {
        (Query::Cpu, 1) => 700,
        (Query::Cpu, 2) => u64::MAX,
        _ => 20,
    });
    let mut rx = c.subscribe();
    for _ in 0..2 {
        assert_eq!(
            get(&rx.recv().await.unwrap(), Metric::Cpu).availability,
            Timeout
        );
    }
    assert_eq!(c.diagnostics().timeouts["cpu"], 1);
    assert_eq!(c.diagnostics().affected["cpu"], 2);
    assert_eq!(
        get(&rx.recv().await.unwrap(), Metric::Cpu).availability,
        Warming
    );
    assert_eq!(get(&rx.recv().await.unwrap(), Metric::Cpu).value, Some(50.));
}
#[tokio::test(start_paused = true)]
async fn late_result_cannot_overwrite() {
    let mut c = fake(|q, n| if q == &Query::Ram && n == 1 { 510 } else { 20 });
    let mut rx = c.subscribe();
    let b = rx.recv().await.unwrap();
    assert_eq!(get(&b, Metric::Ram).availability, Timeout);
    let newer = rx.recv().await.unwrap();
    assert_eq!(get(&newer, Metric::Ram).value, Some(98.));
    assert_eq!(get(&b, Metric::Ram).value, None);
    c.stop().await;
    let mut c = fake(|q, n| {
        if matches!(q, Query::Network | Query::Sensor(Metric::CpuTemp, _)) && n == 2 {
            u64::MAX - 1
        } else {
            15
        }
    });
    let mut sub = c.subscribe();
    sub.recv().await.unwrap();
    let denied = sub.recv().await.unwrap();
    assert_eq!(
        get(&denied, Metric::NetUp).availability,
        Availability::Denied
    );
    assert_eq!(
        get(&denied, Metric::CpuTemp).availability,
        Availability::Denied
    );
    assert_eq!(
        get(&denied, Metric::DiskRead).availability,
        Availability::Ok
    );
    let next = sub.recv().await.unwrap();
    assert_eq!(get(&next, Metric::NetUp).availability, Warming);
    assert_eq!(
        get(&sub.recv().await.unwrap(), Metric::NetUp).availability,
        Availability::Ok
    );
    assert_eq!(c.diagnostics().failures["network"], 1);
}
#[tokio::test(start_paused = true)]
async fn stop_detaches_blocked_task() {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let mut c = fake(move |q, _| {
        if q == &Query::Cpu && seen.fetch_add(1, Ordering::SeqCst) == 0 {
            90000
        } else {
            1
        }
    });
    let mut old = c.subscribe();
    let b = old.recv().await.unwrap();
    let start = Instant::now();
    c.stop().await;
    assert_eq!(start.elapsed(), Duration::ZERO);
    assert!(old.recv().await.is_none());
    let mut fresh = c.subscribe();
    let new = fresh.recv().await.unwrap();
    assert_eq!(new.seq, 1);
    assert_ne!(new.samples[0].source, b.samples[0].source);
    assert_eq!(get(&new, Metric::Cpu).availability, Warming);
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

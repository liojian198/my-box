use phonebox_metrics::{Availability, Metric, MetricCollector};
use std::{sync::Arc, time::Duration};

#[tokio::test]
async fn shared_sampling() {
    let mut collector = MetricCollector::new();
    let mut a = collector.subscribe();
    let mut b = collector.subscribe();
    let (first, second) = tokio::join!(a.recv(), b.recv());
    let first = first.unwrap();
    assert!(Arc::ptr_eq(&first, &second.unwrap()));
    assert!(first.validate().is_ok());
    for _ in 0..2 {
        let mut late = collector.subscribe();
        assert_eq!(late.recv().await.unwrap().seq, first.seq);
    }
    collector.stop().await;
}
#[tokio::test]
async fn slow_receiver_skips() {
    let mut collector = MetricCollector::default();
    let mut a = collector.subscribe();
    let mut b = collector.subscribe();
    let start = b.recv().await.unwrap().seq;
    loop {
        if a.recv().await.unwrap().seq >= start + 2 {
            break;
        }
    }
    let end = b.recv().await.unwrap().seq;
    assert_eq!(b.skipped(), end - start - 1);
    assert!(b.skipped() > 0);
    collector.stop().await;
}
#[tokio::test]
async fn missing_source_and_recovery() {
    let mut c = MetricCollector::new();
    let mut rx = c.subscribe();
    let first = rx.recv().await.unwrap();
    let cpu = first
        .samples
        .iter()
        .find(|s| s.metric_name == Metric::Cpu)
        .unwrap();
    assert_ne!(cpu.availability, Availability::Ok);
    assert_eq!(cpu.value, None);
    let mut fault = (*first).clone();
    let ram = fault
        .samples
        .iter_mut()
        .find(|s| s.metric_name == Metric::Ram)
        .unwrap();
    ram.availability = Availability::Failed;
    ram.value = None;
    fault.validate().unwrap();
    let next = tokio::time::timeout(Duration::from_secs(3), rx.recv())
        .await
        .unwrap()
        .unwrap();
    next.validate().unwrap();
    assert!(next.seq > first.seq);
    assert!(next
        .samples
        .iter()
        .any(|s| s.metric_name == Metric::Ram && s.availability == Availability::Ok));
    c.stop().await;
    assert!(rx.recv().await.is_none());
}

//! 本机运行示例，默认输出 6 批。--verify 启用预热和固定十分钟观察窗。
use phonebox_metrics::{Availability, Metric, MetricCollector};
use std::time::Duration;
use tokio::time::{timeout_at, Instant};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), &'static str> {
    let verify = match std::env::args().nth(1).as_deref() {
        Some("--verify") => true,
        None => false,
        _ => return Err("仅接受 --verify"),
    };
    let mut c = MetricCollector::new();
    let mut sub = c.subscribe();
    // 以同一运行的计划起点划窗，禁止为凑够批数延长测量。
    let start = Instant::now() + Duration::from_secs(if verify { 60 } else { 0 });
    let end = start + Duration::from_secs(if verify { 600 } else { 3 });
    let mut received = 0u64;
    let mut missing = 0u64;
    let mut prior = 0;
    while let Ok(event) = timeout_at(end, sub.recv()).await {
        let batch = event.ok_or("采集提前结束")?;
        let now = Instant::now();
        if now < start {
            prior = batch.seq;
            continue;
        }
        if now >= end {
            break;
        }
        batch.validate()?;
        received += 1;
        if batch
            .samples
            .iter()
            .any(|s| Metric::BASIC.contains(&s.metric_name) && s.availability != Availability::Ok)
        {
            missing += 1;
        }
        println!("批次 {} 完成 {}", batch.seq, batch.completed_at);
        for s in &batch.samples {
            println!(
                "{} {:?} {} {:?} {:?} {} {:?}",
                s.source,
                s.metric_name,
                s.sampled_at,
                s.availability,
                s.value,
                s.unit,
                s.memory_kind
            );
        }
    }
    c.stop().await;
    let diag = c.diagnostics();
    let expected: u64 = if verify { 1200 } else { 6 };
    let published = diag.last_seq.saturating_sub(prior);
    println!("计划 {expected} 发布 {published} 收到 {received} 漏轮 {} 基础项缺失批次 {missing} 运行统计 {diag:?}",expected.saturating_sub(published));
    if received == 0 || (verify && (published != expected || received != published || missing != 0))
    {
        return Err("观察窗口不完整或基础项缺失");
    }
    Ok(())
}

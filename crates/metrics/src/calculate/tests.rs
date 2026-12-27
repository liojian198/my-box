use super::*;
use std::time::Duration;
fn set(n: u64) -> Counters {
    Counters::from([("a".into(), (n, 2 * n)), ("b".into(), (2 * n, n))])
}

#[test]
fn aggregate_cpu() {
    let mut c = Cpu::default();
    assert_eq!(c.update(80, 200), Err(Warming));
    assert_eq!(c.update(180, 600), Ok(25.0));
    assert_eq!(c.update(100, 200), Err(Warming));
    assert_eq!(c.update(200, 210), Err(Failed));
    assert_eq!(c.update(1000, 10), Err(Failed));
}
#[test]
fn physical_ram() {
    assert_eq!(ram(200, 50), Ok(75.0));
    assert_eq!(ram(0, 0), Err(Failed));
    assert_eq!(ram(10, 11), Err(Failed));
}
#[test]
fn rates_per_direction() {
    let t = Instant::now();
    let d = Duration::from_millis(500);
    let mut rates = Rates::default();
    let _ = rates.update(t, set(1));
    let mut next = set(2);
    next.get_mut("a").unwrap().1 += 5;
    assert_eq!(rates.update(t + d, next.clone()), [Ok(6.), Ok(16.)]);
    assert_eq!(rates.update(t + d * 2, next), [Ok(0.); 2]);
}
#[test]
fn first_window() {
    assert_eq!(
        Rates::default().update(Instant::now(), set(1)),
        [Err(Warming); 2]
    )
}
#[test]
fn reset_and_replug() {
    let t = Instant::now();
    let mut r = Rates::default();
    let d = Duration::from_secs(1);
    let _ = r.update(t, set(10));
    let mut partial = set(11);
    partial.get_mut("b").unwrap().0 = 0;
    assert_eq!(r.update(t + d, partial), [Err(Warming), Ok(3.)]);
    assert_eq!(
        r.update(t + d * 2, Counters::from([("c".into(), (300, 500))])),
        [Err(Warming); 2]
    );
}
#[test]
fn invalid_window() {
    let t = Instant::now();
    let mut r = Rates::default();
    let _ = r.update(t, set(1));
    assert_eq!(r.update(t, set(2)), [Err(Warming); 2]);
    assert_eq!(r.update(t + Duration::from_secs(1), set(3)), [Ok(3.); 2]);
}

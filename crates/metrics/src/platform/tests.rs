use super::*;

#[test]
fn native_probe() {
    for q in [Query::Cpu, Query::Ram] {
        match read(&q) {
            Ok(Reading::Pair(total, available)) if q == Query::Ram => {
                assert!(total > 0 && available <= total)
            }
            Ok(Reading::Pair(busy, total)) => assert!(total > 0 && busy <= total),
            Err(Availability::Denied) => {}
            _ => panic!("无有效主机计数器"),
        }
    }
    for q in [Query::Network, Query::Disk] {
        match read(&q) {
            Ok(Reading::Devices(set)) => assert!(!set.is_empty()),
            Err(e) => assert!(matches!(e, Failed | Unsupported | Availability::Denied)),
            _ => panic!("设备集合类型错误"),
        }
    }
    if let Ok(Reading::Cards(cards)) = read(&Query::Cards) {
        for id in cards {
            for m in [Metric::Gpu, Metric::GpuTemp, Metric::Vram] {
                if let Ok(Reading::Sensor((v, k))) = read(&Query::Sensor(m, id.clone())) {
                    assert!(v.is_finite());
                    assert_eq!(m == Metric::Vram, k.is_some());
                }
            }
        }
    }
    if let Ok(Reading::Sensor((v, k))) = read(&Query::Sensor(Metric::CpuTemp, String::new())) {
        assert!(v.is_finite() && k.is_none());
    }
}
#[test]
fn filter() {
    assert!(connected(true, true, false));
    assert!(!connected(false, true, false));
    assert!(!connected(true, true, true));
    assert!(!connected(true, false, false));
}
#[test]
fn distinct_cards() {
    assert_eq!(distinct(vec!["b".into(), "a".into()]).unwrap(), ["a", "b"]);
    assert_eq!(distinct(vec!["b".into(), "b".into()]), Err(Failed));
    assert_eq!(distinct(vec![String::new()]), Err(Failed));
}
#[test]
fn denied() {
    let status = io_error(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "NEVER_LOG\n",
    ));
    assert_eq!(status, Availability::Denied);
    assert!(!format!("{status:?}").contains("NEVER_LOG"));
}
#[test]
fn driver_error() {
    assert_eq!(io_error(std::io::Error::other("private")), Failed)
}
#[test]
fn missing_temperature() {
    assert_eq!(io_error(std::io::ErrorKind::NotFound.into()), Unsupported)
}

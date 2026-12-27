use super::*;

fn batch() -> Batch {
    Batch {
        seq: 1,
        completed_at: 2,
        samples: Metric::BASIC
            .into_iter()
            .enumerate()
            .map(|(i, m)| MetricSample {
                sample_id: i.to_string(),
                source: "h".into(),
                sampled_at: 1,
                metric_name: m,
                unit: m.unit(),
                availability: Availability::Ok,
                value: Some(0.0),
                memory_kind: None,
            })
            .collect(),
    }
}
fn vram() -> MetricSample {
    MetricSample {
        sample_id: "6".into(),
        source: "g".into(),
        sampled_at: 1,
        metric_name: Metric::Vram,
        unit: "B",
        availability: Availability::Unsupported,
        value: None,
        memory_kind: None,
    }
}
#[test]
fn valid_batch() {
    let b = batch();
    assert!(b.validate().is_ok());
    let wire = serde_json::to_value(b).unwrap();
    assert_eq!(wire["samples"][2]["metricName"], "netUp");
    assert_eq!(wire["completedAt"], 2);
}
#[test]
fn rejects_duplicate() {
    let mut b = batch();
    let mut extra = b.samples[0].clone();
    extra.sample_id = "7".into();
    b.samples.push(extra);
    assert!(b.validate().is_err());
}
#[test]
fn rejects_missing_and_invalid_identifiers() {
    let mut b = batch();
    b.seq = MAX_SAFE + 1;
    assert!(b.validate().is_err());
    b.seq = 1;
    b.samples.pop();
    assert!(b.validate().is_err());
    let mut s = vram();
    s.source.clear();
    assert!(s.validate().is_err());
    s.source = "1".into();
    s.unit = "%";
    assert!(s.validate().is_err());
}
#[test]
fn invalid_values() {
    for n in [f64::NAN, f64::INFINITY, -0.1, 100.1] {
        let mut b = batch();
        b.samples[0].value = Some(n);
        assert!(b.validate().is_err());
    }
}
#[test]
fn absent_gpu() {
    let mut b = batch();
    b.samples.push(vram());
    assert!(b.validate().is_ok());
    assert!(serde_json::to_value(vram()).unwrap()["memoryKind"].is_null());
}
#[test]
fn valid_vram_needs_kind() {
    let mut s = vram();
    s.value = Some(20.0);
    assert!(s.validate().is_err());
    s.availability = Availability::Ok;
    assert!(s.validate().is_err());
    s.memory_kind = Some(MemoryKind::Shared);
    assert!(s.validate().is_ok());
    s.metric_name = Metric::Cpu;
    s.unit = "%";
    assert!(s.validate().is_err());
}

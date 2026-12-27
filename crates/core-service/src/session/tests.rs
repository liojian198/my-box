use super::*;
fn setup() -> (Shared, Link) {
    let mut store = Store::ephemeral(1).unwrap();
    store.data.devices.insert(
        "p".into(),
        Pairing {
            pairing_id: "p".into(),
            host_identity: store.data.host_id.clone(),
            panel_identity: id(),
            grant: Grant::default(),
            grant_revision: 0,
            credential_ref: crate::store::hash(b"c"),
        },
    );
    let (s, _) = SessionHub::new(store, mpsc::channel(1).0);
    let mut h = s.lock().unwrap();
    set(&h, 1);
    let mut l = h.attach("p", false).unwrap();
    let v = l.initial().unwrap();
    h.sent(&l, &v);
    drop(h);
    (s, l)
}
fn set(h: &SessionHub, n: u64) {
    h.latest.send_replace(Some(Arc::new(Batch {
        seq: n,
        completed_at: 0,
        samples: vec![],
    })));
}
#[test]
fn snapshot() {
    let (_s, mut l) = setup();
    let v = l.initial().unwrap();
    assert_eq!(v["state"]["device"]["grant"]["volume"], false);
    assert_eq!(v["revision"], 0)
}
#[test]
fn slow() {
    let (s, mut l) = setup();
    let mut h = s.lock().unwrap();
    set(&h, 2);
    set(&h, 3);
    let v = l.metrics().unwrap();
    h.sent(&l, &v);
    assert_eq!(h.peers["p"].session.counters.skipped, 1);
    assert!(l.metrics().is_none())
}
#[test]
fn permissions() {
    let (s, mut l) = setup();
    let mut h = s.lock().unwrap();
    h.update(
        "p",
        0,
        Some(Grant {
            volume: true,
            mute: false,
        }),
    )
    .unwrap();
    h.update("p", 1, Some(Grant::default())).unwrap();
    for rev in 1..=2 {
        let event = l.events.try_recv().unwrap();
        assert_eq!(l.delta(event)["changes"]["device"]["grantRevision"], rev)
    }
    h.update("p", 2, None).unwrap();
    assert_eq!(*l.closed.borrow(), Some("revoked"));
}
#[test]
fn refresh() {
    let (_s, mut l) = setup();
    l.delta(json!({"output":null}));
    assert_eq!(l.initial().unwrap()["revision"], 1)
}
#[tokio::test(start_paused = true)]
async fn heartbeat() {
    let (s, l) = setup();
    s.lock().unwrap().valid("p", &l.sid, true).unwrap();
    tokio::time::advance(Duration::from_secs(15)).await;
    assert!(s.lock().unwrap().stale("p"))
}
#[test]
fn replaced() {
    let (s, l) = setup();
    let mut h = s.lock().unwrap();
    let n = h.attach("p", true).unwrap();
    h.disconnect("p", &l.sid);
    assert_ne!(l.sid, n.sid);
    assert_eq!(h.peers.len(), 1);
    assert_eq!(*l.closed.borrow(), Some("replaced"));
}

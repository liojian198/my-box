use super::*;
fn pending() -> (DeviceTrust, Value, oneshot::Receiver<Outcome<Admission>>) {
    let mut t = DeviceTrust::new(Store::ephemeral(1).unwrap());
    let i = t.issue("a".into());
    let (tx, rx) = oneshot::channel();
    t.claim("p", field(&i, "code").unwrap(), tx).unwrap();
    (t, i, rx)
}
fn approve() -> (DeviceTrust, Pairing, String) {
    let (mut t, i, mut rx) = pending();
    t.decide(field(&i, "inviteId").unwrap(), "p", true).unwrap();
    let (p, s) = rx.try_recv().unwrap().unwrap();
    (t, p, s.unwrap())
}
#[test]
fn approved() {
    let (t, p, s) = approve();
    assert_eq!(p.grant, Grant::default());
    assert!(t.resume("p", &p.pairing_id, &s).is_ok());
    assert!(t.invite.is_none())
}
#[test]
fn already_pending() {
    let (mut t, i, _rx) = pending();
    assert!(t
        .claim("q", field(&i, "code").unwrap(), oneshot::channel().0)
        .is_err())
}
#[tokio::test(start_paused = true)]
async fn timeout() {
    let (mut t, i, _rx) = pending();
    tokio::time::advance(Duration::from_secs(120)).await;
    assert_eq!(
        t.decide(field(&i, "inviteId").unwrap(), "p", true),
        Err("expired")
    )
}
#[test]
fn disconnect() {
    let (mut t, i, rx) = pending();
    drop(rx);
    assert!(t.decide(field(&i, "inviteId").unwrap(), "p", true).is_err());
    assert!(t.store.data.devices.is_empty())
}
#[test]
fn stale() {
    let (mut t, p, _) = approve();
    t.update(
        &p.pairing_id,
        0,
        Some(Grant {
            volume: true,
            mute: true,
        }),
    )
    .unwrap();
    assert!(t.update(&p.pairing_id, 0, None).is_err());
    assert!(t.update(&p.pairing_id, 1, None).unwrap().is_none());
    assert!(t.resume("p", &p.pairing_id, "x").is_err())
}
#[test]
fn imposter() {
    let (mut t, p, s) = approve();
    assert!(t.resume("q", &p.pairing_id, &s).is_err());
    let i = t.issue("a".into());
    assert!(t
        .claim("p", field(&i, "code").unwrap(), oneshot::channel().0)
        .is_err())
}

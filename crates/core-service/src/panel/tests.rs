use super::*;
use crate::{
    session::SessionHub,
    store::{hash, Store},
};
fn setup() -> Shared {
    let mut store = Store::ephemeral(1).unwrap();
    store.data.devices.insert(
        "key".into(),
        Pairing {
            pairing_id: "key".into(),
            host_identity: store.data.host_id.clone(),
            panel_identity: "test".into(),
            grant_revision: 0,
            grant: Grant::default(),
            credential_ref: hash(b"ok"),
        },
    );
    SessionHub::new(store, mpsc::channel(10).0).0
}
fn frame() -> Value {
    json!({"type":"hello","major":1,"minor":1,"features":[],"panelIdentity":"test"})
}
#[test]
fn authenticated() {
    let s = setup();
    let h = s.lock().unwrap();
    let f = frame();
    let name = hello(&f).unwrap();
    assert!(h.trust.resume(name, "key", "ok").is_ok());
    assert!(tls(&h.trust.store.data).is_ok())
}
#[test]
fn version() {
    let mut v = frame();
    v["major"] = json!(2);
    assert_eq!(hello(&v), Err("version"));
    v["major"] = json!(1);
    v["features"] = json!([null]);
    assert_eq!(hello(&v), Err("invalid"))
}
#[test]
fn credential() {
    let s = setup();
    assert_eq!(
        s.lock().unwrap().trust.resume("test", "key", "bad").err(),
        Some("identity")
    );
}
#[test]
fn limit() {
    let mut b = b"{}".to_vec();
    b.resize(LIMIT, b' ');
    assert!(object(&b).is_ok());
    b.push(32);
    assert!(object(&b).is_err());
    let mut r = Request::new(());
    *r.uri_mut() = "/v1/panel".parse().unwrap();
    r.headers_mut()
        .insert("origin", "https://example.com".parse().unwrap());
    assert!(upgrade(&r, Response::new(())).is_err())
}
#[test]
fn unauthorized() {
    let s = setup();
    let h = s.lock().unwrap();
    let p = &h.trust.store.data.devices["key"];
    let c=AudioCommand::parse(&json!({"type":"control","sessionId":"s","requestId":"s/1","commandSeq":1,"grantRevision":0,"outputId":"o","action":"mute","value":true}),"s","key").unwrap();
    assert_eq!(crate::audio::permit(&c, p, "s", None), Err("denied"))
}
#[test]
fn revoked_before_welcome() {
    let s = setup();
    let mut h = s.lock().unwrap();
    h.update("key", 0, None).unwrap();
    assert_eq!(h.trust.resume("test", "key", "ok").err(), Some("revoked"))
}

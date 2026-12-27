use super::*;
use crate::{session::SessionHub, store::Store, supervisor::*};
fn admin() -> Admin {
    let (h, _) = SessionHub::new(
        Store::ephemeral(1).unwrap(),
        tokio::sync::mpsc::channel(1).0,
    );
    Admin::new(
        "r".into(),
        vec![
            "127.0.0.1:1".parse().unwrap(),
            "127.0.0.1:2".parse().unwrap(),
        ],
        h,
    )
}
fn req(op: &str) -> Value {
    json!({"runId":"r","requestId":"q","op":op})
}
#[test]
fn ready() {
    let mut a = admin();
    assert_eq!(a.ready()["runId"], "r");
    assert_eq!(a.handle(req("list")).unwrap()["result"]["items"], json!([]));
    assert!(parent().unwrap()())
}
#[test]
fn stale() {
    let mut v = req("stop");
    v["runId"] = json!("old");
    assert!(admin().handle(v).is_err())
}
#[test]
fn duplicate() {
    let mut a = admin();
    let v = a.handle(req("invite")).unwrap();
    assert_eq!(a.handle(req("invite")).unwrap(), v);
    assert_eq!(a.handle(req("stop")).unwrap()["result"]["code"], "conflict")
}
#[test]
fn switched() {
    let mut a = admin();
    let code = a.handle(req("invite")).unwrap()["result"]["invite"]["code"].clone();
    let mut next = req("invite");
    next["requestId"] = json!("n");
    next["address"] = json!("127.0.0.1:2");
    let reply = a.handle(next).unwrap();
    assert_ne!(reply["result"]["invite"]["code"], code);
    assert_eq!(reply["result"]["invite"]["address"], "127.0.0.1:2");
    assert_eq!(
        a.handle(req("invite")).unwrap()["result"]["code"],
        "expired"
    );
    assert!(a.expire().is_none())
}
#[test]
fn broken_pipe() {
    assert!(frame(&mut b"{}\n".as_slice()).is_ok());
    assert!(frame(&mut b"{}".as_slice()).is_err());
    assert!(frame(&mut vec![0; LIMIT + 2].as_slice()).is_err());
}
#[test]
fn lock() {
    let d = tempfile::tempdir().unwrap();
    let f = acquire(d.path()).unwrap();
    assert!(acquire(d.path()).is_err());
    drop(f);
    assert!(acquire(d.path()).is_ok())
}

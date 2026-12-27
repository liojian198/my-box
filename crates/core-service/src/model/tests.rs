use super::*;
fn message() -> Value {
    json!({"type":"control","action":"volume","value":20,"outputId":"o","grantRevision":0,"commandSeq":1,"sessionId":"s","requestId":"s/1"})
}
fn parse(v: &Value) -> Outcome<AudioCommand> {
    AudioCommand::parse(v, "s", "p")
}
#[test]
fn round_trip() {
    let v = message();
    let x = object(&serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(parse(&x).unwrap().action, Action::Volume(20.0));
}
#[test]
fn missing() {
    let mut v = message();
    v["outputId"] = Value::Null;
    assert!(parse(&v).is_err());
    assert!(object(b"[]").is_err())
}
#[test]
fn range() {
    let mut v = message();
    for i in [-1, 101] {
        v["value"] = json!(i);
        assert!(parse(&v).is_err())
    }
    v["value"] = json!(0);
    v["grantRevision"] = json!(MAX + 1);
    assert!(parse(&v).is_err())
}
#[test]
fn unknown() {
    let mut v = message();
    v["action"] = json!("delete");
    assert!(parse(&v).is_err())
}
#[test]
fn stale() {
    let p = Pairing {
        pairing_id: id(),
        host_identity: id(),
        panel_identity: id(),
        grant: Grant::default(),
        grant_revision: 3,
        credential_ref: id(),
    };
    assert_eq!(p.check_revision(2), Err("conflict"));
    assert!(p.device().get("credentialRef").is_none())
}
#[test]
fn future() {
    let mut v = message();
    v["new"] = json!(1);
    assert!(parse(&v).is_ok());
}

use super::*;
#[test]
fn native_read_only() {
    match SystemAudio.access(None) {
        Ok(output) => {
            assert!(!output.output_id.is_empty());
            assert!((0.0..=100.0).contains(&output.actual_volume));
            eprintln!("native read succeeded");
        }
        Err(code) => {
            eprintln!("native read status {code}");
            assert!(matches!(code, "unavailable" | "changed" | "failed"));
        }
    }
}

#[cfg(windows)]
#[test]
fn isolated_dpapi_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let created = crate::platform::key(dir.path(), true).unwrap();
    let reopened = crate::platform::key(dir.path(), false).unwrap();
    assert_eq!(created.len(), 32);
    assert!(created.as_slice() == reopened.as_slice());
}
fn command() -> AudioCommand {
    AudioCommand::parse(&json!({"type":"control","sessionId":"s","requestId":"s/1","commandSeq":1,"grantRevision":0,"outputId":"o","action":"mute","value":true}),"s","p").unwrap()
}
fn pair() -> Pairing {
    Pairing {
        pairing_id: "p".into(),
        panel_identity: id(),
        grant_revision: 0,
        grant: Grant {
            mute: true,
            volume: false,
        },
        host_identity: id(),
        credential_ref: id(),
    }
}
fn out() -> OutputState {
    reading("o", 23., true).unwrap()
}
#[test]
fn real_readback() {
    let mut a = AudioControl::default();
    let c = command();
    permit(&c, &pair(), "s", Some(&out())).unwrap();
    assert_eq!(a.finish(&c, Ok(out()))["output"]["actualVolume"], 23.0);
    assert_eq!(a.finish(&c, Err("failed"))["status"], "failed")
}
#[test]
fn same() {
    let mut a = AudioControl::default();
    a.finish(&command(), Ok(out()));
    a.finish(&command(), Ok(out()));
    assert_eq!(a.output.unwrap().revision, 2)
}
#[test]
fn revoked() {
    let mut p = pair();
    p.grant_revision = 1;
    assert_eq!(permit(&command(), &p, "s", Some(&out())), Err("denied"));
    assert_eq!(
        permit(&command(), &pair(), "old", Some(&out())),
        Err("denied")
    )
}
#[test]
fn switched() {
    let mut o = out();
    o.output_id = id();
    assert_eq!(permit(&command(), &pair(), "s", Some(&o)), Err("changed"));
    assert_eq!(permit(&command(), &pair(), "s", None), Err("unavailable"))
}
#[tokio::test(start_paused = true)]
async fn late() {
    let c = command();
    tokio::time::advance(Duration::from_secs(2)).await;
    assert_eq!(permit(&c, &pair(), "s", Some(&out())), Err("timeout"))
}
#[tokio::test(start_paused = true)]
async fn repeat() {
    let mut a = AudioControl::default();
    let mut c = command();
    let mut h = 0;
    assert_eq!(a.begin(&c, &mut h), Ok(None));
    assert_eq!(a.begin(&c, &mut h), Err("pending"));
    let v = a.finish(&c, Ok(out()));
    assert_eq!(a.begin(&c, &mut h), Ok(Some(v)));
    c.action = Action::Volume(2.);
    assert_eq!(a.begin(&c, &mut h), Err("conflict"));
    tokio::time::advance(Duration::from_secs(60)).await;
    assert_eq!(a.begin(&c, &mut h), Err("expired"));
}

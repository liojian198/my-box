use super::*;
fn disk() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("s");
    (dir, p)
}
fn open(path: &Path) -> Store {
    Store::with_key(path.to_owned(), 4123, &[2; 32]).unwrap()
}
#[test]
fn fresh() {
    let (_d, p) = disk();
    let s = open(&p);
    assert!(p.exists() && s.data.devices.is_empty());
    assert_eq!(s.data.fingerprint().len(), 64)
}
#[test]
fn restart() {
    let (_d, p) = disk();
    let s = open(&p);
    let t = Store::with_key(p, 4444, &[2; 32]).unwrap();
    assert_eq!(t.data.key, s.data.key);
    assert_eq!(t.data.port, 4123);
    assert_eq!(t.data.fingerprint(), s.data.fingerprint())
}
#[test]
fn failed_commit() {
    let (d, p) = disk();
    let mut s = open(&p);
    d.close().unwrap();
    let mut new = s.data.clone();
    new.port = 1;
    assert!(s.commit(new).is_err());
    assert!(s.damaged);
    assert_eq!(s.data.port, 4123)
}
#[test]
fn corrupt() {
    let (_d, p) = disk();
    open(&p);
    std::fs::write(&p, b"broken").unwrap();
    assert!(Store::with_key(p, 1, &[2; 32]).is_err())
}
#[test]
fn denied() {
    let (_d, p) = disk();
    open(&p);
    assert!(Store::with_key(p, 1, &[3; 32]).is_err())
}
#[test]
fn removed() {
    let (_d, p) = disk();
    let mut s = open(&p);
    let mut v = s.data.clone();
    v.devices.insert(
        "p".into(),
        Pairing {
            pairing_id: "p".into(),
            panel_identity: id(),
            grant_revision: 0,
            grant: Grant::default(),
            host_identity: v.host_id.clone(),
            credential_ref: hash(b"x"),
        },
    );
    s.commit(v.clone()).unwrap();
    assert_eq!(open(&p).data.devices.len(), 1);
    v.devices.clear();
    s.commit(v).unwrap();
    assert!(open(&p).data.devices.is_empty())
}

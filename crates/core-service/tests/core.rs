#[path = "../examples/common/mod.rs"]
mod common;
use common::{connect, Client};
use futures_util::{SinkExt, StreamExt};
use phonebox_core::{
    admin::Admin,
    audio::{reading, Backend},
    model::*,
    panel,
    session::*,
    store::*,
};
use phonebox_metrics::{Availability, Batch, Metric, MetricSample};
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc};
use tokio::{
    net::TcpListener,
    sync::mpsc,
    time::{timeout, Duration},
};
use tokio_tungstenite::tungstenite::Message;

fn batch(n: u64) -> Arc<Batch> {
    let mut samples: Vec<_> = Metric::BASIC
        .iter()
        .map(|m| MetricSample {
            sample_id: id(),
            metric_name: *m,
            source: "cpu".into(),
            sampled_at: 500 * n,
            unit: m.unit(),
            memory_kind: None,
            availability: Availability::Ok,
            value: Some(0.),
        })
        .collect();
    for m in [Metric::Vram, Metric::GpuTemp] {
        samples.push(MetricSample {
            sample_id: id(),
            metric_name: m,
            source: "probe".into(),
            sampled_at: 500,
            unit: m.unit(),
            memory_kind: None,
            availability: if m == Metric::Vram {
                Availability::Unsupported
            } else {
                Availability::Timeout
            },
            value: None,
        })
    }
    Arc::new(Batch {
        seq: n,
        completed_at: 500 * n,
        samples,
    })
}
struct MockAudio {
    vol: f64,
    mute: bool,
}
impl Backend for MockAudio {
    fn access(&mut self, write: Option<(&str, Action)>) -> Outcome<OutputState> {
        if let Some((_, a)) = write {
            match a {
                Action::Mute(m) => self.mute = m,
                Action::Volume(x) => self.vol = x,
            }
        }
        reading("o", self.vol, self.mute)
    }
}
struct Host {
    state: Shared,
    addr: SocketAddr,
    pin: String,
    admin: Admin,
    events: mpsc::Receiver<Value>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}
impl Drop for Host {
    fn drop(&mut self) {
        self.task.abort();
        self.state.lock().unwrap().shutdown()
    }
}
impl Host {
    async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let store = Store::ephemeral(addr.port()).unwrap();
        let pin = store.data.fingerprint();
        let tls = panel::tls(&store.data).unwrap();
        let (state, rx) = SessionHub::new(store, mpsc::channel(10).0);
        {
            let mut h = state.lock().unwrap();
            h.publish(batch(1));
            h.audio
                .observe(Some(reading("o", 50., false).unwrap()), false);
        }
        tokio::spawn(audio_worker(
            state.clone(),
            rx,
            MockAudio {
                vol: 50.,
                mute: false,
            },
        ));
        let (tx, events) = mpsc::channel(16);
        let task = tokio::spawn(panel::listen(listener, tls, state.clone(), tx));
        let admin = Admin::new("r".into(), vec![addr], state.clone());
        Self {
            state,
            addr,
            pin,
            admin,
            events,
            task,
        }
    }
    fn request(&mut self, mut v: Value) -> Value {
        v["runId"] = json!("r");
        v["requestId"] = json!(id());
        self.admin.handle(v).unwrap()["result"].clone()
    }
    async fn start(&mut self, name: &str) -> (Client, Value) {
        let mut ws = connect(self.addr, self.pin.clone()).await.unwrap();
        let invite = self.request(json!({"op":"invite","address":self.addr}))["invite"].clone();
        assert_eq!(invite["fingerprint"], self.pin);
        send(&mut ws,json!({"type":"hello","major":1,"minor":2,"features":[],"panelIdentity":name,"mode":"pair","code":invite["code"]})).await;
        let pending = read(&mut ws, "pending").await;
        let event = self.events.recv().await.unwrap();
        assert_eq!(pending["comparison"], event["comparison"]);
        (
            ws,
            json!({"op":"decide","inviteId":event["inviteId"],"panelIdentity":name,"allow":true}),
        )
    }
    async fn pair(&mut self, name: &str) -> (Client, Value) {
        let (mut ws, d) = self.start(name).await;
        assert_eq!(self.request(d)["kind"], "ok");
        let welcome = read(&mut ws, "welcome").await;
        let snapshot = read(&mut ws, "snapshot").await;
        assert_eq!(snapshot["state"]["device"]["grant"]["volume"], false);
        (ws, welcome)
    }
    async fn resume(&self, name: &str, v: &Value) -> Client {
        let mut ws = connect(self.addr, self.pin.clone()).await.unwrap();
        send(&mut ws,json!({"type":"hello","major":1,"minor":0,"features":[],"mode":"resume","panelIdentity":name,"credential":v["credential"],"pairingId":v["pairingId"]})).await;
        ws
    }
}
async fn send(ws: &mut Client, v: Value) {
    ws.send(Message::text(v.to_string())).await.unwrap()
}
async fn read(ws: &mut Client, kind: &str) -> Value {
    timeout(Duration::from_secs(5), async {
        loop {
            let frame = ws.next().await.unwrap().unwrap();
            let v: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
            if v["type"] == kind {
                return v;
            }
        }
    })
    .await
    .expect("未收到预期消息")
}
#[test]
fn supervision() {
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Command, Stdio},
    };
    if let Some(dir) = std::env::var_os("PHONEBOX_TEST_CHILD_DIR") {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(phonebox_core::runtime::supervised(
            "r".into(),
            std::path::Path::new(&dir),
            vec![std::net::Ipv4Addr::LOCALHOST],
            |_, p| Store::ephemeral(p),
        ))
        .unwrap();
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    for clean in [false, true] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "supervision", "--nocapture"])
            .env("PHONEBOX_TEST_CHILD_DIR", dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(lines.by_ref().any(|x| x.unwrap().contains("\"ready\"")));
        let mut stdin = child.stdin.take().unwrap();
        if clean {
            writeln!(
                stdin,
                "{}",
                json!({"op":"stop","runId":"r","requestId":"s"})
            )
            .unwrap();
            assert!(lines.by_ref().any(|x| x.unwrap().contains("\"stopped\"")))
        }
        drop(stdin);
        assert!(child.wait().unwrap().success())
    }
}
#[tokio::test]
async fn pairing_and_disconnect() {
    let mut h = Host::new().await;
    assert!(connect(h.addr, "bad".into()).await.is_err());
    let (ws, d) = h.start("q").await;
    drop(ws);
    timeout(Duration::from_secs(3), async {
        while h.admin.expire().is_none() {
            tokio::task::yield_now().await
        }
    })
    .await
    .unwrap();
    assert_eq!(h.request(d)["kind"], "error");
    let (_ws, _) = h.pair("q").await;
}
#[tokio::test]
async fn resume_identity() {
    let mut h = Host::new().await;
    let (_ws, v) = h.pair("a").await;
    let mut bad = h.resume("other", &v).await;
    assert_eq!(read(&mut bad, "reject").await["code"], "identity");
    let mut good = h.resume("a", &v).await;
    let w = read(&mut good, "welcome").await;
    assert_eq!(w["hostId"], v["hostId"]);
    assert!(w.get("credential").is_none());
}
#[tokio::test]
async fn metrics() {
    let mut h = Host::new().await;
    let (mut ws, _) = h.pair("p").await;
    h.state.lock().unwrap().publish(batch(2));
    let d = read(&mut ws, "delta").await;
    let b = &d["changes"]["batch"];
    assert_eq!(b["seq"], 2);
    assert_eq!(b["samples"][6]["availability"], "unsupported");
    assert!(b["samples"][6]["memoryKind"].is_null());
    assert_eq!(b["samples"][7]["sampledAt"], 500);
}
#[tokio::test(start_paused = true)]
async fn four_slow() {
    let h = Host::new().await;
    let mut links = vec![];
    {
        let mut hub = h.state.lock().unwrap();
        for i in 0..4 {
            let key = i.to_string();
            let data = &mut hub.trust.store.data;
            data.devices.insert(
                key.clone(),
                Pairing {
                    pairing_id: key.clone(),
                    host_identity: data.host_id.clone(),
                    panel_identity: id(),
                    grant: Grant::default(),
                    grant_revision: 0,
                    credential_ref: hash(b"mock"),
                },
            );
            let mut l = hub.attach(&key, false).unwrap();
            let v = l.initial().unwrap();
            hub.sent(&l, &v);
            links.push(l)
        }
    }
    for n in 2..=1200 {
        tokio::time::advance(Duration::from_millis(500)).await;
        let mut hub = h.state.lock().unwrap();
        hub.publish(batch(n));
        for (i, l) in links.iter_mut().enumerate() {
            if n % 10 == 0 {
                hub.valid(&l.pair, &l.sid, true).unwrap()
            }
            if i == 0 && (240..840).contains(&n) && n % 60 < 10 {
                continue;
            }
            let v = l.metrics().unwrap();
            assert_eq!(v["changes"]["batch"]["seq"], n);
            hub.sent(l, &v);
        }
    }
    assert_eq!(links[0].initial().unwrap()["revision"], 1099);
    assert!(links[1..]
        .iter_mut()
        .all(|l| l.initial().unwrap()["revision"] == 1199))
}
#[tokio::test]
async fn revoke() {
    let mut h = Host::new().await;
    let (mut ws, v) = h.pair("a").await;
    let (mut other, b) = h.pair("b").await;
    let key = &v["pairingId"];
    for (i, g) in [true, false].into_iter().enumerate() {
        assert_eq!(h.request(json!({"op":"grant","pairingId":key,"expectedRevision":i,"grant":{"volume":g,"mute":false}}))["kind"],"ok");
        assert_eq!(
            read(&mut ws, "delta").await["changes"]["device"]["grant"]["volume"],
            g
        )
    }
    assert_eq!(
        h.request(json!({"op":"unpair","pairingId":key,"expectedRevision":2}))["kind"],
        "ok"
    );
    let mut old = h.resume("a", &v).await;
    assert_eq!(read(&mut old, "reject").await["code"], "revoked");
    send(
        &mut other,
        json!({"type":"refresh","sessionId":b["sessionId"]}),
    )
    .await;
    assert_eq!(
        read(&mut other, "snapshot").await["state"]["device"]["pairingId"],
        b["pairingId"]
    );
}
#[tokio::test]
async fn controls() {
    let mut h = Host::new().await;
    let (mut ws, v) = h.pair("a").await;
    let sid = v["sessionId"].as_str().unwrap();
    h.request(json!({"op":"grant","pairingId":v["pairingId"],"expectedRevision":0,"grant":{"volume":true,"mute":false}}));
    read(&mut ws, "delta").await;
    for n in 1..=2 {
        send(&mut ws,json!({"type":"control","sessionId":sid,"commandSeq":n,"requestId":format!("{sid}/{n}"),"outputId":"o","grantRevision":1,"action":"volume","value":n*30})).await;
    }
    for n in 1..=2 {
        let delta = read(&mut ws, "delta").await;
        let result = read(&mut ws, "result").await;
        assert_eq!(delta["changes"]["output"], result["output"]);
        assert_eq!(result["output"]["actualVolume"], json!((n * 30) as f64));
    }
}
#[tokio::test]
async fn replace() {
    let mut h = Host::new().await;
    let (_ws, v) = h.pair("a").await;
    let mut last = v["sessionId"].clone();
    for _ in 0..2 {
        let mut ws = h.resume("a", &v).await;
        let w = read(&mut ws, "welcome").await;
        assert_ne!(w["sessionId"], last);
        last = w["sessionId"].clone();
        read(&mut ws, "snapshot").await;
        send(&mut ws, json!({"type":"refresh","sessionId":last})).await;
        assert_eq!(read(&mut ws, "snapshot").await["revision"], 0)
    }
}

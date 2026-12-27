use crate::{
    admin::{local, Admin},
    audio::SystemAudio,
    model::*,
    panel,
    session::*,
    store::Store,
    supervisor,
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{io::Write, net::SocketAddr, time::Duration};
use tokio::{net::TcpListener, sync::mpsc};

/// 管理输入和输出用独立线程，管道 EOF 不依赖桌面主动发送 stop。
pub async fn run(run_id: String) -> Result<()> {
    let dir = dirs::data_local_dir()
        .ok_or_else(|| anyhow::anyhow!("无本地目录"))?
        .join("PhoneBox");
    supervised(run_id, &dir, local(), Store::open).await
}

/// 在指定的本机地址、存储目录和父进程约束下执行。生产入口使用系统保护存储。
pub async fn supervised(
    run_id: String,
    dir: &std::path::Path,
    addresses: Vec<std::net::Ipv4Addr>,
    open: impl FnOnce(&std::path::Path, u16) -> Result<Store>,
) -> Result<()> {
    ensure!(valid_id(&run_id), "无效运行标识");
    let allowed = local();
    ensure!(
        !addresses.is_empty() && addresses.iter().all(|a| allowed.contains(a)),
        "无效监听地址"
    );
    let alive = supervisor::parent()?;
    let _lock = supervisor::acquire(dir)?;
    let (requests, mut input) = mpsc::channel(64);
    let (out, mut output) = mpsc::channel::<Value>(128);
    let (exit, mut failed) = mpsc::channel(1);
    let unplug = exit.clone();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Ok(v) = supervisor::frame(&mut stdin) {
            if requests.blocking_send(v).is_err() {
                break;
            }
        }
        let _ = unplug.try_send(());
    });
    let (complete, done) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut stdout = std::io::stdout().lock();
        while let Some(v) = output.blocking_recv() {
            if writeln!(stdout, "{v}")
                .and_then(|_| stdout.flush())
                .is_err()
            {
                let _ = exit.try_send(());
                break;
            }
        }
        let _ = complete.send(());
    });
    let (diag, mut logs) = mpsc::channel::<Value>(512);
    std::thread::spawn(move || {
        let mut stderr = std::io::stderr().lock();
        while let Some(v) = logs.blocking_recv() {
            if writeln!(stderr, "{v}").is_err() {
                break;
            }
        }
    });
    let first = *addresses.first().unwrap();
    let preferred = TcpListener::bind((first, 0)).await?;
    let port = preferred.local_addr()?.port();
    let store = open(dir, port)?;
    let saved = store.data.port;
    let tls = panel::tls(&store.data)?;
    let (hub, rx) = SessionHub::new(store, diag);
    let (events, mut service) = mpsc::channel::<Value>(64);
    let mut listeners = tokio::task::JoinSet::new();
    let mut bound = vec![];
    let mut initial = Some(preferred);
    for ip in addresses {
        let socket = if ip == first && saved == port {
            initial.take().unwrap()
        } else {
            TcpListener::bind((ip, saved)).await?
        };
        bound.push(SocketAddr::new(ip.into(), saved));
        listeners.spawn(panel::listen(
            socket,
            tls.clone(),
            hub.clone(),
            events.clone(),
        ));
    }
    drop(initial);
    let mut admin = Admin::new(run_id.clone(), bound, hub.clone());
    let mut collector = phonebox_metrics::MetricCollector::new();
    let mut metrics = collector.subscribe();
    let b = tokio::time::timeout(Duration::from_secs(2), metrics.recv())
        .await?
        .ok_or_else(|| anyhow::anyhow!("无采样"))?;
    ensure!(hub.lock().unwrap().publish(b), "无效采样");
    let worker = tokio::spawn(audio_worker(hub.clone(), rx, SystemAudio));
    ensure!(alive() && failed.try_recv().is_err(), "管理端已退出");
    out.try_send(admin.ready())?;
    let mut timer = tokio::time::interval(Duration::from_millis(100));
    let mut clean = false;
    loop {
        tokio::select! {
        _=failed.recv()=>break,
        _=listeners.join_next()=>break,
        _=timer.tick()=>{
        if !alive()||hub.lock().unwrap().stopped{break}
        if let Some(v)=admin.expire(){if out.try_send(v).is_err(){break}}
        },
        b=metrics.recv()=>{let Some(b)=b else{break};if !hub.lock().unwrap().publish(b){break}},
        Some(mut v)=service.recv()=>{
        let current=hub.lock().unwrap().trust.invite.as_ref().is_some_and(|i|v["inviteId"]==i.invite_id);
        if current{v["runId"]=json!(run_id);if out.try_send(v).is_err(){break}}
        },
        msg=input.recv()=>{
        let Some(v)=msg else{break};
        let old=hub.lock().unwrap().trust.invite.as_ref().map(|i|i.invite_id.clone());
        let Ok(reply)=admin.handle(v.clone())else{break};
        if let Some(i)=old{
        if v["op"]=="invite"&&reply["result"]["kind"]=="invite" && reply["result"]["invite"]["inviteId"]!=i &&
        out.try_send(json!({"event":"inviteInvalidated","runId":run_id,"inviteId":i})).is_err(){break}
        }
        if out.try_send(reply).is_err(){break}
        if hub.lock().unwrap().stopped{clean=true;break}
        }
        }
    }
    hub.lock().unwrap().shutdown();
    listeners.shutdown().await;
    worker.abort();
    collector.stop().await;
    if clean {
        out.try_send(json!({"event":"stopped","runId":run_id}))?;
    }
    drop(out);
    let _ = tokio::time::timeout(Duration::from_secs(1), done).await;
    Ok(())
}

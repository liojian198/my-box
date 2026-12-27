use crate::{
    model::*,
    session::{Link, Shared},
    store::Identity,
    trust::Admission,
};
use anyhow::{ensure, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, Semaphore},
    time::{timeout, Duration},
};
use tokio_rustls::{
    rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig},
    server::TlsStream,
    TlsAcceptor,
};
use tokio_tungstenite::{
    accept_hdr_async_with_config,
    tungstenite::{
        handshake::server::{ErrorResponse, Request, Response},
        protocol::WebSocketConfig,
        Message,
    },
    WebSocketStream,
};
type Socket = WebSocketStream<TlsStream<TcpStream>>;

// rustls 0.23.48 开始弃用 ring 默认提供器，现有三平台使用同一兼容套件。
#[allow(deprecated)]
pub fn tls(host: &Identity) -> Result<TlsAcceptor> {
    let config = ServerConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(
        vec![host.cert.clone().into()],
        PrivatePkcs8KeyDer::from(host.key.clone()).into(),
    )?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}
#[allow(clippy::result_large_err)]
fn upgrade(req: &Request, response: Response) -> Result<Response, ErrorResponse> {
    if req.uri().path_and_query().map(|p| p.as_str()) != Some("/v1/panel")
        || req.headers().contains_key("origin")
        || req.headers().contains_key("cookie")
    {
        let mut e = ErrorResponse::new(None);
        *e.status_mut() = tokio_tungstenite::tungstenite::http::StatusCode::FORBIDDEN;
        return Err(e);
    }
    Ok(response)
}
async fn send(ws: &mut Socket, v: Value) -> Result<()> {
    let text = v.to_string();
    ensure!(text.len() <= LIMIT, "帧过大");
    timeout(Duration::from_secs(5), ws.send(Message::text(text))).await??;
    Ok(())
}
async fn receive(ws: &mut Socket) -> Outcome<Value> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(x))) => return object(x.as_bytes()),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            _ => return Err("invalid"),
        }
    }
}
fn hello(v: &Value) -> Outcome<&str> {
    if field(v, "type")? != "hello" {
        return Err("invalid");
    }
    if seq(v, "major")? != 1 {
        return Err("version");
    }
    seq(v, "minor")?;
    if !v["features"]
        .as_array()
        .is_some_and(|xs| xs.iter().all(|x| x.as_str().is_some_and(valid_id)))
    {
        return Err("invalid");
    }
    field(v, "panelIdentity")
}
async fn admit(
    ws: &mut Socket,
    shared: &Shared,
    events: &mpsc::Sender<Value>,
    addr: SocketAddr,
    v: Value,
) -> Outcome<Admission> {
    let panel = hello(&v)?;
    match field(&v, "mode")? {
        "resume" => shared.lock().unwrap().trust.resume(
            panel,
            field(&v, "pairingId")?,
            field(&v, "credential")?,
        ),
        "pair" => {
            let (tx, rx) = oneshot::channel();
            let pending = {
                let mut hub = shared.lock().unwrap();
                if hub.stopped
                    || hub
                        .trust
                        .invite
                        .as_ref()
                        .is_none_or(|i| i.address != addr.to_string())
                {
                    return Err("expired");
                }
                hub.trust.claim(panel, field(&v, "code")?, tx)?
            };
            events.try_send(pending.clone()).map_err(|_| "denied")?;
            send(
                ws,
                json!({"type":"pending","comparison":pending["comparison"]}),
            )
            .await
            .map_err(|_| "denied")?;
            tokio::select! {biased;
            _=ws.next()=>Err("denied"),
            res=rx=>res.unwrap_or(Err("denied")),
            _=tokio::time::sleep(Duration::from_secs(120))=>Err("expired")}
        }
        _ => Err("invalid"),
    }
}
fn client(v: &Value, link: &Link) -> Outcome<Option<AudioCommand>> {
    if field(v, "sessionId")? != link.sid {
        return Err("invalid");
    }
    match field(v, "type")? {
        "control" => AudioCommand::parse(v, &link.sid, &link.pair).map(Some),
        "refresh" | "heartbeat" => Ok(None),
        _ => Err("invalid"),
    }
}
async fn stream(
    ws: &mut Socket,
    shared: &Shared,
    l: &mut Link,
    secret: Option<String>,
) -> Result<()> {
    let host = shared.lock().unwrap().trust.store.data.host_id.clone();
    let mut welcome = json!({"type":"welcome","sessionId":l.sid,"hostId":host,"minor":0,"features":[],"pairingId":l.pair});
    if let Some(s) = secret {
        welcome["credential"] = json!(s)
    }
    send(ws, welcome).await?;
    let mut next = Some(l.initial().map_err(anyhow::Error::msg)?);
    let mut beat = tokio::time::interval(Duration::from_secs(5));
    beat.tick().await;
    let mut deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(v) = next.take() {
            send(ws, v.clone()).await?;
            shared.lock().unwrap().sent(l, &v)
        }
        tokio::select! {
        _=l.closed.changed()=>{
        if *l.closed.borrow()==Some("revoked"){send(ws,json!({"type":"reject","code":"revoked"})).await?}
        break
        },
        _=tokio::time::sleep_until(deadline)=>break,
        _=beat.tick()=>next=Some(json!({"type":"heartbeat","sessionId":l.sid})),
        v=receive(ws)=>{
        let v=v.map_err(anyhow::Error::msg)?;
        let c=client(&v,l).map_err(anyhow::Error::msg)?;
        let mut hub=shared.lock().unwrap();
        hub.valid(&l.pair,&l.sid,v["type"]=="heartbeat").map_err(anyhow::Error::msg)?;
        deadline=tokio::time::Instant::now()+Duration::from_secs(15);
        if let Some(c)=c{hub.control(c)}
        else if v["type"]=="refresh"{next=Some(l.initial().map_err(anyhow::Error::msg)?)}
        },
        event=l.events.recv()=>{
        let Some(v)=event else{break};
        next=Some(if v.get("type").is_some(){v}else{l.delta(v)})
        },
        r=l.latest.changed()=>{r?;next=l.metrics()}
        }
    }
    Ok(())
}
async fn connection(
    socket: TcpStream,
    acceptor: TlsAcceptor,
    shared: Shared,
    events: mpsc::Sender<Value>,
) -> Result<()> {
    let addr = socket.local_addr()?;
    let (mut ws, v) = timeout(Duration::from_secs(10), async {
        let io = acceptor.accept(socket).await?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(LIMIT))
            .max_frame_size(Some(LIMIT));
        let mut ws = accept_hdr_async_with_config(io, upgrade, Some(config)).await?;
        let v = receive(&mut ws).await;
        Ok::<_, anyhow::Error>((ws, v))
    })
    .await??;
    let outcome = match v {
        Ok(v) => admit(&mut ws, &shared, &events, addr, v).await,
        Err(e) => Err(e),
    };
    let result = outcome.and_then(|(p, secret)| {
        shared
            .lock()
            .unwrap()
            .attach(&p.pairing_id, secret.is_none())
            .map(|l| (l, secret))
    });
    match result {
        Ok((mut l, secret)) => {
            let r = stream(&mut ws, &shared, &mut l, secret).await;
            shared.lock().unwrap().disconnect(&l.pair, &l.sid);
            r
        }
        Err(code) => send(&mut ws, json!({"type":"reject","code":code})).await,
    }
}
pub async fn listen(
    listener: TcpListener,
    tls: TlsAcceptor,
    shared: Shared,
    events: mpsc::Sender<Value>,
) -> Result<()> {
    let slots = Arc::new(Semaphore::new(64));
    loop {
        let (stream, _) = listener.accept().await?;
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let state = shared.clone();
        let tx = events.clone();
        let sec = tls.clone();
        tokio::spawn(async move {
            let _permit = permit;
            if connection(stream, sec, state.clone(), tx).await.is_err() {
                let _ = state
                    .lock()
                    .unwrap()
                    .diagnostics
                    .try_send(json!({"event":"panelClosed"}));
            }
        });
    }
}
#[cfg(test)]
mod tests;

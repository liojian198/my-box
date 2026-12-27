//! 从受控终端读取桌面显示的邀请。凭据、原始帧及配对码不写日志。
mod common;
use futures_util::{SinkExt, StreamExt};
use phonebox_core::model::{field, id};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("粘贴本机邀请 JSON（address、fingerprint、code），不要用命令行参数传入。");
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let v: Value = serde_json::from_str(&input)?;
    let read = |k| field(&v, k).map_err(anyhow::Error::msg);
    let mut ws = common::connect(read("address")?.parse()?, read("fingerprint")?.into()).await?;
    let hello = json!({"type":"hello","mode":"pair","major":1,"minor":0,"features":[],"panelIdentity":id(),"code":read("code")?});
    ws.send(Message::text(hello.to_string())).await?;
    while let Some(frame) = ws.next().await {
        let msg = frame?;
        if !msg.is_text() {
            continue;
        }
        let v: Value = serde_json::from_str(msg.to_text()?)?;
        match v["type"].as_str() {
            Some("pending") => println!("请在桌面核对 {}", v["comparison"]),
            Some("reject") => anyhow::bail!("主机拒绝"),
            Some("heartbeat") => {
                ws.send(Message::text(
                    json!({"type":"heartbeat","sessionId":v["sessionId"]}).to_string(),
                ))
                .await?
            }
            Some("snapshot" | "delta") => println!("已接收状态版本 {}", v["revision"]),
            _ => (),
        }
    }
    Ok(())
}

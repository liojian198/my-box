//! 用专属标准流启动同包核心并由操作者核对配对信息。
use phonebox_core::model::id;
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};
fn main() -> anyhow::Result<()> {
    let executable = std::env::current_exe()?
        .parent()
        .and_then(|x| x.parent())
        .ok_or_else(|| anyhow::anyhow!("路径错误"))?
        .join(format!("phonebox-core{}", std::env::consts::EXE_SUFFIX));
    let run = id();
    let mut child = Command::new(executable)
        .arg(&run)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let v: Value = serde_json::from_str(&line?)?;
        if v["runId"] != run {
            break;
        }
        let mut req = match v["event"].as_str() {
            Some("ready") => json!({"op":"invite","address":v["address"]}),
            Some("pending") => {
                println!("比对 {} ，匹配则输入 yes，其余拒绝。", v["comparison"]);
                let mut s = String::new();
                std::io::stdin().read_line(&mut s)?;
                json!({"op":"decide","inviteId":v["inviteId"],"panelIdentity":v["panelIdentity"],"allow":s.trim()=="yes"})
            }
            Some("reply") if v["result"]["kind"] == "invite" => {
                println!("仅交给测试面板，禁止录屏或转发：{}", v["result"]["invite"]);
                continue;
            }
            Some("reply") if v["result"]["kind"] == "ok" => {
                println!("操作已提交。完成后回车停止。");
                std::io::stdin().read_line(&mut String::new())?;
                json!({"op":"stop"})
            }
            Some("reply" | "inviteInvalidated" | "failed" | "stopped") => break,
            _ => continue,
        };
        req["runId"] = json!(run);
        req["requestId"] = json!(id());
        writeln!(stdin, "{req}")?;
        stdin.flush()?;
        if req["op"] == "stop" {
            break;
        }
    }
    drop(stdin);
    anyhow::ensure!(child.wait()?.success(), "核心异常退出");
    Ok(())
}

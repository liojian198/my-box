use super::{reading, Action, Outcome, OutputState};
use crate::store::hash;
use std::process::Command;

fn pactl(args: &[&str]) -> Outcome<String> {
    let out = Command::new("/usr/bin/pactl")
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .map_err(|_| "unavailable")?;
    if !out.status.success() {
        return Err("failed");
    }
    Ok(String::from_utf8(out.stdout)
        .map_err(|_| "failed")?
        .trim()
        .into())
}
pub fn access(write: Option<(&str, Action)>) -> Outcome<OutputState> {
    let name = pactl(&["get-default-sink"])?;
    if name.is_empty() || name.starts_with('-') {
        return Err("unavailable");
    }
    let key = hash(name.as_bytes());
    if let Some((target, action)) = write {
        if key != target {
            return Err("changed");
        }
        match action {
            Action::Volume(x) => pactl(&["set-sink-volume", &name, &format!("{}%", x.round())])?,
            Action::Mute(m) => pactl(&["set-sink-mute", &name, if m { "1" } else { "0" }])?,
        };
    }
    let volume = pactl(&["get-sink-volume", &name])?;
    let percent = volume
        .split_whitespace()
        .filter_map(|s| s.strip_suffix('%')?.parse::<u32>().ok())
        .max()
        .ok_or("failed")?;
    let mute = match pactl(&["get-sink-mute", &name])?.as_str() {
        "Mute: yes" => true,
        "Mute: no" => false,
        _ => return Err("failed"),
    };
    if pactl(&["get-default-sink"])? != name {
        return Err("changed");
    }
    reading(&key, percent as f64, mute)
}

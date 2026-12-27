use crate::model::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use tokio::time::{Duration, Instant};

#[cfg(windows)]
#[path = "platform/windows_audio.rs"]
mod native;
#[cfg(target_os = "linux")]
#[path = "platform/linux_audio.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "platform/mac_audio.rs"]
mod native;
pub trait Backend: Send + 'static {
    fn access(&mut self, write: Option<(&str, Action)>) -> Outcome<OutputState>;
}
pub struct SystemAudio;
impl Backend for SystemAudio {
    fn access(&mut self, write: Option<(&str, Action)>) -> Outcome<OutputState> {
        native::access(write)
    }
}
pub fn reading(key: &str, actual_volume: f64, muted: bool) -> Outcome<OutputState> {
    if !(0.0..=100.0).contains(&actual_volume) {
        return Err("unavailable");
    }
    Ok(OutputState {
        output_id: key.into(),
        actual_volume,
        muted,
        revision: 0,
        writable: true,
    })
}
pub fn permit(
    cmd: &AudioCommand,
    pair: &Pairing,
    sid: &str,
    output: Option<&OutputState>,
) -> Outcome<()> {
    if Instant::now().duration_since(cmd.received_at) >= Duration::from_secs(2) {
        return Err("timeout");
    }
    if cmd.origin_session_id != sid
        || pair.pairing_id != cmd.pairing_id
        || pair.grant_revision != cmd.grant_revision
        || !match cmd.action {
            Action::Volume(_) => pair.grant.volume,
            Action::Mute(_) => pair.grant.mute,
        }
    {
        return Err("denied");
    }
    let current = output.filter(|x| x.writable).ok_or("unavailable")?;
    if current.output_id != cmd.output_id {
        return Err("changed");
    }
    Ok(())
}

#[derive(Default)]
pub struct AudioControl {
    pub output: Option<OutputState>,
    revision: u64,
    results: HashMap<String, (AudioCommand, Option<(Instant, Value)>)>,
}
impl AudioControl {
    pub fn clear_session(&mut self, session: &str) {
        self.results
            .retain(|_, (c, _)| c.origin_session_id != session)
    }
    pub fn observe(&mut self, mut next: Option<OutputState>, force: bool) -> bool {
        if let Some(ref mut x) = next {
            x.revision = self.revision;
        }
        if !force && self.output == next {
            return false;
        }
        self.revision += 1;
        if let Some(ref mut x) = next {
            x.revision = self.revision;
        }
        self.output = next;
        true
    }
    pub fn begin(&mut self, cmd: &AudioCommand, high: &mut u64) -> Outcome<Option<Value>> {
        self.results.retain(|_, (_, r)| {
            r.as_ref()
                .is_none_or(|(at, _)| at.elapsed() < Duration::from_secs(60))
        });
        if let Some((prev, r)) = self.results.get(&cmd.request_id) {
            if prev.action != cmd.action
                || prev.output_id != cmd.output_id
                || prev.grant_revision != cmd.grant_revision
            {
                return Err("conflict");
            }
            return r.as_ref().map(|(_, v)| Some(v.clone())).ok_or("pending");
        }
        if *high >= cmd.command_seq {
            return Err("expired");
        }
        if self.results.len() >= 4096 {
            return Err("unavailable");
        }
        *high = cmd.command_seq;
        self.results
            .insert(cmd.request_id.clone(), (cmd.clone(), None));
        Ok(None)
    }
    pub fn finish(&mut self, cmd: &AudioCommand, result: Outcome<OutputState>) -> Value {
        let reply = match result {
            Ok(output) if output.output_id == cmd.output_id => {
                self.observe(Some(output), true);
                json!({"status":"ok","output":self.output})
            }
            Ok(_) => json!({"status":"changed"}),
            Err(code) => json!({"status":code}),
        };
        if let Some((_, r)) = self.results.get_mut(&cmd.request_id) {
            *r = Some((Instant::now(), reply.clone()))
        }
        reply
    }
}
#[cfg(test)]
mod tests;

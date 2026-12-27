use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::time::Instant;

pub const LIMIT: usize = 1 << 20;
pub const MAX: u64 = (1u64 << 53) - 1;
pub type Fault = &'static str;
pub type Outcome<T> = Result<T, Fault>;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut buf = [0; N];
    SystemRandom::new()
        .fill(&mut buf)
        .expect("操作系统熵源故障");
    buf
}
pub fn id() -> String {
    hex::encode(random::<16>())
}
pub fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
pub fn field<'a>(v: &'a Value, k: &str) -> Outcome<&'a str> {
    v[k].as_str().filter(|s| valid_id(s)).ok_or("invalid")
}
pub fn seq(v: &Value, k: &str) -> Outcome<u64> {
    v[k].as_u64().filter(|n| *n <= MAX).ok_or("invalid")
}
pub fn object(bytes: &[u8]) -> Outcome<Value> {
    if bytes.len() > LIMIT {
        return Err("invalid");
    }
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .filter(Value::is_object)
        .ok_or("invalid")
}

#[derive(Clone, Copy, Serialize, Deserialize, Default, Debug, PartialEq, Eq)]
pub struct Grant {
    pub volume: bool,
    pub mute: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    pub pairing_id: String,
    pub host_identity: String,
    pub panel_identity: String,
    pub grant: Grant,
    pub grant_revision: u64,
    pub credential_ref: String,
}
impl Pairing {
    pub fn device(&self) -> Value {
        json!({"pairingId":self.pairing_id,"panelIdentity":self.panel_identity,"grant":self.grant,"grantRevision":self.grant_revision})
    }
    pub fn check_revision(&self, rev: u64) -> Outcome<()> {
        if rev == self.grant_revision && rev < MAX {
            Ok(())
        } else {
            Err("conflict")
        }
    }
}
#[derive(PartialEq, Eq)]
pub enum InviteState {
    Issued,
    Pending,
    Consumed,
    Invalid,
}
pub struct PairingInvite {
    pub invite_id: String,
    pub address: String,
    pub expiry: u64,
    pub consumed: bool,
    pub pending_identity: Option<String>,
    pub state: InviteState,
    pub code: String,
    pub deadline: Instant,
}
#[derive(PartialEq, Eq)]
pub enum Phase {
    Syncing,
    Live,
    Closed,
}
#[derive(Default)]
pub struct Counters {
    pub disconnect: u64,
    pub restore: u64,
    pub denied: u64,
    pub failed: u64,
    pub timeout: u64,
    pub skipped: u64,
}
pub struct PanelSession {
    pub session_id: String,
    pub pairing_id: String,
    pub state: Phase,
    pub revision: u64,
    pub counters: Counters,
    pub sent_count: u64,
    pub last_heartbeat_at: Instant,
    pub last_valid_at: Instant,
    pub high_water: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Volume(f64),
    Mute(bool),
}
#[derive(Clone)]
pub struct AudioCommand {
    pub request_id: String,
    pub action: Action,
    pub command_seq: u64,
    pub origin_session_id: String,
    pub received_at: Instant,
    pub outcome: Fault,
    pub pairing_id: String,
    pub grant_revision: u64,
    pub output_id: String,
}
impl AudioCommand {
    pub fn parse(v: &Value, session: &str, pair: &str) -> Outcome<Self> {
        let command_seq = seq(v, "commandSeq")?;
        let request_id = field(v, "requestId")?.to_owned();
        if command_seq == 0
            || request_id != format!("{session}/{command_seq}")
            || field(v, "sessionId")? != session
            || field(v, "type")? != "control"
        {
            return Err("invalid");
        }
        let action = match field(v, "action")? {
            "volume" => Action::Volume(
                v["value"]
                    .as_f64()
                    .filter(|x| (0.0..=100.0).contains(x))
                    .ok_or("invalid")?,
            ),
            "mute" => Action::Mute(v["value"].as_bool().ok_or("invalid")?),
            _ => return Err("invalid"),
        };
        Ok(Self {
            request_id,
            action,
            command_seq,
            origin_session_id: session.into(),
            received_at: Instant::now(),
            outcome: "pending",
            pairing_id: pair.into(),
            grant_revision: seq(v, "grantRevision")?,
            output_id: field(v, "outputId")?.into(),
        })
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputState {
    pub output_id: String,
    pub actual_volume: f64,
    pub muted: bool,
    pub revision: u64,
    pub writable: bool,
}
#[cfg(test)]
mod tests;

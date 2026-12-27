use crate::{model::*, session::Shared, store::hash};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
};

pub fn local() -> Vec<Ipv4Addr> {
    let mut addresses: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| match a.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => Some(ip),
            _ => None,
        })
        .collect();
    addresses.sort();
    addresses.dedup();
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:80").is_ok() {
            if let Ok(SocketAddr::V4(a)) = sock.local_addr() {
                if let Some(n) = addresses.iter().position(|x| x == a.ip()) {
                    addresses.swap(0, n)
                }
            }
        }
    }
    addresses.push(Ipv4Addr::LOCALHOST);
    addresses
}
pub struct Admin {
    pub run_id: String,
    pub addresses: Vec<SocketAddr>,
    cache: HashMap<String, (String, Value)>,
    hub: Shared,
}
impl Admin {
    pub fn new(run_id: String, addresses: Vec<SocketAddr>, hub: Shared) -> Self {
        Self {
            run_id,
            addresses,
            hub,
            cache: HashMap::new(),
        }
    }
    pub fn ready(&self) -> Value {
        json!({"runId":self.run_id,"event":"ready","address":self.addresses[0],"addresses":self.addresses,"features":["inviteAddress","certificateFingerprint","inviteInvalidated"]})
    }
    fn available(&self, addr: &str) -> bool {
        self.addresses.iter().any(|a| {
            a.to_string() == addr && matches!(a,SocketAddr::V4(v) if local().contains(v.ip()))
        })
    }
    pub fn expire(&mut self) -> Option<Value> {
        let mut h = self.hub.lock().unwrap();
        if h.trust.expired()
            || h.trust
                .invite
                .as_ref()
                .is_some_and(|i| !self.available(&i.address))
        {
            return h.trust.invalidate("expired").map(
                |invite| json!({"runId":self.run_id,"event":"inviteInvalidated","inviteId":invite}),
            );
        }
        None
    }
    pub fn handle(&mut self, v: Value) -> Outcome<Value> {
        if field(&v, "runId")? != self.run_id {
            return Err("invalid");
        }
        let rid = field(&v, "requestId")?;
        let digest = hash(v.to_string().as_bytes());
        let result = if let Some((prev, reply)) = self.cache.get(rid) {
            if prev == &digest {
                let result = &reply["result"];
                if result["kind"] != "invite"
                    || self
                        .hub
                        .lock()
                        .unwrap()
                        .trust
                        .invite
                        .as_ref()
                        .is_some_and(|i| result["invite"]["inviteId"] == i.invite_id)
                {
                    return Ok(reply.clone());
                }
                Err("expired")
            } else {
                Err("conflict")
            }
        } else {
            if self.cache.len() >= 8192 {
                return Err("storage");
            }
            self.execute(&v)
        };
        let reply = json!({"event":"reply","runId":self.run_id,"requestId":rid,"result":result.unwrap_or_else(|code|json!({"kind":"error","code":code}))});
        self.cache
            .entry(rid.into())
            .or_insert((digest, reply.clone()));
        Ok(reply)
    }
    fn execute(&self, v: &Value) -> Outcome<Value> {
        let mut hub = self.hub.lock().unwrap();
        if hub.stopped {
            return Err("missing");
        }
        let op = field(v, "op")?;
        match op {
            "list" => {
                return Ok(
                    json!({"kind":"devices","items":hub.trust.store.data.devices.values().map(Pairing::device).collect::<Vec<_>>()}),
                )
            }
            "invite" => {
                let address = if v.get("address").is_some() {
                    field(v, "address")?.to_string()
                } else {
                    self.addresses[0].to_string()
                };
                if !self.available(&address) {
                    return Err("invalid");
                }
                return Ok(json!({"kind":"invite","invite":hub.trust.issue(address)}));
            }
            "decide" => {
                if hub
                    .trust
                    .invite
                    .as_ref()
                    .is_some_and(|i| !self.available(&i.address))
                {
                    hub.trust.invalidate("expired");
                    return Err("expired");
                }
                hub.trust.decide(
                    field(v, "inviteId")?,
                    field(v, "panelIdentity")?,
                    v["allow"].as_bool().ok_or("invalid")?,
                )?;
            }
            "grant" | "unpair" => {
                let grant = if op == "grant" {
                    Some(serde_json::from_value(v["grant"].clone()).map_err(|_| "invalid")?)
                } else {
                    None
                };
                hub.update(field(v, "pairingId")?, seq(v, "expectedRevision")?, grant)?;
            }
            "stop" => hub.shutdown(),
            _ => return Err("invalid"),
        }
        Ok(json!({"kind":"ok"}))
    }
}
#[cfg(test)]
mod tests;

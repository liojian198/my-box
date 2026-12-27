use crate::{
    model::*,
    store::{hash, Store},
};
use serde_json::{json, Value};
use tokio::{
    sync::oneshot,
    time::{Duration, Instant},
};

pub type Admission = (Pairing, Option<String>);
type Approval = oneshot::Sender<Outcome<Admission>>;

pub struct DeviceTrust {
    pub store: Store,
    pub invite: Option<PairingInvite>,
    waiter: Option<Approval>,
}
impl DeviceTrust {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            invite: None,
            waiter: None,
        }
    }
    pub fn issue(&mut self, address: String) -> Value {
        self.invalidate("expired");
        let i = PairingInvite {
            invite_id: id(),
            address,
            expiry: now() + 120000,
            consumed: false,
            pending_identity: None,
            state: InviteState::Issued,
            code: id(),
            deadline: Instant::now() + Duration::from_secs(120),
        };
        let payload = json!({"inviteId":i.invite_id,"address":i.address,"hostIdentity":self.store.data.host_id,"code":i.code,"expiresAt":i.expiry,"fingerprint":self.store.data.fingerprint()});
        self.invite = Some(i);
        payload
    }
    pub fn invalidate(&mut self, reason: Fault) -> Option<String> {
        let mut i = self.invite.take()?;
        i.state = InviteState::Invalid;
        if let Some(tx) = self.waiter.take() {
            let _ = tx.send(Err(reason));
        }
        Some(i.invite_id)
    }
    pub fn expired(&self) -> bool {
        self.invite
            .as_ref()
            .is_some_and(|i| Instant::now() >= i.deadline)
            || self.waiter.as_ref().is_some_and(|w| w.is_closed())
    }
    pub fn claim(&mut self, panel: &str, code: &str, tx: Approval) -> Outcome<Value> {
        if self.store.damaged {
            return Err("denied");
        }
        let i = self.invite.as_mut().ok_or("expired")?;
        if Instant::now() >= i.deadline {
            return Err("expired");
        }
        if code != i.code || i.state != InviteState::Issued || !valid_id(panel) {
            return Err("invalid");
        }
        if self
            .store
            .data
            .devices
            .values()
            .any(|p| p.panel_identity == panel)
        {
            return Err("identity");
        }
        i.state = InviteState::Pending;
        i.pending_identity = Some(panel.into());
        self.waiter = Some(tx);
        Ok(
            json!({"event":"pending","inviteId":i.invite_id,"panelIdentity":panel,"comparison":hex::encode(random::<4>())}),
        )
    }
    pub fn decide(&mut self, invite: &str, panel: &str, allow: bool) -> Outcome<()> {
        let i = self.invite.as_ref().ok_or("expired")?;
        if i.invite_id != invite || i.pending_identity.as_deref() != Some(panel) {
            return Err("conflict");
        }
        if self.expired() {
            self.invalidate("expired");
            return Err("expired");
        }
        if !allow {
            self.invalidate("denied");
            return Ok(());
        }
        let mut i = self.invite.take().ok_or("expired")?;
        let tx = self.waiter.take().ok_or("expired")?;
        if tx.is_closed() {
            return Err("expired");
        }
        let secret = hex::encode(random::<32>());
        let mut data = self.store.data.clone();
        let p = Pairing {
            pairing_id: id(),
            host_identity: data.host_id.clone(),
            panel_identity: panel.into(),
            grant: Grant::default(),
            grant_revision: 0,
            credential_ref: hash(secret.as_bytes()),
        };
        data.devices.insert(p.pairing_id.clone(), p.clone());
        if self.store.commit(data).is_err() {
            let _ = tx.send(Err("denied"));
            return Err("storage");
        }
        i.consumed = true;
        i.state = InviteState::Consumed;
        tx.send(Ok((p, Some(secret)))).map_err(|_| "missing")
    }
    pub fn resume(&self, panel: &str, key: &str, secret: &str) -> Outcome<Admission> {
        if self.store.damaged {
            return Err("denied");
        }
        let p = self.store.data.devices.get(key).ok_or("revoked")?;
        if panel != p.panel_identity || hash(secret.as_bytes()) != p.credential_ref {
            return Err("identity");
        }
        Ok((p.clone(), None))
    }
    pub fn update(
        &mut self,
        key: &str,
        rev: u64,
        grant: Option<Grant>,
    ) -> Outcome<Option<Pairing>> {
        let mut data = self.store.data.clone();
        let p = data.devices.get_mut(key).ok_or("missing")?;
        p.check_revision(rev)?;
        if let Some(g) = grant {
            p.grant = g;
            p.grant_revision += 1;
        } else {
            data.devices.remove(key);
        }
        self.store.commit(data).map_err(|_| "storage")?;
        Ok(self.store.data.devices.get(key).cloned())
    }
}
#[cfg(test)]
mod tests;

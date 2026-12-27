use crate::model::*;
use anyhow::{ensure, Result};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

#[derive(Serialize, Deserialize, Clone)]
pub struct Identity {
    pub host_id: String,
    pub port: u16,
    pub cert: Vec<u8>,
    pub key: Vec<u8>,
    pub devices: BTreeMap<String, Pairing>,
}
impl Identity {
    fn create(port: u16) -> Result<Self> {
        let rcgen::CertifiedKey { cert, signing_key } =
            rcgen::generate_simple_self_signed(vec!["phonebox.local".into()])?;
        Ok(Self {
            host_id: id(),
            port,
            cert: cert.der().to_vec(),
            key: signing_key.serialize_der(),
            devices: BTreeMap::new(),
        })
    }
    pub fn fingerprint(&self) -> String {
        hash(&self.cert)
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.port != 0
                && valid_id(&self.host_id)
                && !self.cert.is_empty()
                && !self.key.is_empty(),
            "身份损坏"
        );
        let mut names = std::collections::HashSet::new();
        for (k, p) in &self.devices {
            ensure!(
                valid_id(k)
                    && *k == p.pairing_id
                    && p.host_identity == self.host_id
                    && valid_id(&p.panel_identity)
                    && names.insert(&p.panel_identity)
                    && p.grant_revision <= MAX
                    && p.credential_ref.len() == 64,
                "授权损坏"
            )
        }
        Ok(())
    }
}
pub fn hash(data: &[u8]) -> String {
    hex::encode(ring::digest::digest(&ring::digest::SHA256, data))
}

/// 整份身份与权限快照在同一文件原子替换，密钥由系统保护。
pub struct Store {
    pub data: Identity,
    disk: Option<(PathBuf, LessSafeKey)>,
    pub damaged: bool,
}
impl Store {
    pub fn open(dir: &Path, port: u16) -> Result<Self> {
        let file = dir.join("identity.bin");
        let exists = file.try_exists()?;
        let secret = crate::platform::key(dir, !exists)?;
        Self::with_key(file, port, &secret)
    }
    pub fn ephemeral(port: u16) -> Result<Self> {
        Ok(Self {
            data: Identity::create(port)?,
            disk: None,
            damaged: false,
        })
    }
    fn with_key(path: PathBuf, port: u16, secret: &[u8]) -> Result<Self> {
        let aead = LessSafeKey::new(
            UnboundKey::new(&AES_256_GCM, secret).map_err(|_| anyhow::anyhow!("密钥错误"))?,
        );
        let exists = path.try_exists()?;
        let data = if exists {
            ensure!(path.metadata()?.len() <= 16 * 1024 * 1024, "存储文件过大");
            let mut buf = Zeroizing::new(std::fs::read(&path)?);
            ensure!(buf.len() >= 28, "身份不完整");
            let (nonce, body) = buf.split_at_mut(12);
            let plain = aead
                .open_in_place(
                    Nonce::try_assume_unique_for_key(nonce)
                        .map_err(|_| anyhow::anyhow!("随机量损坏"))?,
                    Aad::from(b"PhoneBox-v1"),
                    body,
                )
                .map_err(|_| anyhow::anyhow!("身份核验失败"))?;
            serde_json::from_slice(plain)?
        } else {
            Identity::create(port)?
        };
        data.validate()?;
        let mut store = Self {
            data,
            disk: Some((path, aead)),
            damaged: false,
        };
        if !exists {
            store.commit(store.data.clone())?
        }
        Ok(store)
    }
    pub fn commit(&mut self, next: Identity) -> Result<()> {
        ensure!(!self.damaged, "存储不可写");
        next.validate()?;
        if let Some((path, key)) = &self.disk {
            self.damaged = true;
            let mut bytes = Zeroizing::new(serde_json::to_vec(&next)?);
            ensure!(bytes.len() + 28 <= 16 * 1024 * 1024, "超过存储容量");
            let nonce = random::<12>();
            key.seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(b"PhoneBox-v1"),
                &mut *bytes,
            )
            .map_err(|_| anyhow::anyhow!("存储加密失败"))?;
            let dir = path.parent().ok_or_else(|| anyhow::anyhow!("目录无效"))?;
            let mut f = tempfile::NamedTempFile::new_in(dir)?;
            f.write_all(&nonce)?;
            f.write_all(&bytes)?;
            f.as_file().sync_all()?;
            f.persist(path)?;
            #[cfg(unix)]
            std::fs::File::open(dir)?.sync_all()?;
            self.damaged = false;
        }
        self.data = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests;

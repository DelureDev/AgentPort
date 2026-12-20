use super::*;
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use fs2::FileExt;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::PathBuf,
};

pub(super) struct Vault {
    entry: Option<keyring::Entry>,
    key: Option<[u8; 32]>,
    path: PathBuf,
    _lock: File,
}
impl Vault {
    pub fn open(app: &str, profile: &str) -> Result<(Self, Option<Record>, bool)> {
        let account =
            URL_SAFE_NO_PAD.encode(Sha256::digest(format!("{app}\0{profile}").as_bytes()));
        let root = dirs::data_local_dir()
            .ok_or_else(|| Error::new("storage"))?
            .join("AgentPort")
            .join("oauth")
            .join(&account);
        fs::create_dir_all(&root).map_err(|_| Error::new("storage"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700))
                .map_err(|_| Error::new("storage"))?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("session.lock"))
            .map_err(|_| Error::new("storage"))?;
        lock.try_lock_exclusive()
            .map_err(|_| Error::new("profile_locked"))?;
        let path = root.join("session.enc");
        let entry = keyring::Entry::new(&format!("{app}.oauth-key"), &account).ok();
        let mut vault = Self {
            entry,
            key: None,
            path,
            _lock: lock,
        };
        // Signed-out startup does not create a credential. Only an explicit save does.
        if !vault.path.exists() {
            let unavailable = vault.entry.is_none();
            return Ok((vault, None, unavailable));
        }
        let entry = vault.entry.as_ref().ok_or_else(|| Error::new("storage"))?;
        let encoded = entry.get_password().map_err(|_| Error::new("storage"))?;
        let decoded = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| invalid())?;
        vault.key = Some(decoded.try_into().map_err(|_| invalid())?);
        let bytes = fs::read(&vault.path).map_err(|_| Error::new("storage"))?;
        let record = decrypt(vault.key.as_ref().unwrap(), &bytes)?;
        Ok((vault, Some(record), false))
    }
    pub fn save(&mut self, r: &Record) -> Result<bool> {
        if self.key.is_none() {
            let Some(entry) = &self.entry else {
                return Ok(false);
            };
            // Reuse a pre-existing key, including after an interrupted first save.
            match entry.get_password() {
                Ok(s) => {
                    self.key = Some(
                        URL_SAFE_NO_PAD
                            .decode(s)
                            .map_err(|_| invalid())?
                            .try_into()
                            .map_err(|_| invalid())?,
                    );
                }
                Err(keyring::Error::NoEntry) => {
                    let mut key = [0; 32];
                    rand::rngs::OsRng.fill_bytes(&mut key);
                    if entry.set_password(&URL_SAFE_NO_PAD.encode(key)).is_err() {
                        self.entry = None;
                        return Ok(false);
                    }
                    self.key = Some(key);
                }
                Err(_) => {
                    self.entry = None;
                    return Ok(false);
                }
            }
        }
        let bytes = encrypt(self.key.as_ref().unwrap(), r)?;
        let mut tmp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())
            .map_err(|_| Error::new("storage"))?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| Error::new("storage"))?;
        tmp.persist(&self.path).map_err(|_| Error::new("storage"))?;
        #[cfg(unix)]
        File::open(self.path.parent().unwrap())
            .and_then(|f| f.sync_all())
            .map_err(|_| Error::new("storage"))?;
        Ok(true)
    }
}
fn encrypt(key: &[u8; 32], r: &Record) -> Result<Vec<u8>> {
    let mut nonce = [0; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let data = serde_json::to_vec(r).map_err(|_| invalid())?;
    let encrypted = Aes256Gcm::new_from_slice(key)
        .map_err(|_| invalid())?
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &data,
                aad: b"AgentPort OAuth v1",
            },
        )
        .map_err(|_| invalid())?;
    Ok([b"AP01".as_slice(), &nonce, &encrypted].concat())
}
fn decrypt(key: &[u8; 32], bytes: &[u8]) -> Result<Record> {
    if bytes.len() < 32 || &bytes[..4] != b"AP01" {
        return Err(invalid());
    }
    let data = Aes256Gcm::new_from_slice(key)
        .map_err(|_| invalid())?
        .decrypt(
            Nonce::from_slice(&bytes[4..16]),
            Payload {
                msg: &bytes[16..],
                aad: b"AgentPort OAuth v1",
            },
        )
        .map_err(|_| invalid())?;
    serde_json::from_slice(&data).map_err(|_| invalid())
}
#[cfg(test)]
impl Vault {
    pub(super) fn synthetic(root: &std::path::Path) -> Self {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("lock"))
            .unwrap();
        Self {
            entry: None,
            key: Some([7; 32]),
            path: root.join("session.enc"),
            _lock: lock,
        }
    }
}

#[cfg(test)]
impl Vault {
    pub(super) fn reload(&self) -> Record {
        decrypt(self.key.as_ref().unwrap(), &fs::read(&self.path).unwrap()).unwrap()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a functioning OS credential vault"]
    fn native_vault_reopens_ciphertext_in_a_new_instance() {
        let name = "AgentPort automated storage test";
        let profile = uuid::Uuid::new_v4().to_string();
        let (mut vault, saved, _) = Vault::open(name, &profile).unwrap();
        assert!(saved.is_none());
        let mut record = Record::empty();
        record.notes.insert("test".into(), "protected-note".into());
        assert!(vault.save(&record).unwrap(), "OS storage unavailable");
        assert!(
            !String::from_utf8_lossy(&fs::read(&vault.path).unwrap()).contains("protected-note")
        );
        let file = vault.path.clone();
        let entry = vault.entry.take().unwrap();
        drop(vault);
        let reopened = Vault::open(name, &profile);
        entry.delete_credential().unwrap();
        let (second, loaded, unavailable) = reopened.unwrap();
        drop(second);
        fs::remove_file(&file).unwrap();
        fs::remove_file(file.with_file_name("session.lock")).unwrap();
        fs::remove_dir(file.parent().unwrap()).unwrap();
        assert!(!unavailable);
        let loaded = loaded.unwrap();
        assert_eq!(loaded.host, record.host);
        assert_eq!(loaded.notes, record.notes);
    }
    #[test]
    fn encrypted_roundtrip_and_tamper() {
        let r = Record::empty();
        let key = [8; 32];
        let mut b = encrypt(&key, &r).unwrap();
        assert_eq!(decrypt(&key, &b).unwrap().host, r.host);
        assert!(decrypt(&[9; 32], &b).is_err());
        b[20] ^= 1;
        assert!(decrypt(&key, &b).is_err());
    }
    #[test]
    fn truncated_ciphertexts_fail() {
        for n in 0..48 {
            assert!(decrypt(&[0; 32], &vec![0; n]).is_err());
        }
    }
    #[test]
    fn atomic_replacement_contains_only_ciphertext() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::synthetic(dir.path());
        let mut r = Record::empty();
        r.grant = Some(Grant {
            access: "synthetic-access-secret".into(),
            refresh: Some("synthetic-refresh-secret".into()),
            expires: now() + 300,
            scopes: vec![PLAN.into()],
            id: None,
        });
        assert!(v.save(&r).unwrap());
        let bytes = fs::read(&v.path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("synthetic-access-secret"));
        assert!(decrypt(&[7; 32], &bytes).unwrap().grant.is_some());
        let retired = r.retired();
        assert!(v.save(&retired).unwrap());
        assert!(
            decrypt(&[7; 32], &fs::read(&v.path).unwrap())
                .unwrap()
                .grant
                .is_none()
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
    #[test]
    fn profile_lock_excludes_another_owner() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::synthetic(dir.path());
        v._lock.try_lock_exclusive().unwrap();
        let other = OpenOptions::new()
            .read(true)
            .write(true)
            .open(dir.path().join("lock"))
            .unwrap();
        assert!(other.try_lock_exclusive().is_err());
        drop(v);
        assert!(other.try_lock_exclusive().is_ok());
    }
    #[test]
    fn memory_fallback_does_not_write_a_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::synthetic(dir.path());
        v.key = None;
        assert!(!v.save(&Record::empty()).unwrap());
        assert!(!v.path.exists());
    }
}

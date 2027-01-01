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

// Connect lazily, as before. Opening an unused profile must not start a
// Secret Service session or touch the keychain. Use a fresh connection after
// a daemon restart and keep the v3 service, username and target attributes.
#[cfg(target_os = "linux")]
mod keyring {
    pub use keyring_core::Error;
    use keyring_core::{Result, api::CredentialStoreApi};
    pub struct Entry {
        service: String,
        username: String,
    }
    impl Entry {
        pub fn new(service: &str, username: &str) -> Result<Self> {
            if service.is_empty() || username.is_empty() {
                return Err(Error::Invalid("entry".into(), "empty identifier".into()));
            }
            Ok(Self {
                service: service.to_owned(),
                username: username.to_owned(),
            })
        }
        fn connect(&self) -> Result<keyring_core::Entry> {
            let store = dbus_secret_service_keyring_store::Store::new()?;
            let modifiers = std::collections::HashMap::from([("target", "default")]);
            store.build(&self.service, &self.username, Some(&modifiers))
        }
        pub fn get_password(&self) -> Result<String> {
            self.connect()?.get_password()
        }
        pub fn set_password(&self, password: &str) -> Result<()> {
            self.connect()?.set_password(password)
        }
        #[cfg(test)]
        pub fn delete_credential(&self) -> Result<()> {
            self.connect()?.delete_credential()
        }
    }
}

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
// The profile lock is held for the lifetime of Auth, including all journal
// reads, replacements, deletions and recovery. No second process can resume.
pub(crate) struct RunFiles {
    key: [u8; 32],
    root: PathBuf,
    binding: String,
}
impl Vault {
    pub(super) fn run_files(&self, host: &str, subject: &str) -> Option<RunFiles> {
        let binding = URL_SAFE_NO_PAD.encode(Sha256::digest(format!(
            "AgentPort runs v1\0{host}\0{subject}"
        )));
        Some(RunFiles {
            key: self.key?,
            root: self.path.parent()?.join("runs").join(&binding),
            binding,
        })
    }
}
fn storage() -> Error {
    Error::new("run_storage")
}
impl RunFiles {
    // Independent namespace and authenticated context; never visible as runs.
    pub(crate) fn sessions(&self) -> Self {
        Self {
            key: self.key,
            root: self.root.join("agent-sessions-v1"),
            binding: format!("AgentPort sessions v1:{}", self.binding),
        }
    }

    pub(crate) fn chats(&self) -> Self {
        Self {
            key: self.key,
            root: self.root.join("chats-v1"),
            binding: format!("AgentPort chats v1:{}", self.binding),
        }
    }

    #[cfg(test)]
    pub(crate) fn fixture(root: PathBuf) -> Self {
        Self {
            key: [7; 32],
            root,
            binding: "fixture".into(),
        }
    }
    fn path(&self, id: &str) -> Result<PathBuf> {
        let parsed = uuid::Uuid::parse_str(id).map_err(|_| Error::new("run_not_found"))?;
        if parsed.to_string() != id {
            return Err(Error::new("run_not_found"));
        }
        Ok(self.root.join(format!("{id}.enc")))
    }
    pub fn ids(&self) -> Result<Vec<String>> {
        let dir = match fs::read_dir(&self.root) {
            Ok(dir) => dir,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(_) => return Err(storage()),
        };
        let mut ids = Vec::new();
        for f in dir {
            let f = f.map_err(|_| storage())?;
            if let Some(id) = f.file_name().to_str().and_then(|s| s.strip_suffix(".enc"))
                && self.path(id).is_ok()
            {
                ids.push(id.to_owned())
            }
        }
        Ok(ids)
    }
    pub fn save(&self, id: &str, data: &[u8]) -> Result<()> {
        let path = self.path(id)?;
        fs::create_dir_all(&self.root).map_err(|_| storage())?;
        let mut nonce = [0u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let encrypted = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|_| storage())?
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: data,
                    aad: format!("APRun1:{}:{id}", self.binding).as_bytes(),
                },
            )
            .map_err(|_| storage())?;
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root).map_err(|_| storage())?;
        tmp.write_all(&nonce)
            .and_then(|_| tmp.write_all(&encrypted))
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| storage())?;
        tmp.persist(path).map_err(|_| storage())?;
        #[cfg(unix)]
        for dir in self.root.ancestors().take(3) {
            File::open(dir)
                .and_then(|f| f.sync_all())
                .map_err(|_| storage())?;
        }
        Ok(())
    }
    pub fn read(&self, id: &str) -> Result<Vec<u8>> {
        use std::io::Read;
        let f = File::open(self.path(id)?).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::new("run_not_found")
            } else {
                storage()
            }
        })?;
        let mut data = Vec::new();
        f.take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut data)
            .map_err(|_| storage())?;
        if data.len() < 28 || data.len() > 32 * 1024 * 1024 {
            return Err(storage());
        }
        Aes256Gcm::new_from_slice(&self.key)
            .map_err(|_| storage())?
            .decrypt(
                Nonce::from_slice(&data[..12]),
                Payload {
                    msg: &data[12..],
                    aad: format!("APRun1:{}:{id}", self.binding).as_bytes(),
                },
            )
            .map_err(|_| storage())
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        fs::remove_file(self.path(id)?).map_err(|_| storage())?;
        #[cfg(unix)]
        File::open(&self.root)
            .and_then(|f| f.sync_all())
            .map_err(|_| storage())?;
        Ok(())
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
    // Produce the same attributes and content type as 0.7's keyring 3
    // backend, independent of the current credential-store adapter.
    #[cfg(target_os = "linux")]
    fn check_previous_linux_entry() {
        use dbus_secret_service::{EncryptionType, SecretService};
        let service = "AgentPort synthetic previous credential.oauth-key";
        let username = uuid::Uuid::new_v4().to_string();
        let bus = SecretService::connect(EncryptionType::Dh).unwrap();
        let collection = bus.get_default_collection().unwrap();
        let attrs = std::collections::HashMap::from([
            ("service", service),
            ("username", username.as_str()),
            ("application", "rust-keyring"),
            ("target", "default"),
        ]);
        let item = collection
            .create_item(
                "AgentPort compatibility test",
                attrs,
                b"synthetic-key",
                false,
                "text/plain",
            )
            .unwrap();
        let result = keyring::Entry::new(service, &username)
            .unwrap()
            .get_password();
        item.delete().unwrap();
        assert_eq!(result.unwrap(), "synthetic-key");
    }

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
        #[cfg(target_os = "linux")]
        check_previous_linux_entry();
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

#[cfg(test)]
mod journal_tests {
    use super::*;
    #[test]
    fn protected_journal_binds_subject_installation_and_run() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::synthetic(dir.path());
        let a = vault.run_files("host", "alice").unwrap();
        let b = vault.run_files("host", "bob").unwrap();
        let c = vault.run_files("other-host", "alice").unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let other = uuid::Uuid::new_v4().to_string();
        a.save(&id, b"secret checkpoint").unwrap();
        assert_eq!(a.read(&id).unwrap(), b"secret checkpoint");
        assert!(a.read("../session").is_err());
        for store in [&b, &c] {
            assert!(store.ids().unwrap().is_empty());
            fs::create_dir_all(&store.root).unwrap();
            fs::copy(a.path(&id).unwrap(), store.path(&id).unwrap()).unwrap();
            assert!(store.read(&id).is_err());
        }
        fs::copy(a.path(&id).unwrap(), a.path(&other).unwrap()).unwrap();
        assert!(a.read(&other).is_err());
    }
}

#[cfg(test)]
mod chat_storage_tests {
    use super::*;
    #[test]
    fn chat_namespace_reopens_and_authenticates_context() {
        let dir = tempfile::tempdir().unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let other_id = uuid::Uuid::new_v4().to_string();
        {
            let vault = Vault::synthetic(dir.path());
            let runs = vault.run_files("host", "alice").unwrap();
            let chats = runs.chats();
            chats.save(&id, b"private chat text").unwrap();
            let bytes = fs::read(chats.path(&id).unwrap()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("private chat text"));
            assert!(runs.ids().unwrap().is_empty());
            fs::create_dir_all(&runs.root).unwrap();
            fs::write(runs.path(&id).unwrap(), &bytes).unwrap();
            assert!(runs.read(&id).is_err());
            fs::write(chats.path(&other_id).unwrap(), &bytes).unwrap();
            assert!(chats.read(&other_id).is_err());
            let other = vault.run_files("host", "bob").unwrap().chats();
            fs::create_dir_all(&other.root).unwrap();
            fs::write(other.path(&id).unwrap(), &bytes).unwrap();
            assert!(other.read(&id).is_err());
        }
        let vault = Vault::synthetic(dir.path());
        let chats = vault.run_files("host", "alice").unwrap().chats();
        assert_eq!(chats.read(&id).unwrap(), b"private chat text");
        let mut bytes = fs::read(chats.path(&id).unwrap()).unwrap();
        bytes[15] ^= 1;
        fs::write(chats.path(&id).unwrap(), bytes).unwrap();
        assert!(chats.read(&id).is_err());
    }
}

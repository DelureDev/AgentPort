use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_CHATS: usize = 100;
const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    version: u32,
    chat_id: String,
    owner: String,
    updated_at_ms: u64,
    history: Vec<Value>,
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
fn file_id(id: &str) -> String {
    let hash = Sha256::digest(id.as_bytes());
    uuid::Uuid::from_bytes(hash[..16].try_into().unwrap()).to_string()
}
fn storage(_: Error) -> Error {
    Error::new("chat_storage")
}
fn load(files: &crate::auth::RunFiles, id: &str, owner: &str) -> Result<Snapshot> {
    let bytes = files.read(id).map_err(|e| {
        if e.code == "run_not_found" {
            Error::new("chat_not_found")
        } else {
            storage(e)
        }
    })?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::new("chat_limit"));
    }
    let snapshot: Snapshot =
        serde_json::from_slice(&bytes).map_err(|_| Error::new("chat_storage"))?;
    if snapshot.version != 1
        || snapshot.owner != owner
        || !valid_id(&snapshot.chat_id)
        || file_id(&snapshot.chat_id) != id
    {
        return Err(Error::new("chat_storage"));
    }
    Ok(snapshot)
}
impl Engine {
    pub fn manage_chat(&mut self, method: &str, params: Value) -> Result<Value> {
        let fields = params.as_object().ok_or(Error::new("invalid_params"))?;
        let id = match method {
            "listChats" if fields.is_empty() => None,
            "saveChat" | "restoreChat" | "deleteChat" if fields.len() == 1 => Some(
                fields
                    .get("chatId")
                    .and_then(Value::as_str)
                    .filter(|id| valid_id(id))
                    .ok_or(Error::new("invalid_params"))?,
            ),
            "listChats" | "saveChat" | "restoreChat" | "deleteChat" => {
                return Err(Error::new("invalid_params"));
            }
            _ => return Err(Error::new("method_not_found")),
        };
        let owner = self
            .owner
            .as_ref()
            .ok_or(Error::new("chat_storage_unavailable"))?;
        let files = self
            .files
            .as_ref()
            .ok_or(Error::new("chat_storage_unavailable"))?
            .chats();
        let ids = files.ids().map_err(storage)?;
        if ids.len() > MAX_CHATS {
            return Err(Error::new("chat_limit"));
        }
        if let Some(id) = id {
            let disk_id = file_id(id);
            match method {
                "saveChat" => {
                    if ids.len() == MAX_CHATS && !ids.contains(&disk_id) {
                        return Err(Error::new("chat_limit"));
                    }
                    let snapshot = Snapshot {
                        version: 1,
                        chat_id: id.into(),
                        owner: owner.clone(),
                        updated_at_ms: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64,
                        history: self.history.clone(),
                    };
                    let bytes =
                        serde_json::to_vec(&snapshot).map_err(|_| Error::new("chat_storage"))?;
                    if bytes.len() > MAX_BYTES {
                        return Err(Error::new("chat_limit"));
                    }
                    files.save(&disk_id, &bytes).map_err(storage)?;
                }
                "restoreChat" => {
                    let snapshot = load(&files, &disk_id, owner)?;
                    self.history = snapshot.history;
                }
                "deleteChat" => {
                    load(&files, &disk_id, owner)?;
                    files.delete(&disk_id).map_err(storage)?;
                }
                _ => unreachable!(),
            }
            Ok(Value::Null)
        } else {
            let mut list = Vec::new();
            for id in ids {
                let snapshot = load(&files, &id, owner)?;
                let turns = snapshot
                    .history
                    .iter()
                    .filter(|v| v["role"] == "user")
                    .count();
                list.push(json!({"chatId":snapshot.chat_id,"updatedAtMs":snapshot.updated_at_ms,"turns":turns}));
            }
            list.sort_by(|a, b| a["chatId"].as_str().cmp(&b["chatId"].as_str()));
            Ok(json!(list))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn engine(root: &std::path::Path, owner: &str) -> Engine {
        let mut engine = Engine::default();
        engine.bind_owner(Some(owner.into()));
        engine.files = Some(crate::auth::RunFiles::fixture(root.to_owned()));
        engine
    }
    fn call(engine: &mut Engine, method: &str) -> Result<Value> {
        engine.manage_chat(method, json!({"chatId":"hello"}))
    }
    #[test]
    fn reopen_overwrite_delete_and_replay_envelopes() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = engine(dir.path(), "alice");
        let history = vec![
            json!({"role":"user","content":"synthetic private text"}),
            json!({"type":"reasoning","encrypted_content":"opaque envelope"}),
            json!({"type":"message","role":"assistant","content":[]}),
        ];
        first.history = history.clone();
        assert_eq!(call(&mut first, "saveChat").unwrap(), Value::Null);
        let files = first.files.as_ref().unwrap().chats();
        let plaintext = files.read(&file_id("hello")).unwrap();
        assert!(String::from_utf8_lossy(&plaintext).contains("opaque envelope"));
        drop(first);
        let mut second = engine(dir.path(), "alice");
        assert!(second.history.is_empty());
        let list = second.manage_chat("listChats", json!({})).unwrap();
        assert_eq!(list[0]["turns"], 1);
        assert_eq!(list[0].as_object().unwrap().len(), 3);
        call(&mut second, "restoreChat").unwrap();
        assert_eq!(second.history, history);
        second.history.clear();
        call(&mut second, "saveChat").unwrap();
        assert_eq!(
            second.manage_chat("listChats", json!({})).unwrap()[0]["turns"],
            0
        );
        call(&mut second, "deleteChat").unwrap();
        assert_eq!(
            call(&mut second, "restoreChat").unwrap_err().code,
            "chat_not_found"
        );
        assert_eq!(
            second.manage_chat("listChats", json!({})).unwrap(),
            json!([])
        );
    }
    #[test]
    fn invalid_inputs_unavailable_and_limits() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), "alice");
        for id in ["", "../escape", "a/b", "a.b", "é", &"a".repeat(65)] {
            assert_eq!(
                e.manage_chat("saveChat", json!({"chatId":id}))
                    .unwrap_err()
                    .code,
                "invalid_params"
            );
        }
        for value in [
            Value::Null,
            json!({}),
            json!({"chatId":1}),
            json!({"chatId":"ok","extra":true}),
        ] {
            assert!(e.manage_chat("saveChat", value).is_err());
        }
        assert!(e.manage_chat("listChats", json!({"extra":true})).is_err());
        e.history = vec![json!({"content":"a".repeat(MAX_BYTES)})];
        assert_eq!(call(&mut e, "saveChat").unwrap_err().code, "chat_limit");
        e.files = None;
        assert_eq!(
            call(&mut e, "saveChat").unwrap_err().code,
            "chat_storage_unavailable"
        );
    }
    #[test]
    fn corruption_and_wrong_owner_leave_history_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), "alice");
        e.history = vec![json!({"role":"user","content":"saved"})];
        call(&mut e, "saveChat").unwrap();
        assert!(e.files.as_ref().unwrap().ids().unwrap().is_empty());
        let mut other = engine(dir.path(), "bob");
        other.history = vec![json!({"role":"user","content":"keep"})];
        assert!(call(&mut other, "restoreChat").is_err());
        assert_eq!(other.history[0]["content"], "keep");
        let files = e.files.as_ref().unwrap().chats();
        files.save(&file_id("hello"), b"broken snapshot").unwrap();
        e.history.clear();
        assert!(call(&mut e, "restoreChat").is_err());
        assert!(e.history.is_empty());
    }
    #[test]
    fn chat_count_limit_allows_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = engine(dir.path(), "alice");
        for n in 0..MAX_CHATS {
            e.manage_chat("saveChat", json!({"chatId":format!("chat_{n}")}))
                .unwrap();
        }
        assert_eq!(call(&mut e, "saveChat").unwrap_err().code, "chat_limit");
        e.manage_chat("saveChat", json!({"chatId":"chat_0"}))
            .unwrap();
    }
}

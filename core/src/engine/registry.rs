//! Atomic per-client configuration. A tool can only be called under the
//! name, validated schema and policy discovered for this connection.
use super::*;
use serde::Serialize;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Permission {
    Ask,
    Allow,
    Deny,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    provider: Option<String>,
    permissions: BTreeMap<String, Permission>,
    memory: bool,
    operation_keys: BTreeMap<String, String>,
    parallel_tools: std::collections::BTreeSet<String>,
    mcp_servers: BTreeMap<String, Value>,
}

struct Remote {
    server: String,
    tool: String,
    definition: Tool,
    validator: jsonschema::Validator,
    permission: Permission,
    hints: Value,
}

#[derive(Default)]
pub(super) struct Registry {
    pub(super) memory: bool,
    permissions: BTreeMap<String, Permission>,
    tools: BTreeMap<String, Remote>,
    operation_keys: BTreeMap<String, String>,
    parallel_tools: std::collections::BTreeSet<String>,
    endpoints: BTreeMap<String, String>,
    catalogs: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
    #[cfg(feature = "mcp")]
    clients: std::cell::RefCell<BTreeMap<String, crate::mcp::Client>>,
}

fn invalid() -> Error {
    Error::new("invalid_params")
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id != "local"
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
fn valid_tool(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

#[cfg(feature = "mcp")]
pub(super) fn alias(name: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = format!("{:x}", Sha256::digest(name.as_bytes()));
    let prefix: String = name
        .chars()
        .take(42)
        .map(|c| if c == '.' { '_' } else { c })
        .collect();
    format!("mcp_{prefix}_{}", &hash[..16])
}

impl Registry {
    // Retire healthy stateful sessions in parallel within one shutdown
    // budget. Protect sessions reused by the active registry, including
    // rollback after a partially successful refresh.
    #[cfg(feature = "mcp")]
    async fn retire(mut self, active: &mut Self) {
        let mut protected: std::collections::HashSet<_> = active
            .clients
            .get_mut()
            .values()
            .filter_map(crate::mcp::Client::session_key)
            .collect();
        let mut closing = tokio::task::JoinSet::new();
        for client in std::mem::take(self.clients.get_mut()).into_values() {
            if let Some(key) = client.session_key()
                && protected.insert(key)
            {
                closing.spawn(client.close());
            }
        }
        let _ = tokio::time::timeout(Duration::from_millis(500), async {
            while closing.join_next().await.is_some() {}
        })
        .await;
    }

    #[cfg(not(feature = "mcp"))]
    async fn retire(self, _: &mut Self) {}

    async fn discover(&mut self, raw: Value) -> Result<()> {
        check_json(&raw)?;
        inspect(&raw.to_string())?;
        let cfg: Config = serde_json::from_value(raw).map_err(|_| invalid())?;
        if cfg.provider.as_deref().is_some_and(|p| p != "chatgpt")
            || cfg.mcp_servers.len() > 16
            || cfg.permissions.len() > 256
        {
            return Err(invalid());
        }
        if (cfg.memory && !cfg!(feature = "memory"))
            || (!cfg.mcp_servers.is_empty() && !cfg!(feature = "mcp"))
        {
            return Err(Error::new("feature_unavailable"));
        }
        if cfg.operation_keys.len() > 256
            || cfg.parallel_tools.len() > 256
            || cfg.operation_keys.values().any(|k| !valid_tool(k))
        {
            return Err(invalid());
        }
        for key in cfg
            .permissions
            .keys()
            .chain(cfg.operation_keys.keys())
            .chain(&cfg.parallel_tools)
        {
            let (id, tool) = key.split_once('.').ok_or_else(invalid)?;
            if !(id == "local" || cfg.mcp_servers.contains_key(id)) || !valid_tool(tool) {
                return Err(invalid());
            }
        }
        if cfg.mcp_servers.keys().any(|id| !valid_id(id)) {
            return Err(invalid());
        }
        self.memory = cfg.memory;
        self.permissions = cfg.permissions;
        self.operation_keys = cfg.operation_keys;
        self.parallel_tools = cfg.parallel_tools;
        #[cfg(feature = "mcp")]
        {
            let mut servers = Vec::new();
            for (id, config) in cfg.mcp_servers {
                let config_id = config.clone();
                let info: crate::mcp::ServerConfig =
                    serde_json::from_value(config).map_err(|_| invalid())?;
                info.validate()?;
                let mut identity = config_id;
                if let Some(cmd) = identity["command"].as_str() {
                    use sha2::Digest;
                    let mut file =
                        std::fs::File::open(cmd).map_err(|_| Error::new("mcp_spawn_failed"))?;
                    let mut sha = sha2::Sha256::new();
                    std::io::copy(&mut file, &mut sha)
                        .map_err(|_| Error::new("mcp_spawn_failed"))?;
                    identity["executableHash"] = json!(format!("{:x}", sha.finalize()));
                }
                self.endpoints.insert(id.clone(), fingerprint(&identity));
                servers.push((id, info));
            }
            for (id, info) in servers {
                let client = crate::mcp::Client::connect(&info).await?;
                let client = self.clients.get_mut().entry(id.clone()).or_insert(client);
                let tools = client.list().await?;
                self.catalogs
                    .insert(id.clone(), fingerprint(&json!([client.identity, tools])));
                for tool in tools {
                    self.add(&id, tool)?;
                }
            }
        }
        if self.describe().to_string().len() > LIMIT / 2 {
            return Err(Error::new("budget"));
        }
        Ok(())
    }

    #[cfg(feature = "mcp")]
    fn add(&mut self, server: &str, raw: Value) -> Result<()> {
        if self.tools.len() >= 64 {
            return Err(Error::new("budget"));
        }
        let tool = raw["name"]
            .as_str()
            .filter(|v| valid_tool(v))
            .ok_or_else(invalid)?;
        let name = format!("{server}.{tool}");
        let wire = alias(&name);
        if self.tools.contains_key(&name) || self.aliases.contains_key(&wire) {
            return Err(Error::new("duplicate"));
        }
        let mut parameters = raw["inputSchema"].clone();
        let draft7 = matches!(
            parameters["$schema"].as_str(),
            Some(
                "http://json-schema.org/draft-07/schema#"
                    | "https://json-schema.org/draft-07/schema#"
            )
        );
        if let Some(obj) = parameters.as_object_mut()
            && matches!(
                obj.get("$schema").and_then(Value::as_str),
                Some(
                    "https://json-schema.org/draft/2020-12/schema"
                        | "http://json-schema.org/draft-07/schema#"
                        | "https://json-schema.org/draft-07/schema#"
                )
            )
        {
            obj.remove("$schema");
        }
        let description = raw["description"].as_str().unwrap_or(tool).to_string();
        let mut definition = Tool {
            name: wire.clone(),
            draft7,
            parameters,
            description,
        };
        let validator = compile(&mut definition, false)?;
        let permission = self
            .permissions
            .get(&name)
            .copied()
            .unwrap_or(Permission::Ask);
        self.aliases.insert(wire, name.clone());
        self.tools.insert(
            name,
            Remote {
                server: server.into(),
                tool: tool.into(),
                definition,
                validator,
                permission,
                hints: Value::Object(
                    ["readOnlyHint", "idempotentHint", "destructiveHint"]
                        .iter()
                        .filter_map(|&k| {
                            raw["annotations"][k]
                                .as_bool()
                                .map(|b| (k.to_owned(), json!(b)))
                        })
                        .collect(),
                ),
            },
        );
        Ok(())
    }

    fn describe(&self) -> Value {
        Value::Array(self.tools.iter().map(|(name,t)| json!({
            "name":name,"server":t.server,"tool":t.tool,"description":t.definition.description,
            "parameters":t.definition.parameters,"permission":t.permission,"annotations":t.hints
        })).collect())
    }

    fn local_permission(&self, name: &str) -> Permission {
        // Registered host handlers remain explicit grants for protocol 1 compatibility.
        self.permissions
            .get(&format!("local.{name}"))
            .copied()
            .unwrap_or(Permission::Allow)
    }

    pub(super) fn include(&self, tools: &mut Vec<Tool>) -> Result<()> {
        if tools.iter().any(|t| self.aliases.contains_key(&t.name)) {
            return Err(Error::new("duplicate"));
        }
        tools.retain(|t| self.local_permission(&t.name) != Permission::Deny);
        tools.extend(
            self.tools
                .values()
                .filter(|t| t.permission != Permission::Deny)
                .map(|t| t.definition.clone()),
        );
        Ok(())
    }

    // The host grants canonical names, never provider aliases or wildcards.
    pub(super) fn full_name(&self, wire: &str) -> String {
        self.aliases
            .get(wire)
            .cloned()
            .unwrap_or_else(|| format!("local.{wire}"))
    }

    pub(super) fn valid_grant(name: &str) -> bool {
        name.split_once('.').is_some_and(|(server, tool)| {
            if server == "local" {
                valid_tool(tool) && tool.len() <= 64 && !tool.contains('.')
            } else {
                valid_id(server) && valid_tool(tool)
            }
        })
    }

    pub(super) fn remote(&self, alias: &str) -> bool {
        self.aliases.contains_key(alias)
    }

    async fn approve(
        &self,
        peer: &Peer<'_>,
        server: &str,
        name: &str,
        args: &Value,
        policy: Permission,
    ) -> Result<()> {
        peer.check()?;
        match policy {
            Permission::Deny => return Err(Error::new("permission_denied")),
            Permission::Ask => peer.approve(server, name, args, None, None).await?,
            Permission::Allow => {}
        }
        peer.check()
    }

    pub(super) fn identity(&self, defs: &Value, host: &Option<String>) -> String {
        fingerprint(&json!([
            defs,
            host,
            self.endpoints,
            self.catalogs,
            self.permissions,
            self.operation_keys,
            self.parallel_tools,
            self.memory
        ]))
    }
    pub(super) async fn recheck(&mut self) -> Result<()> {
        #[cfg(feature = "mcp")]
        for (id, original) in &self.catalogs {
            let mut client = self
                .clients
                .get_mut()
                .remove(id)
                .ok_or(Error::new("mcp_disconnected"))?;
            let tools = client.list().await?;
            if *original != fingerprint(&json!([client.identity, tools])) {
                return Err(Error::new("tools_changed"));
            }
            self.clients.get_mut().insert(id.clone(), client);
        }
        Ok(())
    }
    pub(super) fn describe_call(&self, call: &Call) -> Result<runs::Entry> {
        let (name, hints, policy) = if let Some(name) = self.aliases.get(&call.name) {
            let t = &self.tools[name];
            (name.clone(), t.hints.clone(), t.permission)
        } else {
            (
                format!("local.{}", call.name),
                json!({}),
                self.local_permission(&call.name),
            )
        };
        if policy == Permission::Deny {
            return Err(Error::new("permission_denied"));
        }
        let key = self
            .operation_keys
            .get(&name)
            .map(|field| {
                call.args[field]
                    .as_str()
                    .filter(|v| !v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control))
                    .map(str::to_owned)
                    .ok_or(Error::new("operation_key_required"))
            })
            .transpose()?;
        Ok(runs::Entry::new(
            call,
            name,
            hints,
            key,
            policy == Permission::Ask,
        ))
    }
    pub(super) fn independent(&self, entry: &runs::Entry) -> bool {
        self.parallel_tools.contains(&entry.name)
            && entry.operation_key.is_none()
            && (entry.server == "local"
                || (entry.hints["readOnlyHint"] == true && entry.hints["destructiveHint"] != true))
    }
    pub(super) fn available(&self, entry: &runs::Entry) -> Result<()> {
        #[cfg(feature = "mcp")]
        if entry.server != "local" && !self.clients.borrow().contains_key(&entry.server) {
            return Err(Error::new("mcp_disconnected"));
        }
        let _ = entry;
        Ok(())
    }
    pub(super) async fn dispatch(
        &self,
        peer: &Peer<'_>,
        call: &Call,
        round: u32,
        agent: Option<&str>,
    ) -> Result<Value> {
        if let Some(name) = self.aliases.get(&call.name) {
            return self.remote_call(name, call.args.clone()).await;
        }
        peer.tool(&call.name, call.args.clone(), &call.id, round, agent)
            .await
    }

    async fn call(&mut self, peer: &Peer<'_>, name: &str, args: Value) -> Result<Value> {
        let t = self.tools.get(name).ok_or(Error::new("unknown_tool"))?;
        if !args.is_object() || args.to_string().len() > 512000 || !t.validator.is_valid(&args) {
            return Err(Error::new("arguments"));
        }
        validate_json(&args)?;
        // An interrupted transport has already been dropped. Never request
        // new consent for a call we know cannot reach the server.
        #[cfg(feature = "mcp")]
        if t.permission != Permission::Deny && !self.clients.get_mut().contains_key(&t.server) {
            peer.check()?;
            return Err(Error::new("mcp_disconnected"));
        }
        self.approve(peer, &t.server, name, &args, t.permission)
            .await?;
        let result = self.remote_call(name, args).await?;
        validate_json(&result)?;
        if result.to_string().len() > 1024 * 1024 {
            return Err(Error::new("budget"));
        }
        Ok(result)
    }
    async fn remote_call(&self, name: &str, args: Value) -> Result<Value> {
        #[cfg(feature = "mcp")]
        {
            let t = &self.tools[name];
            // Own the transport across the await. Dropping a cancelled future
            // also closes the session and terminates the direct stdio child.
            let mut client = self
                .clients
                .borrow_mut()
                .remove(&t.server)
                .ok_or(Error::new("mcp_disconnected"))?;
            let result = client.call(&t.tool, args).await;
            if result.is_ok() || result.as_ref().is_err_and(|e| e.code == "mcp_tool_error") {
                self.clients.borrow_mut().insert(t.server.clone(), client);
            }
            result
        }
        #[cfg(not(feature = "mcp"))]
        {
            let _ = (name, args);
            Err(Error::new("feature_unavailable"))
        }
    }
}

impl Engine {
    pub async fn disconnect(&mut self) {
        std::mem::take(&mut self.registry)
            .retire(&mut self.registry)
            .await;
    }

    pub async fn sign_out(&mut self) {
        // SDK registrations outlive a session. Never silently relax their policy.
        let mut permissions = std::mem::take(&mut self.registry.permissions);
        permissions.retain(|name, _| name.starts_with("local."));
        self.disconnect().await;
        *self = Self::default();
        self.registry.permissions = permissions;
    }

    pub fn memory_enabled(&self) -> bool {
        self.registry.memory
    }
    pub fn list_tools(&self) -> Value {
        self.registry.describe()
    }
    pub async fn configure(&mut self, params: Value, peer: &Peer<'_>) -> Result<Value> {
        let mut next = Registry::default();
        if let Err(error) = within(
            peer,
            Instant::now() + Duration::from_secs(30),
            next.discover(params),
        )
        .await
        .and_then(|_| peer.check())
        {
            next.retire(&mut self.registry).await;
            return Err(error);
        }
        // Never mix an existing chat with a newly authorized set of tools.
        self.clear();
        std::mem::swap(&mut self.registry, &mut next);
        next.retire(&mut self.registry).await;
        Ok(json!({"provider":"chatgpt","tools":self.list_tools()}))
    }
    pub async fn direct(&mut self, params: Value, peer: &Peer<'_>) -> Result<Value> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            name: String,
            arguments: Value,
        }
        let req: Request = serde_json::from_value(params).map_err(|_| invalid())?;
        within(
            peer,
            Instant::now() + Duration::from_secs(120),
            self.registry.call(peer, &req.name, req.arguments),
        )
        .await
    }
}

#[cfg(all(test, feature = "mcp"))]
mod tests {
    use super::*;
    #[test]
    fn validate_advertised_draft_and_optional_parameters() {
        let mut tools = Registry::default();
        for dialect in [None, Some("https://json-schema.org/draft/2020-12/schema")] {
            let mut input = json!({"type":"object","properties":{"a":{"type":"string"},"b":{"type":"string"}},"dependentRequired":{"a":["b"]}});
            if let Some(v) = dialect {
                input["$schema"] = json!(v)
            }
            let name = if dialect.is_some() { "one" } else { "two" };
            tools
                .add(name, json!({"name":"check","inputSchema":input}))
                .unwrap();
            let validator = &tools.tools[&format!("{name}.check")].validator;
            assert!(validator.is_valid(&json!({})));
            assert!(!validator.is_valid(&json!({"a":"x"})));
            assert!(validator.is_valid(&json!({"a":"x","b":"y"})));
        }
        assert!(tools.add("three",json!({"name":"check","inputSchema":{"type":"object","$schema":"https://invalid.invalid/schema"}})).is_err());
    }
}

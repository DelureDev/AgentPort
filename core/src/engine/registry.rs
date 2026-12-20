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
    mcp_servers: BTreeMap<String, Value>,
}

struct Remote {
    server: String,
    tool: String,
    definition: Tool,
    validator: jsonschema::Validator,
    permission: Permission,
}

#[derive(Default)]
pub(super) struct Registry {
    pub(super) memory: bool,
    permissions: BTreeMap<String, Permission>,
    tools: BTreeMap<String, Remote>,
    aliases: BTreeMap<String, String>,
    #[cfg(feature = "mcp")]
    clients: BTreeMap<String, crate::mcp::Client>,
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
    async fn connect(raw: Value) -> Result<Self> {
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
        for key in cfg.permissions.keys() {
            let (id, tool) = key.split_once('.').ok_or_else(invalid)?;
            if !(id == "local" || cfg.mcp_servers.contains_key(id)) || !valid_tool(tool) {
                return Err(invalid());
            }
        }
        if cfg.mcp_servers.keys().any(|id| !valid_id(id)) {
            return Err(invalid());
        }
        let result = Self {
            memory: cfg.memory,
            permissions: cfg.permissions,
            ..Self::default()
        };
        #[cfg(feature = "mcp")]
        let result = {
            let mut result = result;
            let mut servers = Vec::new();
            for (id, config) in cfg.mcp_servers {
                let info: crate::mcp::ServerConfig =
                    serde_json::from_value(config).map_err(|_| invalid())?;
                info.validate()?;
                servers.push((id, info));
            }
            for (id, info) in servers {
                let mut client = crate::mcp::Client::connect(&info).await?;
                for tool in client.list().await? {
                    result.add(&id, tool)?;
                }
                result.clients.insert(id, client);
            }
            result
        };
        if result.describe().to_string().len() > LIMIT / 2 {
            return Err(Error::new("budget"));
        }
        Ok(result)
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
            },
        );
        Ok(())
    }

    fn describe(&self) -> Value {
        Value::Array(self.tools.iter().map(|(name,t)| json!({
            "name":name,"server":t.server,"tool":t.tool,"description":t.definition.description,
            "parameters":t.definition.parameters,"permission":t.permission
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
            Permission::Ask => peer.approve(server, name, args).await?,
            Permission::Allow => {}
        }
        peer.check()
    }

    pub(super) async fn invoke(
        &mut self,
        peer: &Peer<'_>,
        call: Call,
        round: u32,
    ) -> Result<Value> {
        if let Some(name) = self.aliases.get(&call.name).cloned() {
            return self.call(peer, &name, call.args).await;
        }
        self.approve(
            peer,
            "local",
            &format!("local.{}", call.name),
            &call.args,
            self.local_permission(&call.name),
        )
        .await?;
        peer.tool(&call.name, call.args, &call.id, round).await
    }

    async fn call(&mut self, peer: &Peer<'_>, name: &str, args: Value) -> Result<Value> {
        let t = self.tools.get(name).ok_or(Error::new("unknown_tool"))?;
        if !args.is_object() || args.to_string().len() > 512000 || !t.validator.is_valid(&args) {
            return Err(Error::new("arguments"));
        }
        validate_json(&args)?;
        self.approve(peer, &t.server, name, &args, t.permission)
            .await?;
        #[cfg(feature = "mcp")]
        {
            // Own the transport across the await. Dropping a cancelled future
            // also closes the session and terminates the direct stdio child.
            let mut client = self
                .clients
                .remove(&t.server)
                .ok_or(Error::new("mcp_disconnected"))?;
            let result = client.call(&t.tool, args).await;
            if result.is_ok() || result.as_ref().is_err_and(|e| e.code == "mcp_tool_error") {
                self.clients.insert(t.server.clone(), client);
            }
            let result = result?;
            validate_json(&result)?;
            if result.to_string().len() > 1024 * 1024 {
                return Err(Error::new("budget"));
            }
            Ok(result)
        }
        #[cfg(not(feature = "mcp"))]
        Err(Error::new("feature_unavailable"))
    }
}

impl Engine {
    pub fn sign_out(&mut self) {
        // SDK registrations outlive a session. Never silently relax their policy.
        let mut permissions = std::mem::take(&mut self.registry.permissions);
        permissions.retain(|name, _| name.starts_with("local."));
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
        let next = within(
            peer,
            Instant::now() + Duration::from_secs(30),
            Registry::connect(params),
        )
        .await?;
        peer.check()?;
        // Never mix an existing chat with a newly authorized set of tools.
        self.clear();
        self.registry = next;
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

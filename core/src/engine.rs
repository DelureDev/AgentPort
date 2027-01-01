use crate::{
    Error, LIMIT, Result,
    api::{Provider, within},
    protocol::Peer,
};
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
    time::Duration,
};
use tokio::time::Instant;

mod chats;
mod registry;
mod runs;
fn fingerprint(v: &Value) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(v.to_string()))
}

#[derive(Default)]
pub struct Engine {
    registry: registry::Registry,
    history: Vec<Value>,
    paused: bool,
    pub files: Option<crate::auth::RunFiles>,
    pub selected_keys: Value,
    memory_runs: BTreeMap<String, runs::Run>,
    sessions: std::cell::RefCell<BTreeMap<String, Vec<u8>>>,
    owner: Option<String>,
    last_usage: Value,
    model_usage: BTreeMap<String, runs::Counts>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Turn {
    team: Option<runs::Plan>,
    text: String,
    model: Option<String>,
    reasoning_effort: Option<String>,
    instructions: Option<String>,
    timeout_ms: Option<u64>,
    model_timeout_ms: Option<u64>,
    max_stagnant_rounds: Option<u32>,
    max_tool_rounds: Option<u32>,
    max_tool_calls: Option<usize>,
    max_tool_result_bytes: Option<usize>,
    max_tokens: Option<u64>,
    context_window_tokens: Option<u64>,
    auto_compact: Option<bool>,
    max_context_bytes: Option<usize>,
    persist: Option<bool>,
    compact: Option<bool>,
    tool_identity: Option<String>,
    #[serde(default)]
    tools: Vec<Tool>,
}
#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    name: String,
    description: String,
    parameters: Value,
    #[serde(skip)]
    draft7: bool,
}
#[derive(Clone)]
struct Call {
    name: String,
    id: String,
    args: Value,
}

static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)https?://(?:auth\.openai\.com/[^\s?]*authorize|(?:127\.0\.0\.1|localhost)(?::\d+)?/auth/callback)\?|\b(?:access_token|refresh_token|id_token(?:_hint)?|code_verifier)["']?\s*[:=]\s*["']?[^\s"']+|\bBearer\s+[A-Za-z0-9._~+/-]{16,}|\bsk-[a-zA-Z0-9_-]{24,}|-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----|\beyJ[\w-]{12,}\.eyJ[\w-]{12,}\.[\w-]{12,}"#).unwrap()
});

fn validate_json(v: &Value) -> Result<()> {
    check_json(v)?;
    inspect(&v.to_string())
}
pub(crate) fn inspect(text: &str) -> Result<()> {
    if CREDENTIAL.is_match(text) {
        return Err(Error::new("sensitive_input"));
    }
    Ok(())
}
fn check_json(v: &Value) -> Result<()> {
    match v {
        Value::String(s) => inspect(s)?,
        Value::Object(o) => {
            for (k, value) in o {
                inspect(k)?;
                check_json(value)?;
            }
        }
        Value::Array(a) => {
            for item in a {
                check_json(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}
// Reject references before compilation. A schema must never resolve data from
// the network or a local file, including from the host application's directory.
fn local_schema(v: &mut Value, depth: u32, strict: bool) -> Result<()> {
    if depth > 20 {
        return Err(Error::new("invalid_params"));
    }
    match v {
        Value::Object(obj) => {
            if obj.keys().any(|k| {
                matches!(
                    k.as_str(),
                    "$ref" | "$dynamicRef" | "$recursiveRef" | "$id" | "$schema" | "$vocabulary"
                )
            }) {
                return Err(Error::new("invalid_params"));
            }
            if obj.get("type").is_some_and(|t| t == "object") {
                if obj.get("additionalProperties").is_some_and(|v| v != false) {
                    return Err(Error::new("invalid_params"));
                }
                obj.insert("additionalProperties".into(), Value::Bool(false));
                obj.entry("properties").or_insert_with(|| json!({}));
                let properties = obj["properties"]
                    .as_object()
                    .ok_or(Error::new("invalid_params"))?;
                if strict && !properties.is_empty() {
                    let required = obj
                        .get("required")
                        .and_then(Value::as_array)
                        .ok_or(Error::new("invalid_params"))?;
                    if properties.len() != required.len()
                        || !properties
                            .keys()
                            .all(|key| required.iter().any(|item| item == key))
                    {
                        return Err(Error::new("invalid_params"));
                    }
                } else if strict {
                    obj.entry("required").or_insert_with(|| json!([]));
                }
            }
            for child in obj.values_mut() {
                local_schema(child, depth + 1, strict)?;
            }
        }
        Value::Array(arr) => {
            for child in arr {
                local_schema(child, depth + 1, strict)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn compile(tool: &mut Tool, strict: bool) -> Result<jsonschema::Validator> {
    if tool.name.is_empty()
        || tool.name.len() > 64
        || !tool
            .name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        || tool.parameters["type"] != "object"
        || tool.parameters.to_string().len() > 65536
        || tool.description.len() > 4096
    {
        return Err(Error::new("invalid_params"));
    }
    validate_json(&json!(tool))?;
    local_schema(&mut tool.parameters, 0, strict)?;
    if strict || tool.draft7 {
        jsonschema::draft7::new(&tool.parameters)
    } else {
        jsonschema::draft202012::new(&tool.parameters)
    }
    .map_err(|_| Error::new("invalid_params"))
}
fn definitions(
    tools: Vec<Tool>,
    registry: &registry::Registry,
) -> Result<(Value, BTreeMap<String, jsonschema::Validator>)> {
    if tools.len() > 65 {
        return Err(Error::new("budget"));
    }
    let mut schemas = BTreeMap::new();
    let mut defs = Vec::new();
    for mut tool in tools {
        if schemas.contains_key(&tool.name) {
            return Err(Error::new("duplicate"));
        }
        let strict = !registry.remote(&tool.name);
        let validator = compile(&mut tool, strict)?;
        schemas.insert(tool.name.clone(), validator);
        defs.push(json!({"type":"function","name":tool.name,"parameters":tool.parameters,"description":tool.description,"strict":strict}));
    }
    let wire = json!([{"type":"namespace","name":"local","description":"Functions provided by this application","tools":defs}]);
    check_json(&wire)?;
    inspect(&wire.to_string())?;
    Ok((wire, schemas))
}
fn batch(
    items: &[Value],
    schemas: &BTreeMap<String, jsonschema::Validator>,
    seen: &mut HashSet<String>,
) -> Result<Vec<Call>> {
    let mut calls = Vec::new();
    for item in items {
        if item
            .get("status")
            .is_some_and(|status| status != "completed" && !status.is_null())
        {
            return Err(Error::new("incomplete"));
        }
        let kind = item["type"].as_str().ok_or(Error::new("interrupted"))?;
        if kind != "function_call" {
            if kind.ends_with("_call") {
                return Err(Error::new("unknown_tool"));
            }
            continue;
        }
        if calls.len() >= 64 {
            return Err(Error::new("history_limit"));
        }
        if item.get("namespace").is_some_and(|v| v != "local") {
            return Err(Error::new("unknown_tool"));
        }
        let name = item["name"].as_str().ok_or(Error::new("unknown_tool"))?;
        let schema = schemas.get(name).ok_or(Error::new("unknown_tool"))?;
        let id = item["call_id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 1024)
            .ok_or(Error::new("unknown_tool"))?;
        inspect(id)?;
        if !seen.insert(id.to_owned()) {
            return Err(Error::new("duplicate"));
        }
        let encoded = item["arguments"]
            .as_str()
            .filter(|s| s.len() <= 512000)
            .ok_or(Error::new("arguments"))?;
        let args: Value = serde_json::from_str(encoded).map_err(|_| Error::new("arguments"))?;
        if !args.is_object() || !schema.is_valid(&args) {
            return Err(Error::new("arguments"));
        }
        validate_json(&args)?;
        calls.push(Call {
            name: name.into(),
            id: id.into(),
            args,
        });
    }
    Ok(calls)
}
fn answer(items: &[Value]) -> String {
    let has_final = items.iter().any(|v| {
        v["type"] == "message" && v["role"] == "assistant" && v["phase"] == "final_answer"
    });
    items
        .iter()
        .filter(|v| {
            v["type"] == "message"
                && v["role"] == "assistant"
                && (!has_final || v["phase"] == "final_answer")
        })
        .filter_map(|v| v["content"].as_array())
        .flatten()
        .filter_map(|c| match c["type"].as_str()? {
            "output_text" => c["text"].as_str(),
            "refusal" => c["refusal"].as_str(),
            _ => None,
        })
        .collect()
}
fn replayable(v: &Value) -> bool {
    match v["type"].as_str() {
        Some("message") => v["role"] == "assistant",
        Some("function_call") => true,
        Some("reasoning") => v["encrypted_content"].is_string(),
        _ => false,
    }
}
impl Engine {
    pub fn bind_owner(&mut self, owner: Option<String>) {
        if self.owner != owner {
            self.clear();
            self.memory_runs.clear();
            self.sessions.get_mut().clear();
            self.model_usage.clear();
            self.last_usage = Value::Null;
            self.owner = owner;
        }
    }
    pub fn clear(&mut self) {
        self.history.clear();
    }
    pub fn pause(&mut self) {
        self.paused = true;
    }
    pub fn resume(&mut self) {
        self.paused = false;
    }
    pub async fn catalog(&self, provider: &mut impl Provider, peer: &Peer<'_>) -> Result<Value> {
        provider
            .catalog(peer, Instant::now() + Duration::from_secs(30))
            .await
    }
    #[cfg(test)]
    async fn turn(
        &mut self,
        agent: bool,
        params: Value,
        provider: &mut impl Provider,
        peer: &Peer<'_>,
    ) -> Result<Value> {
        self.turn_with_memory(agent, params, provider, peer, None)
            .await
    }
    pub async fn turn_with_memory(
        &mut self,
        agent: bool,
        params: Value,
        provider: &mut impl Provider,
        peer: &Peer<'_>,
        notes: Option<String>,
    ) -> Result<Value> {
        self.last_usage = Value::Null;
        runs::validate_usage_options(&params)?;
        // Serde also accepts structs as positional arrays. A grant must be an
        // explicitly named field in a member object, just as SDK guards expect.
        if !params.is_object()
            || params.get("team").is_some_and(|team| {
                !agent
                    || team["stages"].as_array().is_none_or(|stages| {
                        stages.iter().any(|stage| {
                            stage.as_array().is_none_or(|members| {
                                members.iter().any(|member| !member.is_object())
                            })
                        })
                    })
            })
        {
            return Err(Error::new("invalid_params"));
        }
        if self.paused {
            return Err(Error::new("limit"));
        }
        // An omitted level means provider default. JSON null is not a level.
        if params
            .get("reasoningEffort")
            .is_some_and(|v| !v.is_string())
        {
            return Err(Error::new("invalid_params"));
        }
        let opts: Turn =
            serde_json::from_value(params).map_err(|_| Error::new("invalid_params"))?;
        let limits = runs::Limits::new(&opts, agent)?;
        if opts.text.is_empty() || (!agent && !opts.tools.is_empty()) {
            return Err(Error::new("invalid_params"));
        }
        let team = opts
            .team
            .map(|plan| plan.prepare(opts.reasoning_effort.as_deref()))
            .transpose()?;
        let instructions = opts
            .instructions
            .unwrap_or_else(|| "Reply in the user's language.".into());
        inspect(&opts.text)?;
        inspect(&instructions)?;
        if let Some(model) = &opts.model {
            if model.is_empty() || model.len() > 256 {
                return Err(Error::new("invalid_params"));
            }
            inspect(model)?;
        }
        if let Some(level) = &opts.reasoning_effort {
            if opts.model.is_none() {
                return Err(Error::new("invalid_params"));
            }
            if !crate::api::valid_effort(level) {
                return Err(Error::new("unsupported_reasoning_effort"));
            }
            inspect(level)?;
        }
        let mut input = if agent { vec![] } else { self.history.clone() };
        input.push(json!({"role":"user","content":opts.text}));
        let mut run = runs::Run::new(
            limits,
            opts.persist.unwrap_or(false),
            input,
            instructions,
            runs::Selection {
                model: opts.model,
                reasoning_effort: opts.reasoning_effort,
            },
            notes,
            self.selected_keys.take(),
        );
        run.team = team;
        self.execute(
            run,
            opts.tools,
            opts.tool_identity,
            provider,
            peer,
            if agent {
                runs::Mode::Start
            } else {
                runs::Mode::Chat
            },
        )
        .await
    }
}
#[cfg(test)]
mod tests;

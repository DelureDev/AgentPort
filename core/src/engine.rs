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

mod registry;

#[derive(Default)]
pub struct Engine {
    registry: registry::Registry,
    history: Vec<Value>,
    paused: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Turn {
    text: String,
    model: Option<String>,
    instructions: Option<String>,
    timeout_ms: Option<u64>,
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
    if tools.len() > 64 {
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
    round: u32,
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
        if round >= 4 || seen.len() >= 16 {
            return Err(Error::new("budget"));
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
    items
        .iter()
        .filter(|v| v["type"] == "message" && v["role"] == "assistant")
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
        if self.paused {
            return Err(Error::new("limit"));
        }
        let mut opts: Turn =
            serde_json::from_value(params).map_err(|_| Error::new("invalid_params"))?;
        let millis = opts.timeout_ms.unwrap_or(120000);
        if !(1..=600000).contains(&millis)
            || opts.text.is_empty()
            || (!agent && !opts.tools.is_empty())
        {
            return Err(Error::new("invalid_params"));
        }
        let end = Instant::now() + Duration::from_millis(millis);
        let instructions = opts
            .instructions
            .as_deref()
            .unwrap_or("Reply in the user's language.");
        inspect(&opts.text)?;
        inspect(instructions)?;
        if agent {
            self.registry.include(&mut opts.tools)?;
        }
        let (tools, schemas) = definitions(opts.tools, &self.registry)?;
        let model = match opts.model {
            Some(m) if !m.is_empty() && m.len() <= 256 => {
                inspect(&m)?;
                m
            }
            Some(_) => return Err(Error::new("invalid_params")),
            None => provider.catalog(peer, end).await?[0]["slug"]
                .as_str()
                .ok_or(Error::new("no_models"))?
                .to_owned(),
        };
        let mut input = if agent { vec![] } else { self.history.clone() };
        input.push(json!({"role":"user","content":opts.text}));
        let mut seen = HashSet::new();
        let mut output_size = 0;
        for round in 1..=4 {
            peer.check()?;
            let mut body = json!({"model":model,"instructions":instructions,"input":input,"stream":true,"store":false,"include":["reasoning.encrypted_content"]});
            if let Some(selected) = &notes {
                body["input"]
                    .as_array_mut()
                    .unwrap()
                    .insert(0, json!({"role":"user","content":selected}));
            }
            if !schemas.is_empty() {
                body["tools"] = tools.clone();
            }
            if body.to_string().len() > LIMIT {
                return Err(Error::new("budget"));
            }
            let output = provider.respond(body, peer, end).await?;
            peer.check()?;
            // Validate every call in a completed batch before dispatching any of them.
            let calls = batch(&output.items, &schemas, &mut seen, round)?;
            let text = answer(&output.items);
            input.extend(output.items.into_iter().filter(replayable));
            if calls.is_empty() {
                let reply = if text.is_empty() {
                    if output.text.is_empty() {
                        return Err(Error::new("incomplete"));
                    }
                    input.push(json!({"role":"assistant","content":output.text}));
                    output.text
                } else {
                    text
                };
                if !agent {
                    if serde_json::to_vec(&input)
                        .map_err(|_| Error::new("invalid"))?
                        .len()
                        > LIMIT
                    {
                        return Err(Error::new("budget"));
                    }
                    self.history = input;
                }
                return Ok(json!(reply));
            }
            for call in calls {
                let call_id = call.id.clone();
                let value = within(peer, end, self.registry.invoke(peer, call, round)).await?;
                check_json(&value)?;
                let encoded = value.to_string();
                inspect(&encoded)?;
                output_size += encoded.len();
                if output_size > 1024 * 1024 {
                    return Err(Error::new("budget"));
                }
                input.push(
                    json!({"type":"function_call_output","call_id":call_id,"output":encoded}),
                );
            }
        }
        Err(Error::new("budget"))
    }
}
#[cfg(test)]
mod tests;

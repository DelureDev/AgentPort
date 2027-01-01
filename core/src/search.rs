//! Allowlisted metadata only; web content never authorizes local tools.
use crate::{Error, Result};
use serde_json::{Value, json};
use std::collections::HashSet;

const MAX_CALLS: usize = 128;
const MAX_ENTRIES: usize = 512;
const MAX_METADATA: usize = 1024 * 1024;

pub(crate) fn call_id(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| {
        !s.is_empty()
            && s.len() <= 256
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

fn label(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| s.len() <= 2048 && !s.chars().any(char::is_control))
}

fn source(value: &Value) -> Option<Value> {
    let raw = value["url"].as_str()?;
    if raw.len() > 8192 || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let mut out = json!({"url":url.as_str()});
    if let Some(title) = label(&value["title"]) {
        out["title"] = json!(title);
    }
    Some(out)
}

fn append(list: &mut Vec<Value>, value: Value, max: usize, bytes: &mut usize) -> Result<()> {
    *bytes += serde_json::to_vec(&value)
        .map_err(|_| Error::new("invalid"))?
        .len();
    if list.len() >= max || *bytes > MAX_METADATA {
        return Err(Error::new("budget"));
    }
    list.push(value);
    Ok(())
}

/// Indices from provider annotations count Unicode scalar values within a part.
/// Public indices count UTF-16 code units within the concatenated final answer.
pub(crate) fn report(items: &[Value]) -> Result<Value> {
    let mut calls = Vec::new();
    let mut citations = Vec::new();
    let mut sources = Vec::new();
    let mut call_ids = HashSet::new();
    let mut source_urls = HashSet::new();
    let mut cited = HashSet::new();
    let mut bytes = 0;
    let mut performed = false;
    for item in items.iter().filter(|v| v["type"] == "web_search_call") {
        let Some(id) = call_id(&item["id"]) else {
            continue;
        };
        let Some(status @ ("completed" | "failed" | "in_progress" | "searching")) =
            item["status"].as_str()
        else {
            continue;
        };
        let Some(action @ ("search" | "open_page" | "find_in_page")) =
            item["action"]["type"].as_str()
        else {
            continue;
        };
        if call_ids.insert(id) {
            append(
                &mut calls,
                json!({"id":id,"status":status,"action":action}),
                MAX_CALLS,
                &mut bytes,
            )?;
            performed |= status == "completed" && action == "search";
        }
        if let Some(list) = item["action"]["sources"].as_array() {
            for entry in list {
                if let Some(s) = source(entry)
                    && source_urls.insert(s["url"].as_str().unwrap().to_owned())
                {
                    append(&mut sources, s, MAX_ENTRIES, &mut bytes)?;
                }
            }
        }
    }
    let has_final = items.iter().any(|v| {
        v["type"] == "message" && v["role"] == "assistant" && v["phase"] == "final_answer"
    });
    let mut offset = 0usize;
    for item in items.iter().filter(|v| {
        v["type"] == "message"
            && v["role"] == "assistant"
            && (!has_final || v["phase"] == "final_answer")
    }) {
        let Some(parts) = item["content"].as_array() else {
            continue;
        };
        for part in parts {
            let text = match part["type"].as_str() {
                Some("output_text") => part["text"].as_str(),
                Some("refusal") => part["refusal"].as_str(),
                _ => None,
            };
            let Some(text) = text else { continue };
            if part["type"] == "output_text"
                && let Some(annotations) = part["annotations"].as_array()
            {
                // A single linear pass builds scalar boundary -> UTF-16 offsets.
                let mut boundaries = vec![0usize];
                for ch in text.chars() {
                    boundaries.push(boundaries.last().unwrap() + ch.len_utf16());
                }
                for annotation in annotations.iter().filter(|a| a["type"] == "url_citation") {
                    let Some(mut citation) = source(annotation) else {
                        continue;
                    };
                    let (Some(start), Some(end)) = (
                        annotation["start_index"]
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok()),
                        annotation["end_index"]
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok()),
                    ) else {
                        continue;
                    };
                    if start >= end || end >= boundaries.len() {
                        continue;
                    }
                    let start = offset + boundaries[start];
                    let end = offset + boundaries[end];
                    let key = (citation["url"].as_str().unwrap().to_owned(), start, end);
                    if cited.insert(key) {
                        citation["startIndex"] = json!(start);
                        citation["endIndex"] = json!(end);
                        append(&mut citations, citation, MAX_ENTRIES, &mut bytes)?;
                    }
                }
            }
            offset += text.encode_utf16().count();
        }
    }
    let report = json!({"searchPerformed":performed,"searchCalls":calls,"citations":citations,"sources":sources});
    if serde_json::to_vec(&report)
        .map_err(|_| Error::new("invalid"))?
        .len()
        > MAX_METADATA
    {
        return Err(Error::new("budget"));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str, annotations: Value) -> Value {
        json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":text,"annotations":annotations}]})
    }
    fn citation(start: usize, end: usize) -> Value {
        json!({"type":"url_citation","url":"https://example.com/a","title":"Пример","start_index":start,"end_index":end})
    }
    #[test]
    fn unicode_parts_refusals_and_final_selection() {
        let mut final_message = message(
            "Ж🌍e\u{301}",
            json!([
                citation(1, 4),
                citation(1, 4),
                citation(4, 5),
                citation(2, 1)
            ]),
        );
        final_message["phase"] = json!("final_answer");
        final_message["content"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"type":"refusal","refusal":"😀"}));
        let mut second = message("Я!", json!([citation(0, 1)]));
        second["phase"] = json!("final_answer");
        let out = report(&[
            message("ignored", json!([citation(0, 3)])),
            final_message,
            second,
        ])
        .unwrap();
        assert_eq!(
            out["citations"],
            json!([
                {"url":"https://example.com/a","title":"Пример","startIndex":3,"endIndex":7},
                {"url":"https://example.com/a","title":"Пример","startIndex":7,"endIndex":8}
            ])
        );
    }
    #[test]
    fn calls_sources_and_citations_are_distinct_allowlisted_and_deduped() {
        let call = json!({"type":"web_search_call","id":"ws_1","status":"completed","action":{"type":"search","query":"SECRET","sources":[{"url":"https://example.com/","title":"One","secret":"hidden"},{"url":"https://example.com/"},{"url":"file:///secret"},{"url":"https://user:pass@example.com/"},{"url":"javascript:alert(1)"},{"url":"https://example.com/\n"}]}});
        let out = report(&[call.clone(),call,json!({"type":"web_search_call","id":"ws_2","status":"failed","action":{"type":"open_page"}}),message("x",json!([citation(0,1)]))]).unwrap();
        assert_eq!(out["searchPerformed"], true);
        assert_eq!(out["searchCalls"].as_array().unwrap().len(), 2);
        assert_eq!(
            out["sources"],
            json!([{"url":"https://example.com/","title":"One"}])
        );
        assert_eq!(out["citations"].as_array().unwrap().len(), 1);
        assert!(!out.to_string().contains("SECRET"));
        assert!(!out.to_string().contains("hidden"));
    }
    #[test]
    fn no_invented_search_and_no_unbounded_metadata() {
        for action in ["open_page", "find_in_page", "unknown"] {
            assert_eq!(report(&[json!({"type":"web_search_call","id":"a","status":"completed","action":{"type":action}})]).unwrap()["searchPerformed"],false);
        }
        assert_eq!(
            report(&[message("text", json!([citation(0, 1)]))]).unwrap()["searchPerformed"],
            false
        );
        let calls: Vec<_> = (0..=MAX_CALLS).map(|i|json!({"type":"web_search_call","id":format!("ws_{i}"),"status":"completed","action":{"type":"search"}})).collect();
        assert_eq!(report(&calls).unwrap_err().code, "budget");
        let annotations: Vec<_> = (0..=MAX_ENTRIES).map(|i| citation(i, i + 1)).collect();
        assert_eq!(
            report(&[message(&"a".repeat(MAX_ENTRIES + 1), json!(annotations))])
                .unwrap_err()
                .code,
            "budget"
        );
    }
    #[test]
    fn source_count_metadata_bytes_and_bad_annotations_are_bounded() {
        let sources: Vec<_> = (0..=MAX_ENTRIES)
            .map(|i| json!({"url":format!("https://example.com/{i}")}))
            .collect();
        assert_eq!(report(&[json!({"type":"web_search_call","id":"ws_1","status":"completed","action":{"type":"search","sources":sources}})]).unwrap_err().code,"budget");
        let mut annotations: Vec<_> = (0..MAX_ENTRIES).map(|i| citation(i, i + 1)).collect();
        for a in &mut annotations {
            a["title"] = json!("a".repeat(2048));
        }
        assert_eq!(
            report(&[message(&"a".repeat(MAX_ENTRIES), json!(annotations))])
                .unwrap_err()
                .code,
            "budget"
        );
        let mut invalid = citation(0, 1);
        invalid["start_index"] = json!(-1);
        let mut invalid_url = citation(0, 1);
        invalid_url["url"] = json!("data:text/plain,secret");
        let mut bad_title = citation(0, 1);
        bad_title["title"] = json!("line\nSECRET");
        let out = report(&[message("x", json!([invalid, invalid_url, bad_title]))]).unwrap();
        assert_eq!(
            out["citations"],
            json!([{"url":"https://example.com/a","startIndex":0,"endIndex":1}])
        );
    }
}

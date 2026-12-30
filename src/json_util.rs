use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

const QUERY_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

pub fn clamp_i64(value: i64, min: i64, max: i64) -> i64 {
    value.max(min).min(max)
}

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn at<'a>(mut node: &'a Value, path: &[&str]) -> &'a Value {
    for key in path {
        match node.as_object().and_then(|obj| obj.get(*key)) {
            Some(next) => node = next,
            None => return &Value::Null,
        }
    }
    node
}

pub fn array<'a>(node: &'a Value, path: &[&str]) -> &'a [Value] {
    at(node, path).as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn text(node: &Value, path: &[&str]) -> String {
    match at(node, path) {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

pub fn number(node: &Value, fallback: i64, path: &[&str]) -> i64 {
    match at(node, path) {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i
            } else if let Some(u) = n.as_u64() {
                i64::try_from(u).unwrap_or(fallback)
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() {
                    f as i64
                } else {
                    fallback
                }
            } else {
                fallback
            }
        }
        Value::String(s) => s.trim().parse::<i64>().unwrap_or(fallback),
        _ => fallback,
    }
}

pub fn flag(node: &Value, path: &[&str]) -> bool {
    match at(node, path) {
        Value::Bool(b) => *b,
        Value::String(s) => s == "true",
        _ => false,
    }
}

pub fn first(node: &Value, keys: &[&str]) -> String {
    for key in keys {
        let value = text(node, &[key]);
        if !value.trim().is_empty() {
            return value;
        }
    }
    String::new()
}

pub fn need(node: &Value, key: &str) -> Result<String, String> {
    let value = text(node, &[key]);
    if value.trim().is_empty() {
        return Err(format!("缺少参数：{key}"));
    }
    Ok(value)
}

pub fn url_encode(value: &str) -> String {
    utf8_percent_encode(value, QUERY_ENCODE_SET).to_string()
}

pub fn query(fields: &[(&str, String)]) -> String {
    let mut parts = Vec::with_capacity(fields.len());
    for (k, v) in fields {
        if !v.is_empty() {
            parts.push(format!("{}={}", url_encode(k), url_encode(v)));
        }
    }
    parts.join("&")
}

pub fn records(node: &Value, markers: &[&str]) -> Vec<Map<String, Value>> {
    let mut found = Vec::new();
    collect_records(node, markers, &mut found);
    found
}

fn collect_records(node: &Value, markers: &[&str], found: &mut Vec<Map<String, Value>>) {
    match node {
        Value::Array(items) => {
            for item in items {
                collect_records(item, markers, found);
            }
        }
        Value::Object(map) => {
            if markers.iter().any(|m| map.contains_key(*m)) {
                found.push(map.clone());
                return;
            }
            for (k, v) in map {
                if !matches!(k.as_str(), "materials" | "card" | "pageInfo") {
                    collect_records(v, markers, found);
                }
            }
        }
        _ => {}
    }
}

pub fn ids(node: &Value) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    collect_ids(node, &mut seen, &mut out);
    out
}

fn collect_ids(node: &Value, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    match node {
        Value::Null => {}
        Value::String(s) => {
            for part in s.split(',') {
                let trimmed = part.trim();
                if !trimmed.is_empty() && seen.insert(trimmed.to_owned()) {
                    out.push(trimmed.to_owned());
                }
            }
        }
        Value::Number(n) => {
            let s = n.to_string();
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
        Value::Bool(b) => {
            let s = b.to_string();
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_ids(item, seen, out);
            }
        }
        Value::Object(map) => {
            const CANDIDATE_KEYS: &[&str] = &[
                "questionIds",
                "ids",
                "globalIds",
                "questionId",
                "question_id",
                "globalId",
                "global_id",
                "id",
                "records",
                "rows",
                "items",
                "list",
                "result",
                "values",
                "questions",
                "data",
                "datas",
            ];
            for key in CANDIDATE_KEYS {
                if let Some(val) = map.get(*key) {
                    collect_ids(val, seen, out);
                }
            }
        }
    }
}

pub fn total(node: &Value, fallback: i64) -> i64 {
    let Some(map) = node.as_object() else {
        return fallback;
    };
    for key in ["total", "totalCount", "count", "totalItem"] {
        let value = number(node, -1, &[key]);
        if value >= 0 {
            return value;
        }
    }
    for key in ["data", "datas", "result", "pagination", "pageInfo", "page"] {
        if let Some(nested) = map.get(key) {
            let value = total(nested, -1);
            if value >= 0 {
                return value;
            }
        }
    }
    fallback
}

pub fn choice(value: &Value, multiple: bool) -> Vec<i32> {
    let mut indexes = Vec::new();
    match value {
        Value::Array(items) => {
            for entry in items {
                indexes.extend(choice(entry, false));
            }
        }
        _ => {
            let input = text(value, &[]);
            let trimmed = input.trim();
            if !trimmed.is_empty() {
                if multiple && trimmed.len() >= 2 && trimmed.chars().all(|c| c.is_ascii_digit()) {
                    for ch in trimmed.chars() {
                        if let Some(d) = ch.to_digit(10) {
                            indexes.push(d as i32);
                        }
                    }
                } else {
                    for token in trimmed.split(|c: char| !c.is_ascii_digit()) {
                        if !token.is_empty()
                            && let Ok(parsed) = token.parse::<i32>()
                        {
                            indexes.push(parsed);
                        }
                    }
                }
            }
        }
    }
    indexes.sort_unstable();
    indexes
}

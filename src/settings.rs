use crate::json_util::{at, clamp_i64, flag, number, text};
use serde_json::{Map, Value, json};

pub const APPEARANCE_STORAGE_KEY: &str = "fenbi.appearance";
pub const UI_STATE_STORAGE_KEY: &str = "fenbi.ui_state";

pub fn default_appearance() -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("color".into(), json!("#ffffff"));
    map.insert("backgroundColor".into(), json!("#21222b"));
    map.insert("answerMode".into(), json!("all"));
    map.insert("needLineThrough".into(), json!(false));
    map.insert("fontSize".into(), json!(12));
    map.insert("correctColor".into(), json!("#30c9a1"));
    map.insert("wrongColor".into(), json!("#ff4d4f"));
    map.insert("buttonBorderColor".into(), json!("#ffffff"));
    map.insert("canvasBrushColor".into(), json!("#ff0000"));
    map.insert("canvasBrushWidth".into(), json!(3));
    map
}

pub fn load_appearance(raw: Option<&str>) -> Value {
    let mut result = default_appearance();
    if let Some(saved_str) = raw
        && let Ok(Value::Object(saved)) = serde_json::from_str::<Value>(saved_str)
    {
        for key in default_appearance().keys() {
            if let Some(value) = saved.get(key)
                && !value.is_null()
            {
                result.insert(key.clone(), value.clone());
            }
        }
    }
    Value::Object(result)
}

pub fn merge_appearance(current: &Value, update: &Value) -> Value {
    let mut result = match current.as_object() {
        Some(obj) => obj.clone(),
        None => default_appearance(),
    };
    let defaults = default_appearance();
    for key in defaults.keys() {
        let value = at(update, &[key]);
        if !(value.is_string() || value.is_number() || value.is_boolean()) {
            continue;
        }
        match key.as_str() {
            "fontSize" | "canvasBrushWidth" => {
                let fallback = if key == "fontSize" { 12 } else { 3 };
                result.insert(key.clone(), json!(clamp_i64(number(value, fallback, &[]), 1, 96)));
            }
            "needLineThrough" => {
                result.insert(key.clone(), json!(flag(value, &[])));
            }
            "answerMode" => {
                let mode = if text(value, &[]) == "single" {
                    "single"
                } else {
                    "all"
                };
                result.insert(key.clone(), json!(mode));
            }
            _ => {
                let color = text(value, &[]);
                if is_valid_color(&color) {
                    result.insert(key.clone(), Value::String(color));
                }
            }
        }
    }
    Value::Object(result)
}

fn is_valid_color(value: &str) -> bool {
    if let Some(hex) = value.strip_prefix('#') {
        return (3..=8).contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    !value.is_empty() && value.len() <= 20 && value.chars().all(|c| c.is_ascii_alphabetic())
}

pub fn normalize_cookie(raw: &str) -> Result<String, String> {
    let mut cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n'))
        .collect();
    let trimmed = cleaned.trim();
    let stripped = if trimmed
        .as_bytes()
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"cookie:"))
    {
        trimmed[7..].trim()
    } else {
        trimmed
    };
    cleaned = stripped.to_owned();
    if cleaned.is_empty() {
        return Err("Cookie 不能为空".to_owned());
    }
    if !cleaned
        .bytes()
        .all(|b| (0x20..=0x7E).contains(&b) || b == b'\t')
    {
        return Err("Cookie 包含无法作为 HTTP 请求头的非法字符，请仅复制请求头中的 Cookie 值".to_owned());
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_cookie_inputs() {
        assert_eq!(
            normalize_cookie("  Cookie: sess=abc; userid=1 \r\n").unwrap(),
            "sess=abc; userid=1"
        );
        assert_eq!(
            normalize_cookie("sess=abc;\nuserid=1").unwrap(),
            "sess=abc;userid=1"
        );
        assert!(normalize_cookie("   \n  ").is_err());
        assert!(normalize_cookie("sess=中文").is_err());
    }

    #[test]
    fn validates_and_clamps_appearance_updates() {
        let base = load_appearance(None);
        let merged = merge_appearance(
            &base,
            &json!({
                "fontSize": 200,
                "canvasBrushWidth": 0,
                "answerMode": "single",
                "needLineThrough": true,
                "color": "#112233",
                "backgroundColor": "javascript:alert(1)",
                "correctColor": "green",
                "unknown": "ignored"
            }),
        );
        assert_eq!(merged["fontSize"], 96);
        assert_eq!(merged["canvasBrushWidth"], 1);
        assert_eq!(merged["answerMode"], "single");
        assert_eq!(merged["needLineThrough"], true);
        assert_eq!(merged["color"], "#112233");
        assert_eq!(merged["backgroundColor"], "#21222b");
        assert_eq!(merged["correctColor"], "green");
        assert!(merged.get("unknown").is_none());
    }
}

use crate::json_util::{first, number, text};
use openidea_plugin::{Error, HttpRequest, host};
use serde_json::Value;
use url::Url;

pub const TIKU: &str = "https://tiku.fenbi.com";
pub const KE: &str = "https://ke.fenbi.com";
pub const OLD: &str = "app=web&kav=100&av=121&hav=100&version=3.0.0.0";
pub const NOW: &str = "app=web&kav=125&av=127&hav=125&version=3.0.0.0";
pub const HOME: &str = "app=web&kav=131&av=143&hav=128&version=3.0.0.0";
pub const COMB: &str = "kav=121&av=121&hav=121&app=web";
pub const VIDEO: &str = "kav=100&av=100&hav=100&app=web";

pub const COOKIE_SECRET_NAME: &str = "cookie";
const COOKIE_PLACEHOLDER: &str = "{{secret:cookie}}";

const ACCOUNT_HOSTS: &[&str] = &["tiku.fenbi.com", "ke.fenbi.com", "live.fenbi.com"];

#[derive(Clone, Debug)]
pub struct RawResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl RawResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub trait Transport {
    fn call_json(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, String>;
    fn call_form(&self, url: &str, form_body: &str) -> Result<Value, String>;
    fn fetch_raw(
        &self,
        url: &str,
        headers: &[(String, String)],
        with_cookie: bool,
        timeout_ms: u32,
    ) -> Result<RawResponse, String>;
}

pub fn content_uri(raw: &str) -> Result<Url, String> {
    parse_fenbi_uri(raw, &[".fenbi.com", ".fbstatic.cn"], "不受信任的粉笔内容地址")
}

pub fn image_uri(raw: &str) -> Result<Url, String> {
    parse_fenbi_uri(
        raw,
        &[".fenbi.com", ".fbstatic.cn", ".fbcontent.cn"],
        "不受信任的图片地址",
    )
}

pub fn media_uri(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "无效的媒体地址".to_owned())?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = host == "live.fenbi.com"
        || host.ends_with(".fbstatic.cn")
        || host.ends_with(".fbcontent.cn");
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !allowed
    {
        return Err("不支持的媒体地址".to_owned());
    }
    Ok(url)
}

fn parse_fenbi_uri(raw: &str, allowed_suffixes: &[&str], err_msg: &str) -> Result<Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(err_msg.to_owned());
    }
    let normalized = if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_owned()
    };
    let base = Url::parse(TIKU).expect("valid base url");
    let mut url = base.join(&normalized).map_err(|_| err_msg.to_owned())?;
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if !matches!(url.scheme(), "http" | "https")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !allowed_suffixes.iter().any(|suffix| host.ends_with(suffix))
    {
        return Err(err_msg.to_owned());
    }
    if url.scheme() == "http" {
        let _ = url.set_scheme("https");
    }
    Ok(url)
}

pub fn is_account_host(host: &str) -> bool {
    ACCOUNT_HOSTS.contains(&host)
}

pub struct HostTransport;

impl HostTransport {
    fn send_api(
        &self,
        method: &str,
        url: &str,
        content_type: &str,
        body: Option<Vec<u8>>,
    ) -> Result<Value, String> {
        let uri = content_uri(url)?;
        let host = uri.host_str().unwrap_or("");
        let needs_cookie = is_account_host(host);
        if needs_cookie && !host::secret_is_set(COOKIE_SECRET_NAME) {
            return Err("请先点击上方「账号设置」填写粉笔 Cookie".to_owned());
        }
        let mut req = HttpRequest {
            method: method.to_owned(),
            url: uri.as_str().to_owned(),
            headers: vec![
                ("Accept".into(), "application/json, text/plain, */*".into()),
                ("Content-Type".into(), content_type.into()),
                (
                    "User-Agent".into(),
                    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36".into(),
                ),
                ("Referer".into(), "https://www.fenbi.com/".into()),
            ],
            body,
            timeout_ms: Some(15_000),
        };
        if needs_cookie {
            req.headers
                .push(("Cookie".into(), COOKIE_PLACEHOLDER.into()));
        }
        let response = host::fetch(&req).map_err(format_host_error)?;
        if !(200..300).contains(&response.status) {
            let extra = if response.status == 401 || response.status == 403 {
                "，请检查登录或访问权限"
            } else {
                ""
            };
            return Err(format!("请求失败：HTTP {}{extra}", response.status));
        }
        let text_body = response.text();
        if text_body.trim().is_empty() {
            return Ok(Value::Null);
        }
        let parsed: Value = serde_json::from_str(&text_body)
            .map_err(|_| "服务未返回有效数据，请检查登录状态".to_owned())?;
        if number(&parsed, 0, &["code"]) < 0 && text(&parsed, &["msg"]) != "needPayment" {
            let msg = first(&parsed, &["msg", "message"]);
            return Err(if msg.trim().is_empty() {
                "粉笔服务拒绝了请求".to_owned()
            } else {
                msg
            });
        }
        Ok(parsed)
    }
}

impl Transport for HostTransport {
    fn call_json(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, String> {
        let bytes = match body {
            Some(v) => Some(
                serde_json::to_vec(v).map_err(|e| format!("序列化请求数据失败：{e}"))?,
            ),
            None => None,
        };
        self.send_api(method, url, "application/json;charset=UTF-8", bytes)
    }

    fn call_form(&self, url: &str, form_body: &str) -> Result<Value, String> {
        self.send_api(
            "POST",
            url,
            "application/x-www-form-urlencoded;charset=UTF-8",
            Some(form_body.as_bytes().to_vec()),
        )
    }

    fn fetch_raw(
        &self,
        url: &str,
        headers: &[(String, String)],
        with_cookie: bool,
        timeout_ms: u32,
    ) -> Result<RawResponse, String> {
        let mut req = HttpRequest {
            method: "GET".into(),
            url: url.to_owned(),
            headers: headers.to_vec(),
            body: None,
            timeout_ms: Some(timeout_ms),
        };
        if with_cookie && host::secret_is_set(COOKIE_SECRET_NAME) {
            req.headers
                .push(("Cookie".into(), COOKIE_PLACEHOLDER.into()));
        }
        let response = host::fetch(&req).map_err(format_host_error)?;
        Ok(RawResponse {
            status: response.status,
            headers: response.headers,
            body: response.body,
        })
    }
}

fn format_host_error(err: Error) -> String {
    match err {
        Error::Denied(cap) => {
            format!("缺少插件权限（{cap}），请在「设置 › 插件 › Fenbi Tools」中允许该权限")
        }
        Error::Cancelled => "请求已取消".to_owned(),
        Error::Invalid(msg) | Error::NotFound(msg) | Error::Failed(msg) => {
            if msg.trim().is_empty() {
                "网络请求失败，请稍后重试".to_owned()
            } else {
                format!("网络请求失败：{msg}")
            }
        }
        Error::Stale => "请求状态已过期，请重试".to_owned(),
    }
}

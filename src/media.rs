use crate::remote::{Transport, image_uri, media_uri};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use std::collections::VecDeque;
use url::Url;

const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_MEDIA_BYTES: usize = 5 * 1024 * 1024 + 512 * 1024;
const MAX_PLAYLIST_BYTES: usize = 2 * 1024 * 1024;
const MAX_CACHED_IMAGES: usize = 64;
const MAX_CACHE_TOTAL_BYTES: usize = 10 * 1024 * 1024;

#[derive(Default)]
pub struct ImageCache {
    entries: VecDeque<(String, String)>,
    total_bytes: usize,
}

impl ImageCache {
    pub fn get(&self, url: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == url)
            .map(|(_, v)| v.as_str())
    }

    pub fn insert(&mut self, url: String, data_url: String) {
        let size = data_url.len();
        if size > MAX_CACHE_TOTAL_BYTES / 2 {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &url)
            && let Some((_, old)) = self.entries.remove(pos)
        {
            self.total_bytes = self.total_bytes.saturating_sub(old.len());
        }
        while (self.entries.len() >= MAX_CACHED_IMAGES
            || self.total_bytes + size > MAX_CACHE_TOTAL_BYTES)
            && !self.entries.is_empty()
        {
            if let Some((_, oldest)) = self.entries.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(oldest.len());
            }
        }
        self.total_bytes += size;
        self.entries.push_back((url, data_url));
    }
}

pub fn fetch_image(
    transport: &dyn Transport,
    cache: &mut ImageCache,
    raw_url: &str,
) -> Result<String, String> {
    let url = image_uri(raw_url)?;
    let key = url.as_str().to_owned();
    if let Some(cached) = cache.get(&key) {
        return Ok(cached.to_owned());
    }
    let headers = vec![
        ("Accept".into(), "image/avif,image/webp,image/png,image/jpeg,image/gif,*/*;q=0.8".into()),
        ("Referer".into(), "https://spa.fenbi.com/".into()),
    ];
    let resp = transport.fetch_raw(&key, &headers, false, 15_000)?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("图片加载失败：HTTP {}", resp.status));
    }
    if resp.body.len() > MAX_IMAGE_BYTES {
        return Err("图片过大，无法内联显示".to_owned());
    }
    let mime = detect_image_mime(resp.header("content-type"), &resp.body)?;
    let data_url = format!("data:{mime};base64,{}", BASE64.encode(&resp.body));
    cache.insert(key, data_url.clone());
    Ok(data_url)
}

fn detect_image_mime(header: Option<&str>, body: &[u8]) -> Result<&'static str, String> {
    if body.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok("image/png");
    }
    if body.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok("image/jpeg");
    }
    if body.starts_with(b"GIF87a") || body.starts_with(b"GIF89a") {
        return Ok("image/gif");
    }
    if body.len() >= 12 && &body[0..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        return Ok("image/webp");
    }
    if let Some(raw) = header {
        let base = raw.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        return match base.as_str() {
            "image/png" => Ok("image/png"),
            "image/jpeg" | "image/jpg" => Ok("image/jpeg"),
            "image/gif" => Ok("image/gif"),
            "image/webp" => Ok("image/webp"),
            "image/bmp" => Ok("image/bmp"),
            "image/avif" => Ok("image/avif"),
            _ => Err("不支持的图片格式".to_owned()),
        };
    }
    Err("不支持的图片格式".to_owned())
}

pub fn rewrite_playlist(body: &str, source: &Url) -> String {
    let mut out = String::with_capacity(body.len() + 256);
    for raw_line in body.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with('#') {
            out.push_str(&rewrite_uri_attributes(line, source));
        } else if !line.trim().is_empty() {
            out.push_str(&resolve_media_link(source, line.trim()));
        }
        out.push('\n');
    }
    out
}

fn rewrite_uri_attributes(line: &str, source: &Url) -> String {
    let mut result = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(pos) = rest.find("URI=\"") {
        result.push_str(&rest[..pos + 5]);
        let after = &rest[pos + 5..];
        if let Some(end) = after.find('"') {
            let value = &after[..end];
            result.push_str(&resolve_media_link(source, value));
            result.push('"');
            rest = &after[end + 1..];
        } else {
            result.push_str(after);
            return result;
        }
    }
    result.push_str(rest);
    result
}

fn resolve_media_link(source: &Url, value: &str) -> String {
    match source.join(value).ok().and_then(|u| media_uri(u.as_str()).ok()) {
        Some(valid) => valid.into(),
        None => "about:blank".to_owned(),
    }
}

fn is_valid_range_header(range: &str) -> bool {
    let Some(rest) = range.strip_prefix("bytes=") else {
        return false;
    };
    let Some((start, end)) = rest.split_once('-') else {
        return false;
    };
    start.chars().all(|c| c.is_ascii_digit())
        && end.chars().all(|c| c.is_ascii_digit())
        && (!start.is_empty() || !end.is_empty())
}

pub fn fetch_media(
    transport: &dyn Transport,
    raw_url: &str,
    range: Option<&str>,
) -> Result<Value, String> {
    let url = media_uri(raw_url)?;
    let host = url.host_str().unwrap_or("");
    let mut headers = vec![
        ("Accept".into(), "*/*".into()),
        ("Referer".into(), "https://spa.fenbi.com/".into()),
        ("Origin".into(), "https://spa.fenbi.com".into()),
    ];
    if let Some(r) = range
        && is_valid_range_header(r)
    {
        headers.push(("Range".into(), r.to_owned()));
    }
    let with_cookie = host == "live.fenbi.com";
    let resp = transport.fetch_raw(url.as_str(), &headers, with_cookie, 20_000)?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("媒体加载失败：HTTP {}", resp.status));
    }
    let is_playlist = resp.body.starts_with(b"#EXTM3U");
    if is_playlist {
        if resp.body.len() > MAX_PLAYLIST_BYTES {
            return Err("播放列表过大".to_owned());
        }
        let body_str = String::from_utf8_lossy(&resp.body);
        let rewritten = rewrite_playlist(&body_str, &url);
        return Ok(json!({
            "url": url.as_str(),
            "status": resp.status,
            "contentType": "application/vnd.apple.mpegurl",
            "isPlaylist": true,
            "text": rewritten,
        }));
    }
    if resp.body.len() > MAX_MEDIA_BYTES {
        return Err("媒体分片过大，请点击「打开媒体地址」在浏览器中观看".to_owned());
    }
    let content_type = resp
        .header("content-type")
        .unwrap_or("application/octet-stream")
        .to_owned();
    let content_range = resp.header("content-range").map(str::to_owned);
    Ok(json!({
        "url": url.as_str(),
        "status": resp.status,
        "contentType": content_type,
        "contentRange": content_range,
        "isPlaylist": false,
        "base64": BASE64.encode(&resp.body),
    }))
}

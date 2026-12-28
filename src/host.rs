// SPDX-License-Identifier: MIT

//! Safe wrappers around the DevOsd host functions (WASM import module `devosd`).
//!
//! On `wasm32-unknown-unknown` the wrappers call the real host imports declared in plugin model
//! v2 (module `devosd`). On other targets (unit tests, `cargo test`) shims are used:
//! `http_request` returns no response, `secret_get` returns `None` and `log` is a no-op.

use crate::Error;
use std::collections::BTreeMap;

/// Log levels accepted by the host `log` import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum LogLevel {
    /// Debug (`0`).
    Debug = 0,
    /// Info (`1`, default).
    #[default]
    Info = 1,
    /// Warning (`2`).
    Warn = 2,
    /// Error (`3`).
    Error = 3,
}

impl LogLevel {
    /// Numeric value passed to the host import.
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

#[cfg(target_arch = "wasm32")]
mod raw {
    #[link(wasm_import_module = "devosd")]
    unsafe extern "C" {
        pub fn http_request(req_ptr: i32, req_len: i32) -> i64;
        pub fn secret_get(name_ptr: i32, name_len: i32) -> i64;
        pub fn log(level: i32, msg_ptr: i32, msg_len: i32);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod raw {
    pub unsafe fn http_request(_req_ptr: i32, _req_len: i32) -> i64 {
        0
    }

    pub unsafe fn secret_get(_name_ptr: i32, _name_len: i32) -> i64 {
        0
    }

    pub unsafe fn log(_level: i32, _msg_ptr: i32, _msg_len: i32) {}
}

/// HTTP request for the host `http_request` function.
///
/// Allowed methods: `GET` (default), `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`. The URL must be
/// `https://<host>` on port 443 for a host listed in the manifest `capabilities.http`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// HTTP method (defaults to `GET`).
    pub method: String,
    /// Absolute `https://` URL to an allowlisted host.
    pub url: String,
    /// Optional request headers.
    pub headers: Vec<(String, String)>,
    /// Optional request body (max 1 MiB, host-enforced).
    pub body: Option<String>,
}

impl HttpRequest {
    /// Creates a request with an explicit method and URL.
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    /// Creates a `GET` request.
    pub fn get(url: impl Into<String>) -> Self {
        Self::new("GET", url)
    }

    /// Creates a `POST` request.
    pub fn post(url: impl Into<String>) -> Self {
        Self::new("POST", url)
    }

    /// Creates a `PUT` request.
    pub fn put(url: impl Into<String>) -> Self {
        Self::new("PUT", url)
    }

    /// Creates a `PATCH` request.
    pub fn patch(url: impl Into<String>) -> Self {
        Self::new("PATCH", url)
    }

    /// Creates a `DELETE` request.
    pub fn delete(url: impl Into<String>) -> Self {
        Self::new("DELETE", url)
    }

    /// Creates a `HEAD` request.
    pub fn head(url: impl Into<String>) -> Self {
        Self::new("HEAD", url)
    }

    /// Adds a request header.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Sets the request body.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Serializes the request to the `http_request` request JSON.
    pub fn to_json(&self) -> String {
        let mut object = serde_json::Map::new();
        object.insert("method".into(), self.method.clone().into());
        object.insert("url".into(), self.url.clone().into());
        if !self.headers.is_empty() {
            let mut headers = serde_json::Map::new();
            for (name, value) in &self.headers {
                headers.insert(name.clone(), value.clone().into());
            }
            object.insert("headers".into(), headers.into());
        }
        if let Some(body) = &self.body {
            object.insert("body".into(), body.clone().into());
        }
        serde_json::Value::Object(object).to_string()
    }

    /// Sends the request through the host `http_request` function.
    pub fn send(&self) -> crate::Result<HttpResponse> {
        http_request(self)
    }
}

/// HTTP response returned by the host `http_request` function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code (3xx redirects are returned as-is; redirects are never followed).
    pub status: u16,
    /// Response headers (lowercase names).
    pub headers: BTreeMap<String, String>,
    /// Response body decoded as UTF-8.
    pub body: String,
}

impl HttpResponse {
    /// Returns `true` for 2xx status codes.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Parses the body as JSON.
    pub fn json(&self) -> crate::Result<serde_json::Value> {
        Ok(serde_json::from_str(&self.body)?)
    }
}

/// Sends an HTTP request through the host `http_request` function.
///
/// The host enforces the manifest HTTP allowlist, `https://` on port 443, a 15 s timeout and a
/// 2 MiB response cap. Host-level failures are returned as [`Error::Host`] with a code such as
/// `not_allowed`, `invalid_request`, `timeout`, `too_large` or `network`.
pub fn http_request(request: &HttpRequest) -> crate::Result<HttpResponse> {
    let payload = request.to_json();
    let packed = unsafe { raw::http_request(payload.as_ptr() as i32, payload.len() as i32) };
    let bytes = unsafe { take_packed(packed) }
        .ok_or_else(|| Error::Message("http_request: host returned no response".to_string()))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::InvalidResponse("http_response is not valid UTF-8".to_string()))?;
    parse_http_response(&text)
}

fn parse_http_response(text: &str) -> crate::Result<HttpResponse> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| Error::InvalidResponse(format!("invalid HTTP response JSON: {e}")))?;
    if let Some(code) = value.get("error").and_then(serde_json::Value::as_str) {
        let message = value
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        return Err(Error::Host {
            code: code.to_string(),
            message,
        });
    }
    let status = value
        .get("status")
        .and_then(serde_json::Value::as_u64)
        .and_then(|s| u16::try_from(s).ok())
        .ok_or_else(|| Error::InvalidResponse("missing or invalid 'status'".to_string()))?;
    let mut headers = BTreeMap::new();
    if let Some(map) = value.get("headers").and_then(serde_json::Value::as_object) {
        for (name, header_value) in map {
            if let Some(text) = header_value.as_str() {
                headers.insert(name.clone(), text.to_string());
            }
        }
    }
    let body = value
        .get("body")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

/// Reads a secret declared in the manifest `capabilities.secrets`.
///
/// Returns `None` when the secret is not set, empty, longer than 64 bytes, or not declared in
/// the manifest. Secret values are never part of the settings input JSON and must never be
/// logged.
pub fn secret_get(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 64 {
        return None;
    }
    let packed = unsafe { raw::secret_get(name.as_ptr() as i32, name.len() as i32) };
    let bytes = unsafe { take_packed(packed) }?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes a message to the host's per-plugin log ring buffer (last 256 entries).
///
/// Messages are capped at 512 bytes by the host. Never log secret values.
pub fn log(level: LogLevel, msg: &str) {
    let mut len = msg.len().min(512);
    while len > 0 && !msg.is_char_boundary(len) {
        len -= 1;
    }
    unsafe {
        raw::log(level.as_i32(), msg.as_ptr() as i32, len as i32);
    }
}

/// Copies a host-returned packed string out of linear memory and frees it via `devosd_free`.
///
/// # Safety
/// `packed` must be a value returned by a host function (or `0`).
unsafe fn take_packed(packed: i64) -> Option<Vec<u8>> {
    if packed == 0 {
        return None;
    }
    let bits = packed as u64;
    let ptr = (bits & 0xFFFF_FFFF) as u32;
    let len = (bits >> 32) as u32;
    if ptr == 0 || len == 0 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec();
    unsafe { crate::abi::free(ptr as i32, len as i32) };
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_json_shape() {
        let req = HttpRequest::get("https://api.notion.com/v1/x")
            .header("Authorization", "Bearer t")
            .body("{}");
        let value: serde_json::Value = serde_json::from_str(&req.to_json()).unwrap();
        assert_eq!(value["method"], "GET");
        assert_eq!(value["url"], "https://api.notion.com/v1/x");
        assert_eq!(value["headers"]["Authorization"], "Bearer t");
        assert_eq!(value["body"], "{}");

        let bare: serde_json::Value =
            serde_json::from_str(&HttpRequest::post("https://a.example").to_json()).unwrap();
        assert_eq!(bare["method"], "POST");
        assert!(bare.get("headers").is_none());
        assert!(bare.get("body").is_none());
    }

    #[test]
    fn parses_success_and_error_responses() {
        let parsed = parse_http_response(
            r#"{"status":200,"headers":{"content-type":"application/json"},"body":"{}"}"#,
        )
        .unwrap();
        assert!(parsed.is_success());
        assert_eq!(parsed.status, 200);
        assert_eq!(parsed.headers["content-type"], "application/json");
        assert_eq!(parsed.json().unwrap(), serde_json::json!({}));

        let err = parse_http_response(
            r#"{"error":"not_allowed","message":"host not in allowlist"}"#,
        )
        .unwrap_err();
        assert_eq!(err.host_code(), Some("not_allowed"));
        assert!(err.to_string().contains("host not in allowlist"));

        assert!(matches!(
            parse_http_response(r#"{"status":"oops"}"#),
            Err(Error::InvalidResponse(_))
        ));
    }

    #[test]
    fn native_shims_return_none_and_errors() {
        let ctx_err = http_request(&HttpRequest::get("https://example.com")).unwrap_err();
        assert!(ctx_err.to_string().contains("host returned no response"));
        assert_eq!(secret_get("token"), None);
        assert_eq!(secret_get(""), None);
        log(LogLevel::Info, "native no-op");
    }
}

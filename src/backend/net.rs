//! The internet and the Keychain. Everything goes over HTTPS and is read-only.
use serde_json::Value;
use std::{process::Command, sync::LazyLock, time::Duration};
use ureq::Agent;

pub struct Response { pub status: u16, pub suspicious: bool, body: Vec<u8> }
impl Response {
    pub fn is_ok(&self) -> bool { (200..300).contains(&self.status) }
    pub fn json(&self) -> Result<Value, String> { serde_json::from_slice(&self.body).map_err(|_| "llegó algo que no se entiende".into()) }
    pub fn text(self) -> Result<String, String> { String::from_utf8(self.body).map_err(|_| "llegó algo que no se entiende".into()) }
}
static AGENT: LazyLock<Agent> = LazyLock::new(|| Agent::config_builder().https_only(true).http_status_as_error(false).max_redirects(0).user_agent("Mozilla/5.0").build().into());

/// Never follows redirects: a secret must not end up on another site.
pub fn request(url: &str, headers: &[(&str, &str)], seconds: u64) -> Result<Response, String> {
    let offline = |_| "sin conexión".to_string();
    let mut p = AGENT.get(url).config().timeout_global(Some(Duration::from_secs(seconds))).build();
    for (k, v) in headers { p = p.header(*k, *v); }
    let mut r = p.call().map_err(offline)?;
    let suspicious = r.headers().get("x-seraph-loginreason").and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("AUTHENTICATED_FAILED") || v.contains("AUTHENTICATION_DENIED"));
    Ok(Response { status: r.status().as_u16(), suspicious, body: r.body_mut().with_config().limit(60_000_000).read_to_vec().map_err(offline)? })
}
/// `a=b&c=d`, with everything that is not a letter or a number written as `%XX`.
pub fn query(v: &[(&str, &str)]) -> String { v.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&") }
pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect() }

pub struct Secret { pub key: String, pub account: String }
/// The secret stored in the Keychain under that name. `None` if it is missing.
pub fn secret(service: &str) -> Option<Secret> {
    let request = |a: &[&str]| Command::new("/usr/bin/security").args(a).output().ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok());
    let key = request(&["find-generic-password", "-s", service, "-w"])?.trim().to_string();
    let data = request(&["find-generic-password", "-s", service])?;
    let account = data.lines().find_map(|l| l.trim().strip_prefix("\"acct\"<blob>=\"")?.strip_suffix('"')).unwrap_or("").to_string();
    (!key.is_empty()).then_some(Secret { key, account })
}

#[cfg(test)]
mod tests {
    #[test]
    fn urls_are_encoded_safely() { assert_eq!(super::query(&[("$a", "b c'ñ"), ("d", "1")]), "%24a=b%20c%27%C3%B1&d=1"); }
}

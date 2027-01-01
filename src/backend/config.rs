//! Where the user's data lives. Kept out of the code, in `~/Library/Application Support/Niwa/config.json`.
use super::{disk, value::*};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub name: String,
    pub data: PathBuf,
    /// iCloud folder shared by the Mac and the iPhone.
    pub cloud: Option<PathBuf>,
    pub finances: Option<PathBuf>,
    pub purchases: Option<PathBuf>,
    pub watch: Vec<PathBuf>,
    /// Jira site and the name of its secret in the Keychain.
    pub jira: Option<(String, String)>,
    pub calendar: Option<String>,
    pub hevy: Option<String>,
    /// Port of another app that uses the same data: while it is open, ask it instead.
    pub port: Option<u16>,
}
fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
pub fn default_path() -> PathBuf { home().join("Library/Application Support/Niwa/config.json") }
fn path(v: &Value) -> Option<PathBuf> { let s = v.as_str().filter(|s| !s.is_empty())?; Some(s.strip_prefix("~/").map_or_else(|| s.into(), |r| home().join(r))) }

impl Config {
    /// Without a file there is no config and the app shows the sample.
    pub fn read(f: &Path) -> Result<Option<Self>, String> { disk::read(f)?.map(|v| Self::parse(&v)).transpose() }
    fn parse(v: &Value) -> Result<Self, String> {
        let t = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
        let jira = match (t(&v["jira"]["site"]), t(&v["jira"]["secret"])) {
            (Some(s), Some(k)) => if s.starts_with("https://") { Some((s.trim_end_matches('/').to_string(), k)) } else { return Err("config.json: the Jira site must start with https://".into()) },
            _ => None,
        };
        Ok(Self {
            name: field(v, "name").into(), data: path(&v["data"]).unwrap_or_else(|| default_path().with_file_name("data")), cloud: path(&v["cloud"]), finances: path(&v["finances"]), purchases: path(&v["purchases"]),
            watch: list(&v["watch"]).iter().filter_map(path).collect(), jira, calendar: t(&v["calendar"]["secret"]), hevy: t(&v["hevy"]["secret"]), port: v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    #[test]
    fn anything_left_out_is_off() {
        let c = Config::parse(&json!({"name": "Alex", "data": "~/data", "jira": {"site": "https://x.atlassian.net/", "secret": "k"}, "port": 0})).unwrap();
        assert_eq!(c, Config { name: "Alex".into(), data: home().join("data"), jira: Some(("https://x.atlassian.net".into(), "k".into())), ..Default::default() });
        assert!(Config::parse(&json!({"jira": {"site": "http://x", "secret": "k"}})).is_err() && Config::read(Path::new("/does/not/exist")).unwrap().is_none());
    }
}

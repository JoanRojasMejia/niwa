//! Dónde están los datos de quien usa la app. Vive fuera del código, en `~/Library/Application Support/Niwa/config.json`.
use super::{disco, valor::*};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub nombre: String,
    pub datos: PathBuf,
    /// Carpeta de iCloud que comparten el Mac y el iPhone.
    pub nube: Option<PathBuf>,
    pub finanzas: Option<PathBuf>,
    pub compras: Option<PathBuf>,
    pub reloj: Vec<PathBuf>,
    /// Sitio de Jira y nombre de su llave en el Llavero.
    pub jira: Option<(String, String)>,
    pub calendario: Option<String>,
    pub hevy: Option<String>,
    /// Puerto de otra app que use los mismos datos: mientras esté abierta, se le piden a ella.
    pub puerto: Option<u16>,
}
fn casa() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
pub fn lugar() -> PathBuf { casa().join("Library/Application Support/Niwa/config.json") }
fn ruta(v: &Value) -> Option<PathBuf> { let s = v.as_str().filter(|s| !s.is_empty())?; Some(s.strip_prefix("~/").map_or_else(|| s.into(), |r| casa().join(r))) }

impl Config {
    /// Sin archivo no hay configuración y la app muestra el ejemplo.
    pub fn leer(f: &Path) -> Result<Option<Self>, String> { disco::leer(f)?.map(|v| Self::de(&v)).transpose() }
    fn de(v: &Value) -> Result<Self, String> {
        let t = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
        let jira = match (t(&v["jira"]["sitio"]), t(&v["jira"]["llave"])) {
            (Some(s), Some(k)) => if s.starts_with("https://") { Some((s.trim_end_matches('/').to_string(), k)) } else { return Err("config.json: el sitio de Jira empieza por https://".into()) },
            _ => None,
        };
        Ok(Self {
            nombre: de(v, "nombre").into(), datos: ruta(&v["datos"]).unwrap_or_else(|| lugar().with_file_name("datos")), nube: ruta(&v["nube"]), finanzas: ruta(&v["finanzas"]), compras: ruta(&v["compras"]),
            reloj: lista(&v["reloj"]).iter().filter_map(ruta).collect(), jira, calendario: t(&v["calendario"]["llave"]), hevy: t(&v["hevy"]["llave"]), puerto: v["puerto"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0),
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*; use serde_json::json;
    #[test]
    fn lo_que_no_se_escribe_queda_apagado() {
        let c = Config::de(&json!({"nombre": "Alex", "datos": "~/datos", "jira": {"sitio": "https://x.atlassian.net/", "llave": "k"}, "puerto": 0})).unwrap();
        assert_eq!(c, Config { nombre: "Alex".into(), datos: casa().join("datos"), jira: Some(("https://x.atlassian.net".into(), "k".into())), ..Default::default() });
        assert!(Config::de(&json!({"jira": {"sitio": "http://x", "llave": "k"}})).is_err() && Config::leer(Path::new("/no/existe")).unwrap().is_none());
    }
}

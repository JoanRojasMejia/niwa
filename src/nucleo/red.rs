//! Internet y el Llavero. Todo va por HTTPS y solo se lee.
use serde_json::Value;
use std::{process::Command, sync::LazyLock, time::Duration};
use ureq::Agent;

pub struct Respuesta { pub estado: u16, pub sospecha: bool, cuerpo: Vec<u8> }
impl Respuesta {
    pub fn bien(&self) -> bool { (200..300).contains(&self.estado) }
    pub fn json(&self) -> Result<Value, String> { serde_json::from_slice(&self.cuerpo).map_err(|_| "llegó algo que no se entiende".into()) }
    pub fn texto(self) -> Result<String, String> { String::from_utf8(self.cuerpo).map_err(|_| "llegó algo que no se entiende".into()) }
}
static AGENTE: LazyLock<Agent> = LazyLock::new(|| Agent::config_builder().https_only(true).http_status_as_error(false).max_redirects(0).user_agent("Mozilla/5.0").build().into());

/// Nunca sigue desvíos: una llave no puede terminar en otro sitio.
pub fn pedir(url: &str, cabezas: &[(&str, &str)], segundos: u64) -> Result<Respuesta, String> {
    let sin = |_| "sin conexión".to_string();
    let mut p = AGENTE.get(url).config().timeout_global(Some(Duration::from_secs(segundos))).build();
    for (k, v) in cabezas { p = p.header(*k, *v); }
    let mut r = p.call().map_err(sin)?;
    let sospecha = r.headers().get("x-seraph-loginreason").and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("AUTHENTICATED_FAILED") || v.contains("AUTHENTICATION_DENIED"));
    Ok(Respuesta { estado: r.status().as_u16(), sospecha, cuerpo: r.body_mut().with_config().limit(60_000_000).read_to_vec().map_err(sin)? })
}
/// `a=b&c=d`, con todo lo que no sea letra o número escrito como `%XX`.
pub fn consulta(v: &[(&str, &str)]) -> String { v.iter().map(|(k, v)| format!("{}={}", codificar(k), codificar(v))).collect::<Vec<_>>().join("&") }
pub fn codificar(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect() }

pub struct Llave { pub clave: String, pub cuenta: String }
/// La llave guardada en el Llavero con ese nombre. Si falta, `None`.
pub fn llave(servicio: &str) -> Option<Llave> {
    let pedir = |a: &[&str]| Command::new("/usr/bin/security").args(a).output().ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok());
    let clave = pedir(&["find-generic-password", "-s", servicio, "-w"])?.trim().to_string();
    let datos = pedir(&["find-generic-password", "-s", servicio])?;
    let cuenta = datos.lines().find_map(|l| l.trim().strip_prefix("\"acct\"<blob>=\"")?.strip_suffix('"')).unwrap_or("").to_string();
    (!clave.is_empty()).then_some(Llave { clave, cuenta })
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn las_direcciones_se_escriben_seguras() { assert_eq!(super::consulta(&[("$a", "b c'ñ"), ("d", "1")]), "%24a=b%20c%27%C3%B1&d=1"); }
}

//! Los archivos JSON de la app. Cada uno se escribe aparte y luego se cambia de una vez: nunca queda a medias.
use super::valor;
use serde_json::Value;
use std::{fs, io::ErrorKind, path::{Path, PathBuf}, sync::atomic::{AtomicUsize, Ordering}};

pub struct Disco { pub carpeta: PathBuf }
impl Disco {
    pub fn leer(&self, n: &str) -> Result<Option<Value>, String> { leer(&self.carpeta.join(n)) }
    pub fn leer_o(&self, n: &str, falta: Value) -> Result<Value, String> { Ok(self.leer(n)?.unwrap_or(falta)) }
    pub fn guardar(&self, n: &str, v: &Value) -> Result<(), String> { escribir(&self.carpeta.join(n), &valor::con_sangria(v)) }
}
pub fn leer(f: &Path) -> Result<Option<Value>, String> {
    match fs::read(f) {
        Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|_| format!("{} está dañado", nombre(f))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(problema(f, &e)),
    }
}
pub fn texto(f: &Path) -> Result<String, String> { fs::read_to_string(f).map_err(|e| problema(f, &e)) }
pub fn escribir(f: &Path, b: &[u8]) -> Result<(), String> {
    static TURNO: AtomicUsize = AtomicUsize::new(0);
    if let Some(c) = f.parent() { fs::create_dir_all(c).map_err(|e| problema(c, &e))?; }
    let t = f.with_extension(format!("{}-{}.tmp", std::process::id(), TURNO.fetch_add(1, Ordering::Relaxed)));
    fs::write(&t, b).and_then(|()| fs::rename(&t, f)).map_err(|e| { let _ = fs::remove_file(&t); problema(f, &e) })
}
fn nombre(f: &Path) -> String { f.file_name().unwrap_or_default().to_string_lossy().into() }
pub fn problema(f: &Path, e: &std::io::Error) -> String {
    format!("{} {}", match e.kind() { ErrorKind::NotFound => "no encontré", ErrorKind::PermissionDenied => "macOS no me deja abrir", _ => "no pude abrir" }, nombre(f))
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    /// Una carpeta nueva para cada prueba; se borra al terminar.
    pub struct Temporal(pub PathBuf);
    impl Temporal { pub fn nueva(n: &str) -> Self { let c = std::env::temp_dir().join(format!("niwa-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&c); fs::create_dir_all(&c).unwrap(); Self(c) } }
    impl Drop for Temporal { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn guarda_entero_y_avisa_si_algo_esta_dañado() {
        let t = Temporal::nueva("disco");
        let d = Disco { carpeta: t.0.clone() };
        assert_eq!(d.leer("a.json").unwrap(), None);
        d.guardar("a.json", &serde_json::json!([1.0, "ñ"])).unwrap();
        assert_eq!(fs::read_to_string(t.0.join("a.json")).unwrap(), "[\n 1,\n \"ñ\"\n]");
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 1, "no quedan temporales");
        fs::write(t.0.join("b.json"), "{").unwrap();
        assert!(d.leer("b.json").unwrap_err().contains("dañado"));
    }
}

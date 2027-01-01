//! The app's JSON files. Each one is written aside and then swapped in: it is never left half-written.
use super::value;
use serde_json::Value;
use std::{fs, io::ErrorKind, path::{Path, PathBuf}, sync::atomic::{AtomicUsize, Ordering}};

pub struct Disk { pub folder: PathBuf }
impl Disk {
    pub fn read(&self, n: &str) -> Result<Option<Value>, String> { read(&self.folder.join(n)) }
    pub fn read_or(&self, n: &str, missing: Value) -> Result<Value, String> { Ok(self.read(n)?.unwrap_or(missing)) }
    pub fn save(&self, n: &str, v: &Value) -> Result<(), String> { write(&self.folder.join(n), &value::indented(v)) }
}
pub fn read(f: &Path) -> Result<Option<Value>, String> {
    match fs::read(f) {
        Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|_| format!("{} está dañado", name(f))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(problem(f, &e)),
    }
}
pub fn text(f: &Path) -> Result<String, String> { fs::read_to_string(f).map_err(|e| problem(f, &e)) }
pub fn write(f: &Path, b: &[u8]) -> Result<(), String> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    if let Some(c) = f.parent() { fs::create_dir_all(c).map_err(|e| problem(c, &e))?; }
    let t = f.with_extension(format!("{}-{}.tmp", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    fs::write(&t, b).and_then(|()| fs::rename(&t, f)).map_err(|e| { let _ = fs::remove_file(&t); problem(f, &e) })
}
fn name(f: &Path) -> String { f.file_name().unwrap_or_default().to_string_lossy().into() }
pub fn problem(f: &Path, e: &std::io::Error) -> String {
    format!("{} {}", match e.kind() { ErrorKind::NotFound => "no encontré", ErrorKind::PermissionDenied => "macOS no me deja abrir", _ => "no pude abrir" }, name(f))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A fresh folder for each test; deleted at the end.
    pub struct TempDir(pub PathBuf);
    impl TempDir { pub fn new(n: &str) -> Self { let c = std::env::temp_dir().join(format!("niwa-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&c); fs::create_dir_all(&c).unwrap(); Self(c) } }
    impl Drop for TempDir { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn writes_atomically_and_reports_damage() {
        let t = TempDir::new("disk");
        let d = Disk { folder: t.0.clone() };
        assert_eq!(d.read("a.json").unwrap(), None);
        d.save("a.json", &serde_json::json!([1.0, "ñ"])).unwrap();
        assert_eq!(fs::read_to_string(t.0.join("a.json")).unwrap(), "[\n 1,\n \"ñ\"\n]");
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 1, "no temporary files left");
        fs::write(t.0.join("b.json"), "{").unwrap();
        assert!(d.read("b.json").unwrap_err().contains("dañado"));
    }
}

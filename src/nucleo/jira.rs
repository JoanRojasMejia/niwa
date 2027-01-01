//! Jira: las historias que siguen abiertas y las últimas que se terminaron. Solo lectura.
use super::{hora, red::{self, Llave}, valor::*};
use serde_json::{Value, json};

/// `EJECUCIÓN (migrated)` queda como `Ejecución`.
fn estado(s: &str) -> String {
    let s = s.to_lowercase().find("(migrated)").map_or(s, |i| s.get(..i).unwrap_or(s)).trim_end();
    if s.chars().count() >= 5 && s.chars().all(char::is_uppercase) { let mut c = s.chars(); c.next().into_iter().chain(c.flat_map(char::to_lowercase)).collect() } else { s.into() }
}
fn de_jira(i: &Value) -> Value {
    let f = &i["fields"];
    let mut o = json!({ "clave": i["key"], "titulo": f["summary"], "estado": estado(de(&f["status"], "name")), "proyecto": de(&f["project"], "name"), "mov": fecha(de(f, "updated")) });
    if let Some(v) = f["duedate"].as_str() { o["vence"] = v.into(); }
    o
}
/// Jira escribe la zona sin dos puntos: `-0500`.
fn fecha(s: &str) -> String {
    let n = s.len();
    let s = if n > 5 && s.as_bytes()[n - 5].is_ascii_punctuation() && s.is_char_boundary(n - 2) { format!("{}:{}", &s[..n - 2], &s[n - 2..]) } else { s.into() };
    hora::leer(&s).map_or(String::new(), hora::dia)
}
pub fn leer(sitio: &str, k: &Llave) -> Result<Value, String> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let quien = format!("Basic {}", BASE64_STANDARD.encode(format!("{}:{}", k.cuenta, k.clave)));
    let buscar = |jql: &str, n: &str| -> Result<Vec<Value>, String> {
        let u = format!("{sitio}/rest/api/3/search/jql?{}", red::consulta(&[("jql", jql), ("maxResults", n), ("fields", "summary,status,project,updated,duedate")]));
        let r = red::pedir(&u, &[("Accept", "application/json"), ("Authorization", &quien)], 9)?;
        // con una llave mala, Jira a veces contesta 200 y una lista vacía
        if matches!(r.estado, 401 | 403) || r.sospecha { return Err("la llave no sirve o venció".into()); }
        if !r.bien() { return Err(format!("respondió {}", r.estado)); }
        Ok(r.json()?["issues"].as_array().ok_or("llegó algo que no se entiende")?.iter().map(de_jira).collect())
    };
    let (a, h) = std::thread::scope(|s| {
        let a = s.spawn(|| buscar("assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC", "50"));
        let h = buscar("assignee = currentUser() AND statusCategory = Done ORDER BY updated DESC", "15");
        (a.join().unwrap_or(Err("falló la lectura".into())), h)
    });
    let hechas: Vec<Value> = h?.into_iter().filter(|h| { let e = de(h, "estado").to_lowercase(); !["desechad", "cancelad", "descartad"].iter().any(|x| e.contains(x)) }).take(8).collect();
    Ok(json!({ "sitio": sitio, "abiertas": a?, "hechas": hechas }))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn limpia_lo_que_manda_jira() {
        let i = json!({"key": "AB-1", "fields": {"summary": "Algo", "status": {"name": "EJECUCIÓN (migrated)"}, "project": {"name": "P"}, "updated": "2027-02-03T12:00:00.000-0500", "duedate": null}});
        assert_eq!(de_jira(&i), json!({"clave": "AB-1", "titulo": "Algo", "estado": "Ejecución", "proyecto": "P", "mov": "2027-02-03"}));
        assert_eq!([estado("QA"), estado("En curso"), estado("TO DO")], ["QA", "En curso", "TO DO"]);
    }
}

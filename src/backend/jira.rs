//! Jira: the issues still open and the last ones finished. Read-only.
use super::{clock, net::{self, Secret}, value::*};
use serde_json::{Value, json};

/// `EJECUCIÓN (migrated)` becomes `Ejecución`.
fn status(s: &str) -> String {
    let s = s.to_lowercase().find("(migrated)").map_or(s, |i| s.get(..i).unwrap_or(s)).trim_end();
    if s.chars().count() >= 5 && s.chars().all(char::is_uppercase) { let mut c = s.chars(); c.next().into_iter().chain(c.flat_map(char::to_lowercase)).collect() } else { s.into() }
}
fn from_jira(i: &Value) -> Value {
    let f = &i["fields"];
    let mut o = json!({ "clave": i["key"], "titulo": f["summary"], "estado": status(field(&f["status"], "name")), "proyecto": field(&f["project"], "name"), "mov": date(field(f, "updated")) });
    if let Some(v) = f["duedate"].as_str() { o["vence"] = v.into(); }
    o
}
/// Jira writes the zone without a colon: `-0500`.
fn date(s: &str) -> String {
    let n = s.len();
    let s = if n > 5 && s.as_bytes()[n - 5].is_ascii_punctuation() && s.is_char_boundary(n - 2) { format!("{}:{}", &s[..n - 2], &s[n - 2..]) } else { s.into() };
    clock::parse(&s).map_or(String::new(), clock::day)
}
pub fn read(site: &str, k: &Secret) -> Result<Value, String> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let who = format!("Basic {}", BASE64_STANDARD.encode(format!("{}:{}", k.account, k.key)));
    let search = |jql: &str, n: &str| -> Result<Vec<Value>, String> {
        let u = format!("{site}/rest/api/3/search/jql?{}", net::query(&[("jql", jql), ("maxResults", n), ("fields", "summary,status,project,updated,duedate")]));
        let r = net::request(&u, &[("Accept", "application/json"), ("Authorization", &who)], 9)?;
        // with a bad token, Jira sometimes answers 200 and an empty list
        if matches!(r.status, 401 | 403) || r.suspicious { return Err("la llave no sirve o venció".into()); }
        if !r.is_ok() { return Err(format!("respondió {}", r.status)); }
        Ok(r.json()?["issues"].as_array().ok_or("llegó algo que no se entiende")?.iter().map(from_jira).collect())
    };
    let (a, h) = std::thread::scope(|s| {
        let a = s.spawn(|| search("assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC", "50"));
        let h = search("assignee = currentUser() AND statusCategory = Done ORDER BY updated DESC", "15");
        (a.join().unwrap_or(Err("falló la lectura".into())), h)
    });
    let done: Vec<Value> = h?.into_iter().filter(|h| { let e = field(h, "estado").to_lowercase(); !["desechad", "cancelad", "descartad"].iter().any(|x| e.contains(x)) }).take(8).collect();
    Ok(json!({ "sitio": site, "abiertas": a?, "hechas": done }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleans_up_what_jira_sends() {
        let i = json!({"key": "AB-1", "fields": {"summary": "Algo", "status": {"name": "EJECUCIÓN (migrated)"}, "project": {"name": "P"}, "updated": "2027-02-03T12:00:00.000-0500", "duedate": null}});
        assert_eq!(from_jira(&i), json!({"clave": "AB-1", "titulo": "Algo", "estado": "Ejecución", "proyecto": "P", "mov": "2027-02-03"}));
        assert_eq!([status("QA"), status("En curso"), status("TO DO")], ["QA", "En curso", "TO DO"]);
    }
}

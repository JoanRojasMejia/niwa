//! Workouts from Hevy. The first time it downloads everything; after that, only the changes. Read-only.
use super::{clock, net::{self, Secret}, value::*};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const SITE: &str = "https://api.hevyapp.com";
const TIME: f64 = 3_600_000.;

fn from_hevy(w: &Value) -> Value {
    json!({ "id": w["id"], "titulo": Some(field(w, "title")).filter(|t| !t.is_empty()).unwrap_or("Entrenamiento"), "ini": w["start_time"], "fin": w["end_time"],
        "ejercicios": list(&w["exercises"]).iter().map(|e| json!({ "nombre": e["title"], "tpl": e["exercise_template_id"],
            "series": list(&e["sets"]).iter().map(|s| json!({ "tipo": s["type"], "kg": s["weight_kg"], "reps": s["reps"], "m": s["distance_meters"], "seg": s["duration_seconds"] })).collect::<Vec<_>>() })).collect::<Vec<_>>() })
}
/// Every page of a list, five at a time.
fn all(request: &(dyn Fn(&str, &[(&str, &str)]) -> Result<Value, String> + Sync), path: &str, key: &str, size: &str, extra: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    let first_day = |p: u64| { let p = p.to_string(); request(path, &[&[("page", p.as_str()), ("pageSize", size)], extra].concat()) };
    let first = first_day(1)?;
    let (mut o, n) = (list(&first[key]).to_vec(), first["page_count"].as_u64().unwrap_or(1).min(300));
    for p in (2..=n).step_by(5) {
        let r = std::thread::scope(|s| (p..(p + 5).min(n + 1)).map(|p| s.spawn(move || first_day(p))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or(Err("falló la lectura".into()))).collect::<Result<Vec<_>, String>>())?;
        for x in r { o.extend_from_slice(list(&x[key])); }
    }
    Ok(o)
}
pub fn read(k: &Secret, before: Option<Value>) -> Result<Value, String> {
    if !(16..=200).contains(&k.key.len()) || !k.key.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)) { return Err("lo guardado no parece una llave de Hevy".into()); }
    merge_changes(before, clock::now() as f64, &|path, q| {
        let r = net::request(&format!("{SITE}{path}?{}", net::query(q)), &[("Accept", "application/json"), ("api-key", &k.key)], 15)?;
        match r.status {
            401 | 403 => Err("la llave no sirve o tu cuenta no tiene Hevy Pro".into()),
            429 => Err("Hevy pidió esperar unos minutos".into()),
            404 => Ok(json!({})), // empty page
            _ if r.is_ok() => r.json(),
            n => Err(format!("respondió {n}")),
        }
    })
}
fn merge_changes(before: Option<Value>, now_ms: f64, request: &(dyn Fn(&str, &[(&str, &str)]) -> Result<Value, String> + Sync)) -> Result<Value, String> {
    let before = before.unwrap_or_default();
    let mut by_id: Map<String, Value> = list(&before["entrenos"]).iter().map(|w| (field(w, "id").to_string(), w.clone())).collect();
    if let Some(since) = before["desde"].as_f64().filter(|d| *d > 0.) {
        let (mut seen, since) = (HashSet::new(), clock::utc(since as i64 - 600_000));
        // newest first: only the first entry for each workout counts
        for e in all(request, "/v1/workouts/events", "events", "10", &[("since", &since)])? {
            let removed = e["type"] == "deleted";
            let id = field(if removed { &e } else { &e["workout"] }, "id").to_string();
            if id.is_empty() || !seen.insert(id.clone()) { continue; }
            if removed { by_id.shift_remove(&id); } else { by_id.insert(id, from_hevy(&e["workout"])); }
        }
    } else { for w in all(request, "/v1/workouts", "workouts", "10", &[])? { by_id.insert(field(&w, "id").into(), from_hevy(&w)); } }
    let mut workouts: Vec<Value> = by_id.into_iter().map(|x| x.1).filter(|w| !field(w, "ini").is_empty()).collect();
    workouts.sort_by(|a, b| field(b, "ini").cmp(field(a, "ini")));
    let (mut muscles, mut weights, mut extras) = (before["musculos"].as_object().cloned().unwrap_or_default(), list(&before["medidas"]).to_vec(), before["extras"].as_f64().unwrap_or(0.));
    let missing = workouts.iter().flat_map(|w| list(&w["ejercicios"])).any(|e| e["tpl"].as_str().is_some_and(|t| !t.is_empty() && !muscles.contains_key(t)));
    // muscle groups and body weight rarely change: twice a day
    if now_ms - extras > 12. * TIME || (missing && now_ms - extras > TIME) {
        muscles = all(request, "/v1/exercise_templates", "exercise_templates", "100", &[])?.iter().map(|t| (field(t, "id").into(), t["primary_muscle_group"].clone())).collect();
        weights = all(request, "/v1/body_measurements", "body_measurements", "10", &[])?.iter().filter(|x| truthy(&x["weight_kg"])).map(|x| json!({ "fecha": field(x, "date").get(..10), "kg": x["weight_kg"] })).collect();
        extras = now_ms;
    }
    Ok(json!({ "desde": num(now_ms), "extras": num(extras), "musculos": muscles, "medidas": weights, "entrenos": workouts }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(id: &str, f: &str) -> Value { json!({"id": id, "title": "", "start_time": f, "end_time": f, "exercises": [{"title": "Sentadilla", "exercise_template_id": "S", "sets": [{"type": "normal", "weight_kg": 50, "reps": 8}]}]}) }
    #[test]
    fn downloads_everything_then_only_changes() {
        let server = |path: &str, q: &[(&str, &str)]| Ok(match path {
            "/v1/workouts" => { let p: usize = q[0].1.parse().unwrap(); json!({"page_count": 7, "workouts": [w(&format!("w{p}"), &format!("2027-01-0{p}T10:00:00Z"))]}) }
            "/v1/exercise_templates" => json!({"exercise_templates": [{"id": "S", "primary_muscle_group": "quadriceps"}]}),
            _ => json!({"body_measurements": [{"date": "2027-01-01T00:00:00Z", "weight_kg": 70.5}, {"date": "2027-01-02", "weight_kg": null}]}),
        });
        let a = merge_changes(None, 1e12, &server).unwrap();
        assert_eq!(list(&a["entrenos"]).iter().map(|w| field(w, "id")).collect::<Vec<_>>(), ["w7", "w6", "w5", "w4", "w3", "w2", "w1"]);
        assert_eq!((&a["medidas"], &a["musculos"]["S"], &a["entrenos"][0]["titulo"]), (&json!([{"fecha": "2027-01-01", "kg": 70.5}]), &json!("quadriceps"), &json!("Entrenamiento")));
        let changes = |path: &str, _: &[(&str, &str)]| { assert_eq!(path, "/v1/workouts/events"); Ok(json!({"events": [{"type": "updated", "workout": w("w8", "2027-01-08T10:00:00Z")}, {"type": "deleted", "id": "w7"}, {"type": "updated", "workout": w("w7", "2027-01-07T10:00:00Z")}]})) };
        let b = merge_changes(Some(a), 1e12 + 1e6, &changes).unwrap();
        assert_eq!(list(&b["entrenos"]).iter().map(|w| field(w, "id")).collect::<Vec<_>>(), ["w8", "w6", "w5", "w4", "w3", "w2", "w1"]);
    }
}

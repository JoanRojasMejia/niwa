//! Entrenamientos de Hevy. La primera vez baja todo; después, solo los cambios. Solo lectura.
use super::{hora, red::{self, Llave}, valor::*};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const SITIO: &str = "https://api.hevyapp.com";
const HORA: f64 = 3_600_000.;

fn de_hevy(w: &Value) -> Value {
    json!({ "id": w["id"], "titulo": Some(de(w, "title")).filter(|t| !t.is_empty()).unwrap_or("Entrenamiento"), "ini": w["start_time"], "fin": w["end_time"],
        "ejercicios": lista(&w["exercises"]).iter().map(|e| json!({ "nombre": e["title"], "tpl": e["exercise_template_id"],
            "series": lista(&e["sets"]).iter().map(|s| json!({ "tipo": s["type"], "kg": s["weight_kg"], "reps": s["reps"], "m": s["distance_meters"], "seg": s["duration_seconds"] })).collect::<Vec<_>>() })).collect::<Vec<_>>() })
}
/// Todas las páginas de una lista, de a cinco a la vez.
fn todas(pedir: &(dyn Fn(&str, &[(&str, &str)]) -> Result<Value, String> + Sync), ruta: &str, campo: &str, tam: &str, extra: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    let una = |p: u64| { let p = p.to_string(); pedir(ruta, &[&[("page", p.as_str()), ("pageSize", tam)], extra].concat()) };
    let primera = una(1)?;
    let (mut o, n) = (lista(&primera[campo]).to_vec(), primera["page_count"].as_u64().unwrap_or(1).min(300));
    for p in (2..=n).step_by(5) {
        let r = std::thread::scope(|s| (p..(p + 5).min(n + 1)).map(|p| s.spawn(move || una(p))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or(Err("falló la lectura".into()))).collect::<Result<Vec<_>, String>>())?;
        for x in r { o.extend_from_slice(lista(&x[campo])); }
    }
    Ok(o)
}
pub fn leer(k: &Llave, antes: Option<Value>) -> Result<Value, String> {
    if !(16..=200).contains(&k.clave.len()) || !k.clave.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)) { return Err("lo guardado no parece una llave de Hevy".into()); }
    juntar(antes, hora::ahora() as f64, &|ruta, q| {
        let r = red::pedir(&format!("{SITIO}{ruta}?{}", red::consulta(q)), &[("Accept", "application/json"), ("api-key", &k.clave)], 15)?;
        match r.estado {
            401 | 403 => Err("la llave no sirve o tu cuenta no tiene Hevy Pro".into()),
            429 => Err("Hevy pidió esperar unos minutos".into()),
            404 => Ok(json!({})), // página vacía
            _ if r.bien() => r.json(),
            n => Err(format!("respondió {n}")),
        }
    })
}
fn juntar(antes: Option<Value>, inicio: f64, pedir: &(dyn Fn(&str, &[(&str, &str)]) -> Result<Value, String> + Sync)) -> Result<Value, String> {
    let antes = antes.unwrap_or_default();
    let mut por: Map<String, Value> = lista(&antes["entrenos"]).iter().map(|w| (de(w, "id").to_string(), w.clone())).collect();
    if let Some(desde) = antes["desde"].as_f64().filter(|d| *d > 0.) {
        let (mut vistos, desde) = (HashSet::new(), hora::utc(desde as i64 - 600_000));
        // vienen del más nuevo al más viejo: de cada entrenamiento solo cuenta el primero
        for e in todas(pedir, "/v1/workouts/events", "events", "10", &[("since", &desde)])? {
            let quitado = e["type"] == "deleted";
            let id = de(if quitado { &e } else { &e["workout"] }, "id").to_string();
            if id.is_empty() || !vistos.insert(id.clone()) { continue; }
            if quitado { por.shift_remove(&id); } else { por.insert(id, de_hevy(&e["workout"])); }
        }
    } else { for w in todas(pedir, "/v1/workouts", "workouts", "10", &[])? { por.insert(de(&w, "id").into(), de_hevy(&w)); } }
    let mut entrenos: Vec<Value> = por.into_iter().map(|x| x.1).filter(|w| !de(w, "ini").is_empty()).collect();
    entrenos.sort_by(|a, b| de(b, "ini").cmp(de(a, "ini")));
    let (mut musculos, mut medidas, mut extras) = (antes["musculos"].as_object().cloned().unwrap_or_default(), lista(&antes["medidas"]).to_vec(), antes["extras"].as_f64().unwrap_or(0.));
    let falta = entrenos.iter().flat_map(|w| lista(&w["ejercicios"])).any(|e| e["tpl"].as_str().is_some_and(|t| !t.is_empty() && !musculos.contains_key(t)));
    // los grupos musculares y el peso cambian poco: dos veces al día
    if inicio - extras > 12. * HORA || (falta && inicio - extras > HORA) {
        musculos = todas(pedir, "/v1/exercise_templates", "exercise_templates", "100", &[])?.iter().map(|t| (de(t, "id").into(), t["primary_muscle_group"].clone())).collect();
        medidas = todas(pedir, "/v1/body_measurements", "body_measurements", "10", &[])?.iter().filter(|x| verdad(&x["weight_kg"])).map(|x| json!({ "fecha": de(x, "date").get(..10), "kg": x["weight_kg"] })).collect();
        extras = inicio;
    }
    Ok(json!({ "desde": num(inicio), "extras": num(extras), "musculos": musculos, "medidas": medidas, "entrenos": entrenos }))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn w(id: &str, f: &str) -> Value { json!({"id": id, "title": "", "start_time": f, "end_time": f, "exercises": [{"title": "Sentadilla", "exercise_template_id": "S", "sets": [{"type": "normal", "weight_kg": 50, "reps": 8}]}]}) }
    #[test]
    fn baja_todo_y_luego_solo_los_cambios() {
        let todo = |ruta: &str, q: &[(&str, &str)]| Ok(match ruta {
            "/v1/workouts" => { let p: usize = q[0].1.parse().unwrap(); json!({"page_count": 7, "workouts": [w(&format!("w{p}"), &format!("2027-01-0{p}T10:00:00Z"))]}) }
            "/v1/exercise_templates" => json!({"exercise_templates": [{"id": "S", "primary_muscle_group": "quadriceps"}]}),
            _ => json!({"body_measurements": [{"date": "2027-01-01T00:00:00Z", "weight_kg": 70.5}, {"date": "2027-01-02", "weight_kg": null}]}),
        });
        let a = juntar(None, 1e12, &todo).unwrap();
        assert_eq!(lista(&a["entrenos"]).iter().map(|w| de(w, "id")).collect::<Vec<_>>(), ["w7", "w6", "w5", "w4", "w3", "w2", "w1"]);
        assert_eq!((&a["medidas"], &a["musculos"]["S"], &a["entrenos"][0]["titulo"]), (&json!([{"fecha": "2027-01-01", "kg": 70.5}]), &json!("quadriceps"), &json!("Entrenamiento")));
        let cambios = |ruta: &str, _: &[(&str, &str)]| { assert_eq!(ruta, "/v1/workouts/events"); Ok(json!({"events": [{"type": "updated", "workout": w("w8", "2027-01-08T10:00:00Z")}, {"type": "deleted", "id": "w7"}, {"type": "updated", "workout": w("w7", "2027-01-07T10:00:00Z")}]})) };
        let b = juntar(Some(a), 1e12 + 1e6, &cambios).unwrap();
        assert_eq!(lista(&b["entrenos"]).iter().map(|w| de(w, "id")).collect::<Vec<_>>(), ["w8", "w6", "w5", "w4", "w3", "w2", "w1"]);
    }
}

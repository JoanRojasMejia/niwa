//! Apple Watch y Salud, desde los archivos que deja la app Health Auto Export. Se leen del disco, sin internet.
use super::{disco, hora, valor::*};
use crate::fechas;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::LazyLock, time::UNIX_EPOCH};

const MAXIMO: u64 = 60_000_000;
/// Cómo se junta lo de un día: se suma, se promedia o vale lo último.
#[derive(Clone, Copy, PartialEq)]
enum Junta { Suma, Promedio, Ultimo }
fn kcal(u: &str) -> f64 { if u.to_lowercase().contains("kj") { 1. / 4.184 } else { 1. } }
fn km(u: &str) -> f64 { let u = u.to_lowercase(); if u.contains("mi") { 1.609344 } else if u == "m" { 0.001 } else { 1. } }
fn metrica(n: &str, u: &str) -> Option<(&'static str, Junta, f64)> {
    Some(match n {
        "step_count" => ("pasos", Junta::Suma, 1.), "active_energy" => ("kcal", Junta::Suma, kcal(u)), "apple_exercise_time" => ("ejercicio", Junta::Suma, 1.), "walking_running_distance" => ("km", Junta::Suma, km(u)),
        "resting_heart_rate" => ("reposo", Junta::Promedio, 1.), "heart_rate_variability" => ("vfc", Junta::Promedio, 1.), "vo2_max" | "vo2max" => ("vo2", Junta::Ultimo, 1.),
        "weight_body_mass" | "body_mass" => ("peso", Junta::Ultimo, if u.to_lowercase().contains("lb") { 0.45359237 } else { 1. }),
        _ => return None,
    })
}
fn numero(x: &Value) -> Option<f64> {
    match x { Value::Object(o) => numero(o.get("qty").filter(|q| !q.is_null()).or(o.get("avg"))?), Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().parse().ok().filter(|n: &f64| n.is_finite()), _ => None }
}
/// El día como lo escribió el iPhone y el momento exacto.
fn fecha(v: &Value) -> Option<(String, i64)> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d:\d\d)(?:\.\d+)?\s*(Z|[+-]\d\d:?\d\d)?").unwrap());
    let m = R.captures(v.as_str()?)?;
    let z = match m.get(3).map(|z| z.as_str()) { None => String::new(), Some("Z") => "Z".into(), Some(z) => format!("{}:{}", &z[..3], &z[z.len() - 2..]) };
    Some((m[1].into(), hora::leer(&format!("{}T{}{z}", &m[1], &m[2]))?))
}
type Dias = Map<String, Value>;
fn del_dia<'a>(d: &'a mut Dias, k: &str) -> &'a mut Map<String, Value> { d.entry(k).or_insert_with(|| json!({})).as_object_mut().expect("los días son objetos") }

fn leer_export(j: &Value) -> Option<(Dias, Vec<Value>)> {
    let r = if j["data"].is_object() { &j["data"] } else { j };
    if !r["metrics"].is_array() && !r["workouts"].is_array() { return None; }
    let (mut dias, mut entrenos) = (Dias::new(), vec![]);
    for m in lista(&r["metrics"]) {
        let (u, pts) = (de(m, "units"), lista(&m["data"]));
        if m["name"] == "sleep_analysis" {
            let mut tramos: HashMap<String, f64> = HashMap::new();
            for p in pts {
                let Some((k, _)) = ["sleepEnd", "endDate", "end", "date"].iter().map(|c| &p[*c]).find(|v| verdad(v)).and_then(fecha) else { continue };
                let n = |c: &str| numero(&p[c]).unwrap_or(0.);
                if let Some(v) = p.get("value").filter(|_| p.get("totalSleep").is_none()) {
                    let v = v.as_str().unwrap_or("").to_lowercase();
                    if ["core", "deep", "rem", "asleep", "unspecified"].iter().any(|x| v.contains(x)) { *tramos.entry(k).or_default() += n("qty"); }
                    continue;
                }
                let h = Some(n("totalSleep")).filter(|h| *h != 0.).unwrap_or_else(|| n("core") + n("deep") + n("rem") + n("asleep"));
                if h > 0. {
                    let d = del_dia(&mut dias, &k);
                    d.insert("sueno".into(), num(d.get("sueno").and_then(Value::as_f64).unwrap_or(0.).max(h)));
                    for (c, a) in [("deep", "profundo"), ("rem", "rem")] { if n(c) != 0. { d.insert(a.into(), num(n(c))); } }
                }
            }
            for (k, h) in tramos { let d = del_dia(&mut dias, &k); d.insert("sueno".into(), num(d.get("sueno").and_then(Value::as_f64).unwrap_or(0.).max(h))); }
            continue;
        }
        let Some((campo, junta, por)) = metrica(de(m, "name"), u) else { continue };
        let mut g: Vec<(String, Vec<(i64, f64)>)> = vec![];
        for p in pts {
            let (Some((k, t)), Some(v)) = (fecha(&p["date"]), numero(if p["qty"].is_null() { &p["Avg"] } else { &p["qty"] })) else { continue };
            let i = g.iter().position(|x| x.0 == k).unwrap_or_else(|| { g.push((k, vec![])); g.len() - 1 });
            g[i].1.push((t, v * por));
        }
        for (k, mut a) in g {
            a.sort_by_key(|x| x.0);
            let s: f64 = a.iter().map(|x| x.1).sum();
            del_dia(&mut dias, &k).insert(campo.into(), num(match junta { Junta::Suma => s, Junta::Promedio => s / a.len() as f64, Junta::Ultimo => a[a.len() - 1].1 }));
        }
    }
    for w in lista(&r["workouts"]) {
        let (Some((_, a)), Some((_, b))) = (fecha(&w["start"]), fecha(&w["end"])) else { continue };
        let uno = |v: &Value, por: fn(&str) -> f64| opcion(numero(v).map(|n| n * por(de(v, "units"))));
        let corto = |v: &Value, falta: &str| { let t = texto(v, 60); if t.is_empty() { falta.to_string() } else { t } };
        entrenos.push(json!({ "nombre": corto(&w["name"], "Ejercicio"), "ini": hora::utc(a), "fin": hora::utc(b), "kcal": uno(if w["activeEnergyBurned"].is_null() { &w["activeEnergy"] } else { &w["activeEnergyBurned"] }, kcal), "km": uno(&w["distance"], km),
            "fc": opcion(numero(&w["avgHeartRate"]).or_else(|| numero(&w["heartRate"]["avg"]))), "fuente": corto(&w["source"]["name"], "") }));
    }
    Some((dias, entrenos))
}

fn buscar(c: &Path, hondo: usize, o: &mut Vec<(PathBuf, i64)>) {
    for e in fs::read_dir(c).into_iter().flatten().flatten() {
        let (f, Ok(t)) = (e.path(), e.file_type()) else { continue };
        if t.is_dir() { if hondo < 4 && e.file_name() != "Automations" { buscar(&f, hondo + 1, o); } }
        else if t.is_file() && f.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) {
            if let Some((_, m)) = e.metadata().ok().filter(|m| m.len() < MAXIMO).and_then(|m| Some((m.len(), m.modified().ok()?))) { o.push((f, m.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))); }
        }
    }
}
/// `vistos` recuerda los archivos ya leídos y cuándo cambiaron, para no abrirlos otra vez.
pub fn leer(carpetas: &[PathBuf], antes: Option<Value>, vistos: &mut HashMap<PathBuf, i64>) -> Result<Option<Value>, String> {
    let mut archivos = vec![];
    for c in carpetas { buscar(c, 0, &mut archivos); }
    if archivos.is_empty() { return Ok(None); }
    archivos.sort_by_key(|a| a.1);
    let antes = antes.unwrap_or_default();
    let mut dias = antes["dias"].as_object().cloned().unwrap_or_default();
    let mut por: Map<String, Value> = lista(&antes["entrenos"]).iter().map(|w| (de(w, "ini").into(), w.clone())).collect();
    let (mut hubo, mut mal, mut ult) = (false, false, antes["leido"].as_f64().unwrap_or(0.) as i64);
    for (f, t) in archivos {
        if vistos.get(&f) == Some(&t) { hubo = true; continue; }
        let Ok(Some(j)) = disco::leer(&f) else { mal = true; continue }; // a medio bajar: se intenta en la próxima
        vistos.insert(f, t);
        let Some((d, e)) = leer_export(&j) else { continue };
        hubo = true; ult = ult.max(t);
        // dos archivos pueden traer el mismo día: en lo que se acumula vale el más completo, en lo demás el más nuevo
        for (k, x) in d {
            let y = del_dia(&mut dias, &k);
            for (c, v) in x.as_object().into_iter().flatten() {
                let (v, a) = (v.as_f64().unwrap_or(0.), y.get(c).and_then(Value::as_f64).unwrap_or(0.));
                y.insert(c.clone(), num(redondo(if ["pasos", "kcal", "ejercicio", "km", "sueno"].contains(&c.as_str()) { a.max(v) } else { v }, 2)));
            }
        }
        // el archivo trae el mes completo: lo que se haya borrado en el iPhone también se quita aquí
        if let Some(a) = e.iter().map(|w| de(w, "ini")).min() { let b = hora::utc(t); por.retain(|k, _| k.as_str() < a || *k > b); }
        for w in e { por.insert(de(&w, "ini").into(), w); }
    }
    if !hubo { return if mal { Err("los archivos de iCloud todavía se están bajando".into()) } else { Ok(None) }; }
    let mut entrenos: Vec<Value> = por.into_iter().map(|x| x.1).collect();
    entrenos.sort_by(|a, b| de(b, "ini").cmp(de(a, "ini")));
    Ok(Some(json!({ "leido": ult, "dias": dias.into_iter().filter(|(k, _)| fechas::leer(k).is_some()).collect::<Map<_, _>>(), "entrenos": entrenos })))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::nucleo::disco::pruebas::Temporal;
    #[test]
    fn junta_el_dia_y_no_relee_lo_que_no_cambio() {
        let t = Temporal::nueva("reloj");
        let j = json!({"data": {"metrics": [
            {"name": "step_count", "units": "count", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 1000}, {"date": "2027-01-05 09:00:00 -0500", "qty": 500.5}]},
            {"name": "active_energy", "units": "kJ", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 418.4}]},
            {"name": "resting_heart_rate", "units": "bpm", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 50}, {"date": "2027-01-05 10:00:00 -0500", "qty": 60}]},
            {"name": "sleep_analysis", "data": [{"date": "2027-01-05 00:00:00 -0500", "sleepEnd": "2027-01-05 06:00:00 -0500", "core": 4, "deep": 1, "rem": 1.5}]},
            {"name": "blood_glucose", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 90}]}],
            "workouts": [{"name": "Outdoor Run", "start": "2027-01-05 06:00:00 -0500", "end": "2027-01-05 06:40:00 -0500", "activeEnergyBurned": {"qty": 300, "units": "kcal"}, "distance": {"qty": 3, "units": "mi"}, "source": {"name": "Watch de Alex"}}]}});
        fs::create_dir(t.0.join("dentro")).unwrap();
        fs::write(t.0.join("dentro/a.json"), j.to_string()).unwrap();
        let mut v = HashMap::new();
        let a = leer(std::slice::from_ref(&t.0), None, &mut v).unwrap().unwrap();
        assert_eq!(a["dias"], json!({"2027-01-05": {"pasos": 1500.5, "kcal": 100, "reposo": 55, "sueno": 6.5, "profundo": 1, "rem": 1.5}}));
        assert_eq!((&a["entrenos"][0]["ini"], a["entrenos"][0]["km"].as_f64().map(|k| redondo(k, 2))), (&json!("2027-01-05T11:00:00.000Z"), Some(4.83)));
        assert!(igual(&leer(std::slice::from_ref(&t.0), Some(a.clone()), &mut v).unwrap().unwrap(), &a));
        fs::write(t.0.join("dentro/a.json"), "{\"data\"").unwrap();
        assert!(leer(std::slice::from_ref(&t.0), None, &mut HashMap::new()).is_err() && leer(&[t.0.join("no")], None, &mut v).unwrap().is_none());
    }
}

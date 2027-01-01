//! Apple Watch and Health, from the files the Health Auto Export app leaves. Read from disk, without the internet.
use super::{disk, clock, value::*};
use crate::dates;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::LazyLock, time::UNIX_EPOCH};

const MAX_BYTES: u64 = 60_000_000;
/// How a day's entries are merged: summed, averaged or the last one wins.
#[derive(Clone, Copy, PartialEq)]
enum Merge { Sum, Average, Last }
fn kcal(u: &str) -> f64 { if u.to_lowercase().contains("kj") { 1. / 4.184 } else { 1. } }
fn km(u: &str) -> f64 { let u = u.to_lowercase(); if u.contains("mi") { 1.609344 } else if u == "m" { 0.001 } else { 1. } }
fn metric(n: &str, u: &str) -> Option<(&'static str, Merge, f64)> {
    Some(match n {
        "step_count" => ("pasos", Merge::Sum, 1.), "active_energy" => ("kcal", Merge::Sum, kcal(u)), "apple_exercise_time" => ("ejercicio", Merge::Sum, 1.), "walking_running_distance" => ("km", Merge::Sum, km(u)),
        "resting_heart_rate" => ("reposo", Merge::Average, 1.), "heart_rate_variability" => ("vfc", Merge::Average, 1.), "vo2_max" | "vo2max" => ("vo2", Merge::Last, 1.),
        "weight_body_mass" | "body_mass" => ("peso", Merge::Last, if u.to_lowercase().contains("lb") { 0.45359237 } else { 1. }),
        _ => return None,
    })
}
fn number(x: &Value) -> Option<f64> {
    match x { Value::Object(o) => number(o.get("qty").filter(|q| !q.is_null()).or(o.get("avg"))?), Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().parse().ok().filter(|n: &f64| n.is_finite()), _ => None }
}
/// The day as the iPhone wrote it, and the exact moment.
fn date(v: &Value) -> Option<(String, i64)> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d:\d\d)(?:\.\d+)?\s*(Z|[+-]\d\d:?\d\d)?").unwrap());
    let m = R.captures(v.as_str()?)?;
    let z = match m.get(3).map(|z| z.as_str()) { None => String::new(), Some("Z") => "Z".into(), Some(z) => format!("{}:{}", &z[..3], &z[z.len() - 2..]) };
    Some((m[1].into(), clock::parse(&format!("{}T{}{z}", &m[1], &m[2]))?))
}
type Days = Map<String, Value>;
fn events_on<'a>(d: &'a mut Days, k: &str) -> &'a mut Map<String, Value> { d.entry(k).or_insert_with(|| json!({})).as_object_mut().expect("days are objects") }

fn read_export(j: &Value) -> Option<(Days, Vec<Value>)> {
    let r = if j["data"].is_object() { &j["data"] } else { j };
    if !r["metrics"].is_array() && !r["workouts"].is_array() { return None; }
    let (mut days, mut workouts) = (Days::new(), vec![]);
    for m in list(&r["metrics"]) {
        let (u, pts) = (field(m, "units"), list(&m["data"]));
        if m["name"] == "sleep_analysis" {
            let mut spans: HashMap<String, f64> = HashMap::new();
            for p in pts {
                let Some((k, _)) = ["sleepEnd", "endDate", "end", "date"].iter().map(|c| &p[*c]).find(|v| truthy(v)).and_then(date) else { continue };
                let n = |c: &str| number(&p[c]).unwrap_or(0.);
                if let Some(v) = p.get("value").filter(|_| p.get("totalSleep").is_none()) {
                    let v = v.as_str().unwrap_or("").to_lowercase();
                    if ["core", "deep", "rem", "asleep", "unspecified"].iter().any(|x| v.contains(x)) { *spans.entry(k).or_default() += n("qty"); }
                    continue;
                }
                let h = Some(n("totalSleep")).filter(|h| *h != 0.).unwrap_or_else(|| n("core") + n("deep") + n("rem") + n("asleep"));
                if h > 0. {
                    let d = events_on(&mut days, &k);
                    d.insert("sueno".into(), num(d.get("sueno").and_then(Value::as_f64).unwrap_or(0.).max(h)));
                    for (c, a) in [("deep", "profundo"), ("rem", "rem")] { if n(c) != 0. { d.insert(a.into(), num(n(c))); } }
                }
            }
            for (k, h) in spans { let d = events_on(&mut days, &k); d.insert("sueno".into(), num(d.get("sueno").and_then(Value::as_f64).unwrap_or(0.).max(h))); }
            continue;
        }
        let Some((key, merge, scale)) = metric(field(m, "name"), u) else { continue };
        let mut g: Vec<(String, Vec<(i64, f64)>)> = vec![];
        for p in pts {
            let (Some((k, t)), Some(v)) = (date(&p["date"]), number(if p["qty"].is_null() { &p["Avg"] } else { &p["qty"] })) else { continue };
            let i = g.iter().position(|x| x.0 == k).unwrap_or_else(|| { g.push((k, vec![])); g.len() - 1 });
            g[i].1.push((t, v * scale));
        }
        for (k, mut a) in g {
            a.sort_by_key(|x| x.0);
            let s: f64 = a.iter().map(|x| x.1).sum();
            events_on(&mut days, &k).insert(key.into(), num(match merge { Merge::Sum => s, Merge::Average => s / a.len() as f64, Merge::Last => a[a.len() - 1].1 }));
        }
    }
    for w in list(&r["workouts"]) {
        let (Some((_, a)), Some((_, b))) = (date(&w["start"]), date(&w["end"])) else { continue };
        let one = |v: &Value, scale: fn(&str) -> f64| choice(number(v).map(|n| n * scale(field(v, "units"))));
        let short = |v: &Value, missing: &str| { let t = text(v, 60); if t.is_empty() { missing.to_string() } else { t } };
        workouts.push(json!({ "nombre": short(&w["name"], "Ejercicio"), "ini": clock::utc(a), "fin": clock::utc(b), "kcal": one(if w["activeEnergyBurned"].is_null() { &w["activeEnergy"] } else { &w["activeEnergyBurned"] }, kcal), "km": one(&w["distance"], km),
            "fc": choice(number(&w["avgHeartRate"]).or_else(|| number(&w["heartRate"]["avg"]))), "fuente": short(&w["source"]["name"], "") }));
    }
    Some((days, workouts))
}

fn search(c: &Path, depth: usize, o: &mut Vec<(PathBuf, i64)>) {
    for e in fs::read_dir(c).into_iter().flatten().flatten() {
        let (f, Ok(t)) = (e.path(), e.file_type()) else { continue };
        if t.is_dir() { if depth < 4 && e.file_name() != "Automations" { search(&f, depth + 1, o); } }
        else if t.is_file() && f.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) {
            if let Some((_, m)) = e.metadata().ok().filter(|m| m.len() < MAX_BYTES).and_then(|m| Some((m.len(), m.modified().ok()?))) { o.push((f, m.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))); }
        }
    }
}
/// `seen` remembers the files already read and when they changed, to avoid opening them again.
pub fn read(folders: &[PathBuf], before: Option<Value>, seen: &mut HashMap<PathBuf, i64>) -> Result<Option<Value>, String> {
    let mut files = vec![];
    for c in folders { search(c, 0, &mut files); }
    if files.is_empty() { return Ok(None); }
    files.sort_by_key(|a| a.1);
    let before = before.unwrap_or_default();
    let mut days = before["dias"].as_object().cloned().unwrap_or_default();
    let mut by_start: Map<String, Value> = list(&before["entrenos"]).iter().map(|w| (field(w, "ini").into(), w.clone())).collect();
    let (mut had, mut failed, mut last) = (false, false, before["leido"].as_f64().unwrap_or(0.) as i64);
    for (f, t) in files {
        if seen.get(&f) == Some(&t) { had = true; continue; }
        let Ok(Some(j)) = disk::read(&f) else { failed = true; continue }; // still downloading: try again next time
        seen.insert(f, t);
        let Some((d, e)) = read_export(&j) else { continue };
        had = true; last = last.max(t);
        // two files can have the same day: for totals the most complete wins, for the rest the newest
        for (k, x) in d {
            let y = events_on(&mut days, &k);
            for (c, v) in x.as_object().into_iter().flatten() {
                let (v, a) = (v.as_f64().unwrap_or(0.), y.get(c).and_then(Value::as_f64).unwrap_or(0.));
                y.insert(c.clone(), num(rounded(if ["pasos", "kcal", "ejercicio", "km", "sueno"].contains(&c.as_str()) { a.max(v) } else { v }, 2)));
            }
        }
        // the file has the whole month: whatever was deleted on the iPhone is also removed here
        if let Some(a) = e.iter().map(|w| field(w, "ini")).min() { let b = clock::utc(t); by_start.retain(|k, _| k.as_str() < a || *k > b); }
        for w in e { by_start.insert(field(&w, "ini").into(), w); }
    }
    if !had { return if failed { Err("los archivos de iCloud todavía se están bajando".into()) } else { Ok(None) }; }
    let mut workouts: Vec<Value> = by_start.into_iter().map(|x| x.1).collect();
    workouts.sort_by(|a, b| field(b, "ini").cmp(field(a, "ini")));
    Ok(Some(json!({ "leido": last, "dias": days.into_iter().filter(|(k, _)| dates::parse(k).is_some()).collect::<Map<_, _>>(), "entrenos": workouts })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::disk::tests::TempDir;
    #[test]
    fn merges_the_day_and_skips_unchanged_files() {
        let t = TempDir::new("watch");
        let j = json!({"data": {"metrics": [
            {"name": "step_count", "units": "count", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 1000}, {"date": "2027-01-05 09:00:00 -0500", "qty": 500.5}]},
            {"name": "active_energy", "units": "kJ", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 418.4}]},
            {"name": "resting_heart_rate", "units": "bpm", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 50}, {"date": "2027-01-05 10:00:00 -0500", "qty": 60}]},
            {"name": "sleep_analysis", "data": [{"date": "2027-01-05 00:00:00 -0500", "sleepEnd": "2027-01-05 06:00:00 -0500", "core": 4, "deep": 1, "rem": 1.5}]},
            {"name": "blood_glucose", "data": [{"date": "2027-01-05 08:00:00 -0500", "qty": 90}]}],
            "workouts": [{"name": "Outdoor Run", "start": "2027-01-05 06:00:00 -0500", "end": "2027-01-05 06:40:00 -0500", "activeEnergyBurned": {"qty": 300, "units": "kcal"}, "distance": {"qty": 3, "units": "mi"}, "source": {"name": "Watch de Alex"}}]}});
        fs::create_dir(t.0.join("inside")).unwrap();
        fs::write(t.0.join("inside/a.json"), j.to_string()).unwrap();
        let mut v = HashMap::new();
        let a = read(std::slice::from_ref(&t.0), None, &mut v).unwrap().unwrap();
        assert_eq!(a["dias"], json!({"2027-01-05": {"pasos": 1500.5, "kcal": 100, "reposo": 55, "sueno": 6.5, "profundo": 1, "rem": 1.5}}));
        assert_eq!((&a["entrenos"][0]["ini"], a["entrenos"][0]["km"].as_f64().map(|k| rounded(k, 2))), (&json!("2027-01-05T11:00:00.000Z"), Some(4.83)));
        assert!(equals(&read(std::slice::from_ref(&t.0), Some(a.clone()), &mut v).unwrap().unwrap(), &a));
        fs::write(t.0.join("inside/a.json"), "{\"data\"").unwrap();
        assert!(read(std::slice::from_ref(&t.0), None, &mut HashMap::new()).is_err() && read(&[t.0.join("no")], None, &mut v).unwrap().is_none());
    }
}

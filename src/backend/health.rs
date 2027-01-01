//! The health summary: joins Hevy and the watch without counting the same workout twice.
use super::{clock, value::*};
use crate::dates::{self, Day};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}};

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct LiftSet {
    #[serde(rename = "tipo")] kind: Option<String>,
    kg: Option<f64>,
    reps: Option<f64>,
    m: Option<f64>,
    #[serde(rename = "seg")] secs: Option<f64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Exercise {
    #[serde(rename = "nombre")] name: String,
    tpl: Option<String>,
    #[serde(rename = "series")] sets: Vec<LiftSet>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct HevyWorkout {
    #[serde(rename = "titulo")] title: String,
    #[serde(rename = "ini")] start: String,
    #[serde(rename = "fin")] end: Option<String>,
    #[serde(rename = "ejercicios")] exercises: Vec<Exercise>,
}
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Watch {
    #[serde(rename = "nombre")] name: String,
    #[serde(rename = "ini")] start: String,
    #[serde(rename = "fin")] end: String,
    kcal: Option<f64>,
    km: Option<f64>,
    #[serde(rename = "fc")] heart_rate: Option<f64>,
    #[serde(rename = "fuente")] source: Option<String>,
    #[serde(skip)] left_open: bool,
}

impl LiftSet {
    fn is_working(&self) -> bool { self.kind.as_deref() != Some("warmup") }
    /// Estimated one-rep max (Epley).
    fn strength(&self) -> f64 { match (self.kg, self.reps) { (Some(k), Some(r)) if k > 0. && r > 0. && r <= 12. => k * (1. + r / 30.), _ => 0. } }
    fn better(&self, o: &Self) -> bool { let (a, b) = ((self.kg.unwrap_or(0.), self.reps.unwrap_or(0.)), (o.kg.unwrap_or(0.), o.reps.unwrap_or(0.))); a.0 > b.0 || (a.0 == b.0 && a.1 > b.1) }
}
impl Exercise { fn id(&self) -> &str { self.tpl.as_deref().filter(|t| !t.is_empty()).unwrap_or(&self.name) } }
/// The first of the best, according to `better`.
fn best<'a>(v: impl Iterator<Item = &'a LiftSet>) -> Option<&'a LiftSet> { v.reduce(|a, x| if x.better(a) { x } else { a }) }

fn name_of(w: &Watch) -> &str {
    const NAMES: [(&[&str], &str); 14] = [(&["tradition", "strength", "fuerza"], "Fuerza"), (&["run", "correr", "carrera"], "Correr"), (&["walk", "camina"], "Caminar"), (&["hik", "sender"], "Senderismo"), (&["cycl", "bik", "cicl"], "Bici"), (&["swim", "nata"], "Nadar"), (&["hiit", "interval"], "Intervalos"),
        (&["yoga"], "Yoga"), (&["ellip", "elipt", "elípt"], "Elíptica"), (&["stair", "escal"], "Escaleras"), (&["row", "remo"], "Remo"), (&["soccer", "futbol", "fútbol"], "Fútbol"), (&["core"], "Abdomen"), (&["danc", "baile"], "Baile")];
    let n = w.name.to_lowercase();
    NAMES.iter().find(|(p, _)| p.iter().any(|x| n.contains(x))).map_or(&w.name, |x| x.1)
}
fn muscle(m: Option<&str>) -> &'static str {
    match m.unwrap_or("") {
        "abdominals" => "Abdomen", "shoulders" => "Hombros", "biceps" => "Bíceps", "triceps" => "Tríceps", "forearms" => "Antebrazos", "quadriceps" => "Cuádriceps", "hamstrings" => "Femorales", "calves" => "Pantorrillas", "glutes" => "Glúteos", "abductors" => "Abductores", "adductors" => "Aductores",
        "lats" | "upper_back" | "lower_back" => "Espalda", "traps" => "Trapecio", "chest" => "Pecho", "cardio" => "Cardio", "neck" => "Cuello", "full_body" => "Cuerpo completo", _ => "Otros",
    }
}
fn source_of(w: &Watch) -> &str { match w.source.as_deref() { Some(f) if !f.is_empty() && !f.to_lowercase().contains("watch") => f, _ => "Apple Watch" } }
fn is_hevy(w: &Watch) -> bool { w.source.as_deref().is_some_and(|f| f.to_lowercase().contains("hevy")) }
fn moment(s: &str) -> i64 { clock::parse(s).unwrap_or(0) }
/// How much of the shorter of two periods overlaps the other.
fn overlap(a: (i64, i64), b: (i64, i64)) -> f64 { let (c, m) = (a.1.min(b.1) - a.0.max(b.0), (a.1 - a.0).min(b.1 - b.0)); if c > 0 && m > 0 { c as f64 / m as f64 } else { 0. } }
fn period(w: &Watch) -> (i64, i64) { (moment(&w.start), moment(&w.end)) }
fn minutes(a: i64, b: i64) -> f64 { (b - a) as f64 / 6e4 }

/// Drops accidental taps and keeps only one if two apps recorded the same thing. More than 6 hours means it was left open: it counts, but without a duration.
fn cleaned(v: &Value) -> Vec<Watch> {
    let mut v: Vec<Watch> = serde_json::from_value(v.clone()).unwrap_or_default();
    v.sort_by(|a, b| b.kcal.unwrap_or(0.).total_cmp(&a.kcal.unwrap_or(0.)));
    let mut o: Vec<Watch> = vec![];
    for w in v {
        let r = period(&w);
        let (min, day) = (minutes(r.0, r.1), clock::local(r.0).0);
        let left_open = min > 360.;
        if min < 3. || (left_open && w.km.is_none_or(|k| k < 1.)) || o.iter().any(|x| name_of(x) == name_of(&w) && clock::local(period(x).0).0 == day && overlap(period(x), r) > 0.4) { continue; }
        o.push(Watch { left_open, ..w });
    }
    o
}
/// From the last workout: the heaviest weight for each exercise, against the previous time and the whole history.
fn last(h: &[HevyWorkout]) -> Value {
    let Some(w) = h.first() else { return Value::Null };
    let best_set = |x: &HevyWorkout, id: &str| best(x.exercises.iter().filter(|y| y.id() == id).flat_map(|e| &e.sets).filter(|s| s.is_working())).cloned();
    let (mut seen, mut exercises) = (HashSet::new(), vec![]);
    for e in &w.exercises {
        if !seen.insert(e.id()) { continue; }
        let Some(s) = best_set(w, e.id()) else { continue };
        let before: Vec<(String, LiftSet)> = h[1..].iter().filter_map(|x| Some((clock::day(moment(&x.start)), best_set(x, e.id())?))).collect();
        let since = before.iter().take_while(|x| x.1.kg == s.kg).last().map(|x| x.0.clone()); // since when the same weight has been lifted
        exercises.push(json!({ "desde": since, "nombre": e.name, "kg": choice(s.kg), "reps": choice(s.reps), "seg": choice(s.secs), "m": choice(s.m), "antes": before.first().map(|(f, p)| json!({ "fecha": f, "kg": choice(p.kg), "reps": choice(p.reps) })),
            "record": !before.is_empty() && s.kg.is_some_and(|k| k > 0.) && before.iter().all(|x| s.better(&x.1)) }));
    }
    json!({ "fecha": clock::day(moment(&w.start)), "titulo": w.title.trim(), "ejercicios": exercises })
}
struct Done { start: i64, day: Day, counts: bool, kg: f64, v: Value }
struct Hist { date: Day, kg: f64, reps: f64, rm: f64 }

pub fn summary(hevy: Option<&Value>, watch: Option<&Value>, today: Day) -> Value {
    let nothing = Value::Null;
    let (dh, dr) = (hevy.unwrap_or(&nothing), watch.unwrap_or(&nothing));
    let h: Vec<HevyWorkout> = list(&dh["entrenos"]).iter().filter_map(|w| serde_json::from_value(w.clone()).ok()).collect();
    let r = cleaned(&dr["entrenos"]);
    let mut used = vec![false; r.len()];
    let integer = |n: Option<f64>| choice(n.map(|n| rounded(n, 0)));
    let mut v: Vec<Done> = h.iter().map(|w| {
        let a = moment(&w.start);
        let b = a.max(w.end.as_deref().map_or(a, moment));
        let ss: Vec<&LiftSet> = w.exercises.iter().flat_map(|e| &e.sets).filter(|s| s.is_working()).collect();
        // the same workout is often in Hevy, in Health (Hevy copies it there) and on the watch: they are merged
        let rs: Vec<usize> = (0..r.len()).filter(|&i| !used[i] && !r[i].left_open && overlap((a, b), period(&r[i])) > 0.4).collect();
        for &i in &rs { used[i] = true; }
        let datum = |f: fn(&Watch) -> Option<f64>| rs.iter().find_map(|&i| f(&r[i]).filter(|n| *n != 0.));
        let (other, min, kg) = (rs.iter().map(|&i| &r[i]).find(|x| !is_hevy(x)), minutes(a, b), rounded(ss.iter().map(|x| x.kg.unwrap_or(0.) * x.reps.unwrap_or(0.)).sum(), 0));
        Done { start: a, day: clock::local(a).0, counts: true, kg, v: json!({ "fecha": clock::day(a), "titulo": w.title, "app": other.map_or("Hevy".into(), |o| format!("Hevy y {}", source_of(o))), "min": num(rounded(if min > 360. { 0. } else { min }, 0)), "series": ss.len(), "kg": num(kg), "ejercicios": w.exercises.len(), "kcal": integer(datum(|x| x.kcal)), "fc": integer(datum(|x| x.heart_rate)) }) }
    }).collect();
    for (w, u) in r.iter().zip(&used) {
        if *u || (!h.is_empty() && is_hevy(w)) { continue; }
        let ((a, b), n) = (period(w), name_of(w));
        let min = minutes(a, b);
        v.push(Done { start: a, day: clock::local(a).0, counts: n != "Caminar" && min >= 10., kg: 0., v: json!({ "fecha": clock::day(a), "titulo": n, "app": source_of(w), "min": integer(Some(min).filter(|_| !w.left_open)), "kcal": integer(w.kcal), "fc": integer(w.heart_rate), "km": choice(w.km.map(|k| rounded(k, 1))) }) });
    }
    v.sort_by_key(|x| -x.start);
    let mut days: Vec<Day> = v.iter().filter(|x| x.counts && x.day <= today).map(|x| x.day).collect();
    days.dedup();
    let (mut week, mut kgs): (HashMap<Day, usize>, HashMap<Day, f64>) = Default::default();
    for d in &days { *week.entry(dates::monday_of(*d)).or_default() += 1; }
    for x in &v { *kgs.entry(dates::monday_of(x.day)).or_default() += x.kg; }
    let l = dates::monday_of(today);
    let weeks: Vec<Value> = (0..12).map(|i| l + (i - 11) * 7).map(|l| json!({ "lunes": dates::iso(l), "dias": week.get(&l).unwrap_or(&0), "kg": num(*kgs.get(&l).unwrap_or(&0.)) })).collect();
    let streak = (0..).map(|i| (if week.contains_key(&l) { l } else { l - 7 }) - i * 7).take_while(|l| week.contains_key(l)).count();

    // main exercises and muscle groups
    let mut ranked: Vec<(&str, &str, usize, Vec<Hist>)> = vec![];
    let mut groups: Vec<(&str, usize)> = vec![];
    for w in h.iter().rev() {
        let f = clock::local(moment(&w.start)).0;
        for e in &w.exercises {
            let s: Vec<&LiftSet> = e.sets.iter().filter(|s| s.is_working()).collect();
            if f >= today - 27 && !s.is_empty() {
                let g = muscle(e.tpl.as_deref().and_then(|t| dh["musculos"][t].as_str()));
                match groups.iter_mut().find(|m| m.0 == g) { Some(m) => m.1 += s.len(), None => groups.push((g, s.len())) }
            }
            let Some(m) = s.into_iter().reduce(|a, x| if x.strength() > a.strength() { x } else { a }).filter(|m| m.strength() > 0.) else { continue };
            let i = ranked.iter().position(|x| x.0 == e.id()).unwrap_or_else(|| { ranked.push((e.id(), &e.name, 0, vec![])); ranked.len() - 1 });
            ranked[i].1 = &e.name;
            ranked[i].2 += usize::from(f >= today - 89);
            ranked[i].3.push(Hist { date: f, kg: m.kg.unwrap_or(0.), reps: m.reps.unwrap_or(0.), rm: m.strength() });
        }
    }
    ranked.retain(|x| x.2 > 0);
    ranked.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.len().cmp(&a.3.len())));
    let exercises: Vec<Value> = ranked.iter().take(8).filter_map(|(_, name, n, hist)| {
        let datum = |x: &Hist| json!({ "kg": num(x.kg), "reps": num(x.reps), "fecha": dates::iso(x.date) });
        let (m, u, i) = (hist.iter().reduce(|a, x| if x.rm > a.rm { x } else { a })?, hist.last()?, hist.iter().position(|x| x.date >= today - 89)?);
        Some(json!({ "nombre": name, "n": n, "mejor": datum(m), "ultimo": datum(u), "cambio": choice((i + 1 < hist.len()).then(|| rounded((u.rm / hist[i].rm - 1.) * 100., 0))) }))
    }).collect();
    groups.sort_by_key(|m| std::cmp::Reverse(m.1));
    let empty = Map::new();
    let dd = dr["dias"].as_object().unwrap_or(&empty);
    let mut weight: BTreeMap<String, f64> = list(&dh["medidas"]).iter().filter_map(|x| Some((x["fecha"].as_str()?.into(), x["kg"].as_f64()?))).collect();
    for (k, d) in dd { if let Some(p) = d["peso"].as_f64().filter(|p| *p != 0.) { weight.insert(k.clone(), rounded(p, 1)); } }
    let near: Map<String, Value> = dd.iter().filter(|(k, _)| dates::parse(k).is_some_and(|k| (today - 60..=today).contains(&k))).map(|(k, d)| (k.clone(), d.clone())).collect();
    let year = dates::parts(today).0;
    json!({ "hevy": hevy.is_some(), "reloj": watch.is_some(), "total": days.len(), "anio": days.iter().filter(|d| dates::parts(**d).0 == year).count(), "mes": days.iter().filter(|d| **d > today - 30).count(), "semana": week.get(&l).unwrap_or(&0), "racha": streak,
        "entrenados": days.iter().filter(|d| **d >= today - 60).map(|d| dates::iso(*d)).collect::<Vec<_>>(), "semanas": weeks, "lista": v.into_iter().take(30).map(|x| x.v).collect::<Vec<_>>(), "ejercicios": exercises, "ultimo": last(&h), "musculos": groups, "dias": near,
        "peso": weight.iter().skip(weight.len().saturating_sub(60)).map(|(k, p)| json!([k, num(*p)])).collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn h(f: &str, kg: f64) -> Value { json!({"id": f, "titulo": " Pierna ", "ini": format!("{f}T15:00:00Z"), "fin": format!("{f}T16:00:00Z"), "ejercicios": [{"nombre": "Sentadilla", "tpl": "S", "series": [{"tipo": "warmup", "kg": 90, "reps": 1}, {"tipo": "normal", "kg": kg, "reps": 8}]}]}) }
    fn r(n: &str, a: &str, b: &str, source: &str) -> Value { json!({"nombre": n, "ini": a, "fin": b, "kcal": 200.4, "km": 2.0, "fc": 120, "fuente": source}) }
    #[test]
    fn merges_duplicates_and_walking_does_not_count() {
        let hevy = json!({"musculos": {"S": "quadriceps"}, "medidas": [{"fecha": "2027-01-01", "kg": 70}], "entrenos": [h("2027-01-14", 52.5), h("2027-01-12", 50.), h("2027-01-05", 50.)]});
        let watch = json!({"dias": {"2027-01-14": {"pasos": 9000, "peso": 69.96}}, "entrenos": [
            r("Traditional Strength Training", "2027-01-14T15:02:00Z", "2027-01-14T15:58:00Z", "Apple Watch de Alex"), r("Traditional Strength Training", "2027-01-14T15:00:00Z", "2027-01-14T16:00:00Z", "Hevy"),
            r("Outdoor Walk", "2027-01-13T15:00:00Z", "2027-01-13T16:00:00Z", ""), r("Outdoor Run", "2027-01-11T15:00:00Z", "2027-01-11T15:30:00Z", "Strava"), r("Outdoor Run", "2027-01-11T15:00:10Z", "2027-01-11T15:30:10Z", "Apple Watch"), r("Yoga", "2027-01-10T15:00:00Z", "2027-01-10T15:01:00Z", "")]});
        let s = summary(Some(&hevy), Some(&watch), dates::parse("2027-01-15").unwrap());
        assert_eq!((&s["total"], &s["semana"], &s["racha"], &s["mes"]), (&json!(4), &json!(3), &json!(2), &json!(4)));
        let l = list(&s["lista"]);
        assert_eq!(l.iter().map(|x| field(x, "titulo")).collect::<Vec<_>>(), [" Pierna ", "Caminar", " Pierna ", "Correr", " Pierna "]);
        assert_eq!((field(&l[0], "app"), &l[0]["kcal"], &l[0]["kg"], &l[0]["min"]), ("Hevy y Apple Watch", &json!(200), &json!(420), &json!(60)));
        let u = &s["ultimo"]["ejercicios"][0];
        assert_eq!((&u["kg"], &u["record"], &u["antes"]["kg"], &u["desde"]), (&json!(52.5), &json!(true), &json!(50), &Value::Null));
        assert_eq!((&s["ejercicios"][0]["cambio"], &s["musculos"], &s["peso"]), (&json!(5), &json!([["Cuádriceps", 3]]), &json!([["2027-01-01", 70], ["2027-01-14", 70]])));
    }
    #[test]
    fn works_without_data() { let s = summary(None, None, 20_000); assert_eq!((&s["hevy"], &s["ultimo"], list(&s["semanas"]).len()), (&json!(false), &Value::Null, 12)); }
}

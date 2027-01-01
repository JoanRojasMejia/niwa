//! El resumen de salud: une lo de Hevy con lo del reloj sin contar dos veces el mismo entrenamiento.
use super::{hora, valor::*};
use crate::fechas::{self, Dia};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}};

#[derive(Deserialize, Default, Clone)] #[serde(default)] struct Serie { tipo: Option<String>, kg: Option<f64>, reps: Option<f64>, m: Option<f64>, seg: Option<f64> }
#[derive(Deserialize, Default)] #[serde(default)] struct Ejercicio { nombre: String, tpl: Option<String>, series: Vec<Serie> }
#[derive(Deserialize, Default)] #[serde(default)] struct Hevy { titulo: String, ini: String, fin: Option<String>, ejercicios: Vec<Ejercicio> }
#[derive(Deserialize, Default, Clone)] #[serde(default)] struct Reloj { nombre: String, ini: String, fin: String, kcal: Option<f64>, km: Option<f64>, fc: Option<f64>, fuente: Option<String>, #[serde(skip)] largo: bool }

impl Serie {
    fn util(&self) -> bool { self.tipo.as_deref() != Some("warmup") }
    /// El peso máximo estimado para una repetición (Epley).
    fn fuerza(&self) -> f64 { match (self.kg, self.reps) { (Some(k), Some(r)) if k > 0. && r > 0. && r <= 12. => k * (1. + r / 30.), _ => 0. } }
    fn gana(&self, o: &Self) -> bool { let (a, b) = ((self.kg.unwrap_or(0.), self.reps.unwrap_or(0.)), (o.kg.unwrap_or(0.), o.reps.unwrap_or(0.))); a.0 > b.0 || (a.0 == b.0 && a.1 > b.1) }
}
impl Ejercicio { fn id(&self) -> &str { self.tpl.as_deref().filter(|t| !t.is_empty()).unwrap_or(&self.nombre) } }
/// La primera de las mejores, según `gana`.
fn mejor<'a>(v: impl Iterator<Item = &'a Serie>) -> Option<&'a Serie> { v.reduce(|a, x| if x.gana(a) { x } else { a }) }

fn nombre_de(w: &Reloj) -> &str {
    const NOMBRES: [(&[&str], &str); 14] = [(&["tradition", "strength", "fuerza"], "Fuerza"), (&["run", "correr", "carrera"], "Correr"), (&["walk", "camina"], "Caminar"), (&["hik", "sender"], "Senderismo"), (&["cycl", "bik", "cicl"], "Bici"), (&["swim", "nata"], "Nadar"), (&["hiit", "interval"], "Intervalos"),
        (&["yoga"], "Yoga"), (&["ellip", "elipt", "elípt"], "Elíptica"), (&["stair", "escal"], "Escaleras"), (&["row", "remo"], "Remo"), (&["soccer", "futbol", "fútbol"], "Fútbol"), (&["core"], "Abdomen"), (&["danc", "baile"], "Baile")];
    let n = w.nombre.to_lowercase();
    NOMBRES.iter().find(|(p, _)| p.iter().any(|x| n.contains(x))).map_or(&w.nombre, |x| x.1)
}
fn musculo(m: Option<&str>) -> &'static str {
    match m.unwrap_or("") {
        "abdominals" => "Abdomen", "shoulders" => "Hombros", "biceps" => "Bíceps", "triceps" => "Tríceps", "forearms" => "Antebrazos", "quadriceps" => "Cuádriceps", "hamstrings" => "Femorales", "calves" => "Pantorrillas", "glutes" => "Glúteos", "abductors" => "Abductores", "adductors" => "Aductores",
        "lats" | "upper_back" | "lower_back" => "Espalda", "traps" => "Trapecio", "chest" => "Pecho", "cardio" => "Cardio", "neck" => "Cuello", "full_body" => "Cuerpo completo", _ => "Otros",
    }
}
fn de_donde(w: &Reloj) -> &str { match w.fuente.as_deref() { Some(f) if !f.is_empty() && !f.to_lowercase().contains("watch") => f, _ => "Apple Watch" } }
fn es_hevy(w: &Reloj) -> bool { w.fuente.as_deref().is_some_and(|f| f.to_lowercase().contains("hevy")) }
fn momento(s: &str) -> i64 { hora::leer(s).unwrap_or(0) }
/// Qué parte del más corto de dos ratos se cruza con el otro.
fn cruce(a: (i64, i64), b: (i64, i64)) -> f64 { let (c, m) = (a.1.min(b.1) - a.0.max(b.0), (a.1 - a.0).min(b.1 - b.0)); if c > 0 && m > 0 { c as f64 / m as f64 } else { 0. } }
fn rato(w: &Reloj) -> (i64, i64) { (momento(&w.ini), momento(&w.fin)) }
fn minutos(a: i64, b: i64) -> f64 { (b - a) as f64 / 6e4 }

/// Quita toques sin querer y deja uno solo si dos apps grabaron lo mismo. Más de 6 horas es que quedó abierto: cuenta, pero sin duración.
fn limpios(v: &Value) -> Vec<Reloj> {
    let mut v: Vec<Reloj> = serde_json::from_value(v.clone()).unwrap_or_default();
    v.sort_by(|a, b| b.kcal.unwrap_or(0.).total_cmp(&a.kcal.unwrap_or(0.)));
    let mut o: Vec<Reloj> = vec![];
    for w in v {
        let r = rato(&w);
        let (min, dia) = (minutos(r.0, r.1), hora::local(r.0).0);
        let largo = min > 360.;
        if min < 3. || (largo && w.km.is_none_or(|k| k < 1.)) || o.iter().any(|x| nombre_de(x) == nombre_de(&w) && hora::local(rato(x).0).0 == dia && cruce(rato(x), r) > 0.4) { continue; }
        o.push(Reloj { largo, ..w });
    }
    o
}
/// Del último entrenamiento: el peso más alto de cada ejercicio, frente a la vez anterior y a todo el historial.
fn ultimo(h: &[Hevy]) -> Value {
    let Some(w) = h.first() else { return Value::Null };
    let de = |x: &Hevy, id: &str| mejor(x.ejercicios.iter().filter(|y| y.id() == id).flat_map(|e| &e.series).filter(|s| s.util())).cloned();
    let (mut ya, mut ejercicios) = (HashSet::new(), vec![]);
    for e in &w.ejercicios {
        if !ya.insert(e.id()) { continue; }
        let Some(s) = de(w, e.id()) else { continue };
        let antes: Vec<(String, Serie)> = h[1..].iter().filter_map(|x| Some((hora::dia(momento(&x.ini)), de(x, e.id())?))).collect();
        let desde = antes.iter().take_while(|x| x.1.kg == s.kg).last().map(|x| x.0.clone()); // desde cuándo carga el mismo peso
        ejercicios.push(json!({ "desde": desde, "nombre": e.nombre, "kg": opcion(s.kg), "reps": opcion(s.reps), "seg": opcion(s.seg), "m": opcion(s.m), "antes": antes.first().map(|(f, p)| json!({ "fecha": f, "kg": opcion(p.kg), "reps": opcion(p.reps) })),
            "record": !antes.is_empty() && s.kg.is_some_and(|k| k > 0.) && antes.iter().all(|x| s.gana(&x.1)) }));
    }
    json!({ "fecha": hora::dia(momento(&w.ini)), "titulo": w.titulo.trim(), "ejercicios": ejercicios })
}
struct Hecho { ini: i64, dia: Dia, cuenta: bool, kg: f64, v: Value }
struct Hist { fecha: Dia, kg: f64, reps: f64, rm: f64 }

pub fn resumen(hevy: Option<&Value>, reloj: Option<&Value>, hoy: Dia) -> Value {
    let nada = Value::Null;
    let (dh, dr) = (hevy.unwrap_or(&nada), reloj.unwrap_or(&nada));
    let h: Vec<Hevy> = lista(&dh["entrenos"]).iter().filter_map(|w| serde_json::from_value(w.clone()).ok()).collect();
    let r = limpios(&dr["entrenos"]);
    let mut usados = vec![false; r.len()];
    let entero = |n: Option<f64>| opcion(n.map(|n| redondo(n, 0)));
    let mut v: Vec<Hecho> = h.iter().map(|w| {
        let a = momento(&w.ini);
        let b = a.max(w.fin.as_deref().map_or(a, momento));
        let ss: Vec<&Serie> = w.ejercicios.iter().flat_map(|e| &e.series).filter(|s| s.util()).collect();
        // el mismo entrenamiento suele estar en Hevy, en Salud (Hevy lo copia allá) y en el reloj: se une
        let rs: Vec<usize> = (0..r.len()).filter(|&i| !usados[i] && !r[i].largo && cruce((a, b), rato(&r[i])) > 0.4).collect();
        for &i in &rs { usados[i] = true; }
        let dato = |f: fn(&Reloj) -> Option<f64>| rs.iter().find_map(|&i| f(&r[i]).filter(|n| *n != 0.));
        let (otro, min, kg) = (rs.iter().map(|&i| &r[i]).find(|x| !es_hevy(x)), minutos(a, b), redondo(ss.iter().map(|x| x.kg.unwrap_or(0.) * x.reps.unwrap_or(0.)).sum(), 0));
        Hecho { ini: a, dia: hora::local(a).0, cuenta: true, kg, v: json!({ "fecha": hora::dia(a), "titulo": w.titulo, "app": otro.map_or("Hevy".into(), |o| format!("Hevy y {}", de_donde(o))), "min": num(redondo(if min > 360. { 0. } else { min }, 0)), "series": ss.len(), "kg": num(kg), "ejercicios": w.ejercicios.len(), "kcal": entero(dato(|x| x.kcal)), "fc": entero(dato(|x| x.fc)) }) }
    }).collect();
    for (w, u) in r.iter().zip(&usados) {
        if *u || (!h.is_empty() && es_hevy(w)) { continue; }
        let ((a, b), n) = (rato(w), nombre_de(w));
        let min = minutos(a, b);
        v.push(Hecho { ini: a, dia: hora::local(a).0, cuenta: n != "Caminar" && min >= 10., kg: 0., v: json!({ "fecha": hora::dia(a), "titulo": n, "app": de_donde(w), "min": entero(Some(min).filter(|_| !w.largo)), "kcal": entero(w.kcal), "fc": entero(w.fc), "km": opcion(w.km.map(|k| redondo(k, 1))) }) });
    }
    v.sort_by_key(|x| -x.ini);
    let mut dias: Vec<Dia> = v.iter().filter(|x| x.cuenta && x.dia <= hoy).map(|x| x.dia).collect();
    dias.dedup();
    let (mut sem, mut kgs): (HashMap<Dia, usize>, HashMap<Dia, f64>) = Default::default();
    for d in &dias { *sem.entry(fechas::lunes_de(*d)).or_default() += 1; }
    for x in &v { *kgs.entry(fechas::lunes_de(x.dia)).or_default() += x.kg; }
    let l = fechas::lunes_de(hoy);
    let semanas: Vec<Value> = (0..12).map(|i| l + (i - 11) * 7).map(|l| json!({ "lunes": fechas::iso(l), "dias": sem.get(&l).unwrap_or(&0), "kg": num(*kgs.get(&l).unwrap_or(&0.)) })).collect();
    let racha = (0..).map(|i| (if sem.contains_key(&l) { l } else { l - 7 }) - i * 7).take_while(|l| sem.contains_key(l)).count();

    // ejercicios principales y grupos musculares
    let mut ej: Vec<(&str, &str, usize, Vec<Hist>)> = vec![];
    let mut mus: Vec<(&str, usize)> = vec![];
    for w in h.iter().rev() {
        let f = hora::local(momento(&w.ini)).0;
        for e in &w.ejercicios {
            let s: Vec<&Serie> = e.series.iter().filter(|s| s.util()).collect();
            if f >= hoy - 27 && !s.is_empty() {
                let g = musculo(e.tpl.as_deref().and_then(|t| dh["musculos"][t].as_str()));
                match mus.iter_mut().find(|m| m.0 == g) { Some(m) => m.1 += s.len(), None => mus.push((g, s.len())) }
            }
            let Some(m) = s.into_iter().reduce(|a, x| if x.fuerza() > a.fuerza() { x } else { a }).filter(|m| m.fuerza() > 0.) else { continue };
            let i = ej.iter().position(|x| x.0 == e.id()).unwrap_or_else(|| { ej.push((e.id(), &e.nombre, 0, vec![])); ej.len() - 1 });
            ej[i].1 = &e.nombre;
            ej[i].2 += usize::from(f >= hoy - 89);
            ej[i].3.push(Hist { fecha: f, kg: m.kg.unwrap_or(0.), reps: m.reps.unwrap_or(0.), rm: m.fuerza() });
        }
    }
    ej.retain(|x| x.2 > 0);
    ej.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.len().cmp(&a.3.len())));
    let ejercicios: Vec<Value> = ej.iter().take(8).filter_map(|(_, nombre, n, hist)| {
        let dato = |x: &Hist| json!({ "kg": num(x.kg), "reps": num(x.reps), "fecha": fechas::iso(x.fecha) });
        let (m, u, i) = (hist.iter().reduce(|a, x| if x.rm > a.rm { x } else { a })?, hist.last()?, hist.iter().position(|x| x.fecha >= hoy - 89)?);
        Some(json!({ "nombre": nombre, "n": n, "mejor": dato(m), "ultimo": dato(u), "cambio": opcion((i + 1 < hist.len()).then(|| redondo((u.rm / hist[i].rm - 1.) * 100., 0))) }))
    }).collect();
    mus.sort_by_key(|m| std::cmp::Reverse(m.1));
    let vacio = Map::new();
    let dd = dr["dias"].as_object().unwrap_or(&vacio);
    let mut peso: BTreeMap<String, f64> = lista(&dh["medidas"]).iter().filter_map(|x| Some((x["fecha"].as_str()?.into(), x["kg"].as_f64()?))).collect();
    for (k, d) in dd { if let Some(p) = d["peso"].as_f64().filter(|p| *p != 0.) { peso.insert(k.clone(), redondo(p, 1)); } }
    let cerca: Map<String, Value> = dd.iter().filter(|(k, _)| fechas::leer(k).is_some_and(|k| (hoy - 60..=hoy).contains(&k))).map(|(k, d)| (k.clone(), d.clone())).collect();
    let anio = fechas::partes(hoy).0;
    json!({ "hevy": hevy.is_some(), "reloj": reloj.is_some(), "total": dias.len(), "anio": dias.iter().filter(|d| fechas::partes(**d).0 == anio).count(), "mes": dias.iter().filter(|d| **d > hoy - 30).count(), "semana": sem.get(&l).unwrap_or(&0), "racha": racha,
        "entrenados": dias.iter().filter(|d| **d >= hoy - 60).map(|d| fechas::iso(*d)).collect::<Vec<_>>(), "semanas": semanas, "lista": v.into_iter().take(30).map(|x| x.v).collect::<Vec<_>>(), "ejercicios": ejercicios, "ultimo": ultimo(&h), "musculos": mus, "dias": cerca,
        "peso": peso.iter().skip(peso.len().saturating_sub(60)).map(|(k, p)| json!([k, num(*p)])).collect::<Vec<_>>() })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn h(f: &str, kg: f64) -> Value { json!({"id": f, "titulo": " Pierna ", "ini": format!("{f}T15:00:00Z"), "fin": format!("{f}T16:00:00Z"), "ejercicios": [{"nombre": "Sentadilla", "tpl": "S", "series": [{"tipo": "warmup", "kg": 90, "reps": 1}, {"tipo": "normal", "kg": kg, "reps": 8}]}]}) }
    fn r(n: &str, a: &str, b: &str, de: &str) -> Value { json!({"nombre": n, "ini": a, "fin": b, "kcal": 200.4, "km": 2.0, "fc": 120, "fuente": de}) }
    #[test]
    fn une_lo_repetido_y_caminar_no_cuenta() {
        let hevy = json!({"musculos": {"S": "quadriceps"}, "medidas": [{"fecha": "2027-01-01", "kg": 70}], "entrenos": [h("2027-01-14", 52.5), h("2027-01-12", 50.), h("2027-01-05", 50.)]});
        let reloj = json!({"dias": {"2027-01-14": {"pasos": 9000, "peso": 69.96}}, "entrenos": [
            r("Traditional Strength Training", "2027-01-14T15:02:00Z", "2027-01-14T15:58:00Z", "Apple Watch de Alex"), r("Traditional Strength Training", "2027-01-14T15:00:00Z", "2027-01-14T16:00:00Z", "Hevy"),
            r("Outdoor Walk", "2027-01-13T15:00:00Z", "2027-01-13T16:00:00Z", ""), r("Outdoor Run", "2027-01-11T15:00:00Z", "2027-01-11T15:30:00Z", "Strava"), r("Outdoor Run", "2027-01-11T15:00:10Z", "2027-01-11T15:30:10Z", "Apple Watch"), r("Yoga", "2027-01-10T15:00:00Z", "2027-01-10T15:01:00Z", "")]});
        let s = resumen(Some(&hevy), Some(&reloj), fechas::leer("2027-01-15").unwrap());
        assert_eq!((&s["total"], &s["semana"], &s["racha"], &s["mes"]), (&json!(4), &json!(3), &json!(2), &json!(4)));
        let l = lista(&s["lista"]);
        assert_eq!(l.iter().map(|x| de(x, "titulo")).collect::<Vec<_>>(), [" Pierna ", "Caminar", " Pierna ", "Correr", " Pierna "]);
        assert_eq!((de(&l[0], "app"), &l[0]["kcal"], &l[0]["kg"], &l[0]["min"]), ("Hevy y Apple Watch", &json!(200), &json!(420), &json!(60)));
        let u = &s["ultimo"]["ejercicios"][0];
        assert_eq!((&u["kg"], &u["record"], &u["antes"]["kg"], &u["desde"]), (&json!(52.5), &json!(true), &json!(50), &Value::Null));
        assert_eq!((&s["ejercicios"][0]["cambio"], &s["musculos"], &s["peso"]), (&json!(5), &json!([["Cuádriceps", 3]]), &json!([["2027-01-01", 70], ["2027-01-14", 70]])));
    }
    #[test]
    fn sin_datos_no_falla() { let s = resumen(None, None, 20_000); assert_eq!((&s["hevy"], &s["ultimo"], lista(&s["semanas"]).len()), (&json!(false), &Value::Null, 12)); }
}

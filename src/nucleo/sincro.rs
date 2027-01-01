//! Une lo que cambia aquí con lo que cambia en el iPhone. Cada aparato escribe solo su archivo en iCloud y lee el del otro, así nunca se pisan.
//! Cada tarea, meta o hábito lleva la hora de su último cambio y gana el más reciente. El formato es el mismo de la app del iPhone.
use super::{disco::Disco, valor::*};
use serde_json::{Map, Value, json};

const LISTAS: [&str; 6] = ["tareas", "metas", "inversiones", "vision", "agenda", "paquetes"];
const SUELTOS: [&str; 2] = ["universidad", "calendario"];
/// `{ "tareas/t1": [hora, valor o null si se quitó] }`
pub type Registro = Map<String, Value>;

/// Lo que esta versión no conoce lo escribió una más nueva: se deja como está.
fn conoce(k: &str) -> bool { let n = k.split('/').next().unwrap_or(""); LISTAS.contains(&n) || SUELTOS.contains(&n) || ["habitos", "marcas", "dias"].contains(&n) }

/// Todos los archivos en una sola tabla: `tareas/t1`, `marcas/2027-01-05/h1`.
fn aplanar(d: &Map<String, Value>) -> Map<String, Value> {
    let mut o = Map::new();
    let de_ = |n: &str| d.get(n).unwrap_or(&Value::Null);
    for n in LISTAS { for x in lista(de_(n)) { o.insert(if x["id"].is_null() { format!("{n}/{} {}", de(x, "fecha"), de(x, "titulo")) } else { format!("{n}/{}", texto(&x["id"], 200)) }, x.clone()); } }
    for n in SUELTOS { if verdad(de_(n)) { o.insert(n.into(), de_(n).clone()); } }
    let h = de_("habitos");
    for x in lista(&h["lista"]) { o.insert(format!("habitos/{}", de(x, "id")), x.clone()); }
    for (f, ids) in h["marcas"].as_object().into_iter().flatten() { for id in lista(ids) { o.insert(format!("marcas/{f}/{}", id.as_str().unwrap_or("")), true.into()); } }
    for (f, x) in h["dias"].as_object().into_iter().flatten() { o.insert(format!("dias/{f}"), x.clone()); }
    o
}
fn armar(reg: &Registro) -> Map<String, Value> {
    let mut d: Map<String, Value> = [("habitos".to_string(), json!({ "lista": [], "marcas": {}, "dias": {} }))].into_iter().chain(LISTAS.iter().map(|n| (n.to_string(), json!([])))).collect();
    let meter = |v: &mut Value, x: Value| if let Value::Array(a) = v { a.push(x) } else { *v = json!([x]) };
    for (k, x) in reg {
        let v = x[1].clone();
        if v.is_null() { continue; }
        let p: Vec<&str> = k.splitn(3, '/').collect();
        match p[..] {
            [n] if SUELTOS.contains(&n) => { d.insert(n.into(), v); }
            ["habitos", _, ..] => meter(&mut d["habitos"]["lista"], v),
            ["marcas", f, id] => meter(&mut d["habitos"]["marcas"][f], id.into()),
            ["dias", f] => d["habitos"]["dias"][f] = v,
            [n, ..] if LISTAS.contains(&n) => meter(&mut d[n], v),
            _ => {}
        }
    }
    d
}
/// El registro nuevo y si algo cambió por lo que llegó de afuera.
fn unir(reg: &Registro, locales: &Map<String, Value>, otros: &[Value], ahora: i64) -> (Registro, bool) {
    let (mut r, mut de_afuera) = (reg.clone(), false);
    let hora = |x: &Value| x[0].as_f64().unwrap_or(0.);
    for k in reg.keys().chain(locales.keys().filter(|k| !reg.contains_key(*k))).filter(|k| conoce(k)) {
        let v = locales.get(k).unwrap_or(&Value::Null);
        if reg.get(k).map_or(!v.is_null(), |x| !igual(&x[1], v)) { let h = reg.get(k).map_or(0., hora); r.insert(k.clone(), json!([num((ahora as f64).max(h + 1.)), v])); }
    }
    for (k, x) in otros.iter().filter_map(Value::as_object).flatten() {
        if !x.is_array() || hora(x) <= 0. { continue; }
        let y = r.get(k);
        // a la misma hora gana el mismo en los dos aparatos
        if y.is_some_and(|y| hora(x) < hora(y) || (hora(x) == hora(y) && compacto(&x[1]) <= compacto(&y[1]))) { continue; }
        if y.is_none_or(|y| !igual(&y[1], &x[1])) && (!x[1].is_null() || y.is_some_and(|y| !y[1].is_null())) { de_afuera = true; }
        r.insert(k.clone(), x.clone());
    }
    (r, de_afuera)
}
/// Recibe lo del otro aparato y devuelve lo que este tiene que publicar.
pub fn sincronizar(d: &Disco, otro: Value, ahora: i64) -> Result<Registro, String> {
    let antes = match d.leer_o("registro.json", json!({}))? { Value::Object(o) => o, _ => Map::new() };
    let mut hay = Map::new();
    for n in LISTAS.iter().chain(&SUELTOS).chain(&["habitos"]) { if let Some(v) = d.leer(&format!("{n}.json"))? { hay.insert(n.to_string(), v); } }
    let (reg, de_afuera) = unir(&antes, &aplanar(&hay), &[otro], ahora);
    if de_afuera { for (k, v) in armar(&reg) { if !igual(&v, hay.get(&k).unwrap_or(&Value::Null)) { d.guardar(&format!("{k}.json"), &v)?; } } }
    if !igual(&Value::Object(reg.clone()), &Value::Object(antes)) { d.guardar("registro.json", &Value::Object(reg.clone()))?; }
    Ok(reg)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::nucleo::disco::pruebas::Temporal;
    fn aparato(n: &str) -> (Temporal, Disco) { let t = Temporal::nueva(n); let d = Disco { carpeta: t.0.clone() }; (t, d) }
    fn pasar(a: &Disco, b: &Disco, h: i64) { let r = sincronizar(a, json!({}), h).unwrap(); let s = sincronizar(b, Value::Object(r), h).unwrap(); sincronizar(a, Value::Object(s), h).unwrap(); }
    #[test]
    fn dos_aparatos_quedan_iguales_y_gana_lo_mas_reciente() {
        let ((_x, a), (_y, b)) = (aparato("mac"), aparato("telefono"));
        a.guardar("tareas.json", &json!([{"id": "1", "texto": "uno"}, {"id": "2", "texto": "dos"}])).unwrap();
        b.guardar("habitos.json", &json!({"lista": [{"id": "h", "nombre": "Leer"}], "marcas": {"2027-01-05": ["h"]}, "dias": {"2027-01-05": {"animo": 4, "sueno": null}}})).unwrap();
        pasar(&a, &b, 100);
        assert_eq!(a.leer("habitos.json").unwrap(), b.leer("habitos.json").unwrap());
        assert_eq!(lista(&b.leer("tareas.json").unwrap().unwrap()).len(), 2);
        // cada uno cambia algo distinto y los dos tocan la misma tarea
        a.guardar("tareas.json", &json!([{"id": "1", "texto": "del mac"}])).unwrap();
        let ra = sincronizar(&a, json!({}), 200).unwrap();
        b.guardar("tareas.json", &json!([{"id": "1", "texto": "del teléfono"}, {"id": "2", "texto": "dos"}])).unwrap();
        let rb = sincronizar(&b, Value::Object(ra), 300).unwrap();
        sincronizar(&a, Value::Object(rb), 400).unwrap();
        for d in [&a, &b] { assert_eq!(d.leer("tareas.json").unwrap().unwrap(), json!([{"id": "1", "texto": "del teléfono"}])); }
    }
    #[test]
    fn lo_desconocido_se_conserva_y_la_hora_no_retrocede() {
        let reg = json!({"recetas/1": [5, {"a": 1}], "tareas/1": [900, {"id": "1"}]}).as_object().unwrap().clone();
        let (r, fuera) = unir(&reg, &Map::new(), &[json!({"tareas/2": "mal", "tareas/3": [0, 1]})], 100);
        assert_eq!((Value::Object(r), fuera), (json!({"recetas/1": [5, {"a": 1}], "tareas/1": [901, null]}), false));
    }
}

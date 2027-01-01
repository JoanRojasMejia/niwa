//! Merges what changes here with what changes on the iPhone. Each device writes only its own file in iCloud and reads the other's, so they never overwrite each other.
//! Each task, goal or habit carries the time of its last change, and the latest wins. The format is the iPhone app's.
use super::{disk::Disk, value::*};
use serde_json::{Map, Value, json};

const LISTS: [&str; 6] = ["tareas", "metas", "inversiones", "vision", "agenda", "paquetes"];
const LOOSE: [&str; 2] = ["universidad", "calendario"];
/// `{ "tareas/t1": [time, value or null if removed] }`
pub type Registry = Map<String, Value>;

/// Whatever this version does not know was written by a newer one: leave it as is.
fn knows(k: &str) -> bool { let n = k.split('/').next().unwrap_or(""); LISTS.contains(&n) || LOOSE.contains(&n) || ["habitos", "marcas", "dias"].contains(&n) }

/// All the files in a single table: `tareas/t1`, `marcas/2027-01-05/h1`.
fn flatten(d: &Map<String, Value>) -> Map<String, Value> {
    let mut o = Map::new();
    let table_of = |n: &str| d.get(n).unwrap_or(&Value::Null);
    for n in LISTS { for x in list(table_of(n)) { o.insert(if x["id"].is_null() { format!("{n}/{} {}", field(x, "fecha"), field(x, "titulo")) } else { format!("{n}/{}", text(&x["id"], 200)) }, x.clone()); } }
    for n in LOOSE { if truthy(table_of(n)) { o.insert(n.into(), table_of(n).clone()); } }
    let h = table_of("habitos");
    for x in list(&h["lista"]) { o.insert(format!("habitos/{}", field(x, "id")), x.clone()); }
    for (f, ids) in h["marcas"].as_object().into_iter().flatten() { for id in list(ids) { o.insert(format!("marcas/{f}/{}", id.as_str().unwrap_or("")), true.into()); } }
    for (f, x) in h["dias"].as_object().into_iter().flatten() { o.insert(format!("dias/{f}"), x.clone()); }
    o
}
fn rebuild(reg: &Registry) -> Map<String, Value> {
    let mut d: Map<String, Value> = [("habitos".to_string(), json!({ "lista": [], "marcas": {}, "dias": {} }))].into_iter().chain(LISTS.iter().map(|n| (n.to_string(), json!([])))).collect();
    let put = |v: &mut Value, x: Value| if let Value::Array(a) = v { a.push(x) } else { *v = json!([x]) };
    for (k, x) in reg {
        let v = x[1].clone();
        if v.is_null() { continue; }
        let p: Vec<&str> = k.splitn(3, '/').collect();
        match p[..] {
            [n] if LOOSE.contains(&n) => { d.insert(n.into(), v); }
            ["habitos", _, ..] => put(&mut d["habitos"]["lista"], v),
            ["marcas", f, id] => put(&mut d["habitos"]["marcas"][f], id.into()),
            ["dias", f] => d["habitos"]["dias"][f] = v,
            [n, ..] if LISTS.contains(&n) => put(&mut d[n], v),
            _ => {}
        }
    }
    d
}
/// The new registry and whether anything changed because of what came from outside.
fn merge(reg: &Registry, local: &Map<String, Value>, others: &[Value], now: i64) -> (Registry, bool) {
    let (mut r, mut from_outside) = (reg.clone(), false);
    let time = |x: &Value| x[0].as_f64().unwrap_or(0.);
    for k in reg.keys().chain(local.keys().filter(|k| !reg.contains_key(*k))).filter(|k| knows(k)) {
        let v = local.get(k).unwrap_or(&Value::Null);
        if reg.get(k).map_or(!v.is_null(), |x| !equals(&x[1], v)) { let h = reg.get(k).map_or(0., time); r.insert(k.clone(), json!([num((now as f64).max(h + 1.)), v])); }
    }
    for (k, x) in others.iter().filter_map(Value::as_object).flatten() {
        if !x.is_array() || time(x) <= 0. { continue; }
        let y = r.get(k);
        // at the same time, the same one wins on both devices
        if y.is_some_and(|y| time(x) < time(y) || (time(x) == time(y) && compact(&x[1]) <= compact(&y[1]))) { continue; }
        if y.is_none_or(|y| !equals(&y[1], &x[1])) && (!x[1].is_null() || y.is_some_and(|y| !y[1].is_null())) { from_outside = true; }
        r.insert(k.clone(), x.clone());
    }
    (r, from_outside)
}
/// Receives the other device's entries and returns what this one has to publish.
pub fn merge_remote(d: &Disk, other: Value, now: i64) -> Result<Registry, String> {
    let before = match d.read_or("registro.json", json!({}))? { Value::Object(o) => o, _ => Map::new() };
    let mut ready = Map::new();
    for n in LISTS.iter().chain(&LOOSE).chain(&["habitos"]) { if let Some(v) = d.read(&format!("{n}.json"))? { ready.insert(n.to_string(), v); } }
    let (reg, from_outside) = merge(&before, &flatten(&ready), &[other], now);
    if from_outside { for (k, v) in rebuild(&reg) { if !equals(&v, ready.get(&k).unwrap_or(&Value::Null)) { d.save(&format!("{k}.json"), &v)?; } } }
    if !equals(&Value::Object(reg.clone()), &Value::Object(before)) { d.save("registro.json", &Value::Object(reg.clone()))?; }
    Ok(reg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::disk::tests::TempDir;
    fn device(n: &str) -> (TempDir, Disk) { let t = TempDir::new(n); let d = Disk { folder: t.0.clone() }; (t, d) }
    fn pass(a: &Disk, b: &Disk, h: i64) { let r = merge_remote(a, json!({}), h).unwrap(); let s = merge_remote(b, Value::Object(r), h).unwrap(); merge_remote(a, Value::Object(s), h).unwrap(); }
    #[test]
    fn two_devices_converge_and_the_latest_wins() {
        let ((_x, a), (_y, b)) = (device("mac"), device("phone"));
        a.save("tareas.json", &json!([{"id": "1", "texto": "uno"}, {"id": "2", "texto": "dos"}])).unwrap();
        b.save("habitos.json", &json!({"lista": [{"id": "h", "nombre": "Leer"}], "marcas": {"2027-01-05": ["h"]}, "dias": {"2027-01-05": {"animo": 4, "sueno": null}}})).unwrap();
        pass(&a, &b, 100);
        assert_eq!(a.read("habitos.json").unwrap(), b.read("habitos.json").unwrap());
        assert_eq!(list(&b.read("tareas.json").unwrap().unwrap()).len(), 2);
        // each changes something different, and both touch the same task
        a.save("tareas.json", &json!([{"id": "1", "texto": "del mac"}])).unwrap();
        let ra = merge_remote(&a, json!({}), 200).unwrap();
        b.save("tareas.json", &json!([{"id": "1", "texto": "del teléfono"}, {"id": "2", "texto": "dos"}])).unwrap();
        let rb = merge_remote(&b, Value::Object(ra), 300).unwrap();
        merge_remote(&a, Value::Object(rb), 400).unwrap();
        for d in [&a, &b] { assert_eq!(d.read("tareas.json").unwrap().unwrap(), json!([{"id": "1", "texto": "del teléfono"}])); }
    }
    #[test]
    fn unknown_entries_survive_and_time_never_goes_back() {
        let reg = json!({"recetas/1": [5, {"a": 1}], "tareas/1": [900, {"id": "1"}]}).as_object().unwrap().clone();
        let (r, outside) = merge(&reg, &Map::new(), &[json!({"tareas/2": "mal", "tareas/3": [0, 1]})], 100);
        assert_eq!((Value::Object(r), outside), (json!({"recetas/1": [5, {"a": 1}], "tareas/1": [901, null]}), false));
    }
}

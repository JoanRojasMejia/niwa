//! Finance notes in Markdown (one per month, debts and funds) and purchases from bank statements. Read-only: nothing is ever written here.
use super::{disk, value::*};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{fs, path::{Path, PathBuf}, sync::LazyLock};

const SINCE: &str = "2026-01";
const YEAR: i64 = 2027;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
macro_rules! pattern { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
pattern!(NUMBER, r"(-?)\s*(\d[\d.]*)");
pattern!(DEPTH, r"^([ \t]*)-\s+");
pattern!(TOTAL, r"(?i)\btotal\b");
pattern!(FUND, r"-\s+Fondo\s+(.+?)\s*->(.*)✅");
pattern!(INSTALLMENT, r"-\s+Cuota (\d+), (\d+) de (\w+)\s*->(.*)");
pattern!(OWED_TO_ME, r"-\s+(Cuota .+?)\s*->(.*)");
pattern!(DATE, r"^(\d\d)/(\d\d)/(\d{4})$");

/// `-> 1.234.567 ✅` is 1234567.
fn number(s: &str) -> Option<f64> {
    let m = NUMBER.captures(s)?;
    let n: f64 = m[2].replace('.', "").parse().ok()?;
    Some(if m[1].is_empty() { n } else { -n })
}
fn value(l: &str) -> Option<f64> { number(l.split_once("->")?.1) }
/// How deep in the list a line is; 0 if it is not part of a list.
fn level(l: &str) -> usize { DEPTH.captures(l).map_or(0, |m| m[1].replace('\t', "    ").len() / 4 + 1) }
fn label(l: &str) -> String { DEPTH.replace(l, "").split("->").next().unwrap_or("").replace(['⭐', '\u{fe0f}', '✅'], "").trim().into() }
fn without_accents(s: &str) -> String { s.to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect() }
fn section_name(n: &str) -> &'static str {
    let n = n.to_lowercase();
    if n.contains("esencial") { "Esenciales" } else if n.starts_with("ahorro") { "Ahorros" } else if n.contains("cesant") || n.contains("aporte") { "Cesantías y aportes" } else if n.contains("tarjeta") { "Tarjetas" } else if n.contains("adicional") { "Adicionales" } else if n.starts_with("deb") { "Deudas" } else { "Otros" }
}

/// What is written by hand every two weeks: the paycheck, its sections and the total.
fn parse_note(t: &str) -> (f64, f64, Map<String, Value>) {
    let t = t.split("## Detalle de compras").next().unwrap_or("");
    let (mut income, mut expenses, mut sections) = (0., 0., Map::new());
    let mut blocks: Vec<Vec<&str>> = vec![vec![]];
    for l in t.split('\n') {
        if l.trim_end() == "---" || (l.starts_with("##") && l[2..].starts_with(char::is_whitespace)) { blocks.push(vec![]); }
        if let Some(b) = blocks.last_mut() { b.push(l); }
    }
    for b in &blocks {
        let loose: Vec<(String, f64)> = b.iter().filter(|l| l.contains("->") && !l.starts_with([' ', '\t', '-'])).map(|l| (label(l).to_lowercase(), value(l).unwrap_or(0.))).collect();
        let added: f64 = loose.iter().filter(|x| x.0.contains("pago nomina") || x.0.contains("pago de liquidaci")).map(|x| x.1).sum();
        if added == 0. { continue; }
        income += added;
        expenses += loose.iter().find(|x| x.0 == "total general").or_else(|| loose.iter().rev().find(|x| x.0 == "total" || x.0 == "total gastado")).map_or(0., |x| x.1);
        // each section counts its "Total"; if it has none, the sum of its lines
        let (mut sec, mut sum, mut total) = (None::<&str>, 0., None::<f64>);
        let mut close = |sec: &mut Option<&'static str>, sum: &mut f64, total: &mut Option<f64>| {
            if let Some(s) = sec.take() { let a = sections.get(s).and_then(Value::as_f64).unwrap_or(0.); sections.insert(s.into(), num(a + total.unwrap_or(*sum))); }
            (*sum, *total) = (0., None);
        };
        for l in b {
            match (level(l), sec) {
                (1, _) => { close(&mut sec, &mut sum, &mut total); if !l.contains("->") { sec = Some(section_name(&label(l))); } }
                (2, Some(_)) => if let Some(v) = value(l) { if TOTAL.is_match(&label(l)) { total = Some(total.unwrap_or(0.) + v) } else { sum += v } },
                _ => {}
            }
        }
        close(&mut sec, &mut sum, &mut total);
    }
    (income, expenses, sections)
}
type Balances = Vec<(String, f64)>;
fn months(c: &Path) -> Result<(Vec<Value>, Balances), String> {
    let folder = |c: &Path| -> Result<Vec<PathBuf>, String> { let mut v: Vec<PathBuf> = fs::read_dir(c).map_err(|e| disk::problem(c, &e))?.flatten().map(|e| e.path()).collect(); v.sort(); Ok(v) };
    let (mut v, mut balances) = (vec![], Balances::new());
    for a in folder(&c.join("Monthly finances"))? {
        let Some(year) = a.file_name().and_then(|n| n.to_str()).filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())).map(String::from) else { continue };
        for f in folder(&a)?.into_iter().filter(|f| f.extension().is_some_and(|x| x == "md")) {
            let t = disk::text(&f)?;
            for m in t.split('\n').filter_map(|l| FUND.captures(l)) {
                let (k, n) = (without_accents(&m[1]), number(&m[2]).unwrap_or(0.));
                match balances.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += n, None => balances.push((k, n)) }
            }
            let Some(m) = f.file_stem().and_then(|n| n.to_str()?.strip_prefix("Money record - ")).and_then(|m| MONTHS.iter().position(|x| *x == m)) else { continue };
            let key = format!("{year}-{:02}", m + 1);
            if key.as_str() < SINCE { continue; }
            let (i, g, s) = parse_note(&t);
            v.push(json!({ "key": key, "ingresos": num(i), "gastos": num(g), "secciones": s }));
        }
    }
    v.sort_by(|a, b| field(a, "key").cmp(field(b, "key")));
    Ok((v, balances))
}
fn purchases(f: &Path) -> Result<Vec<Value>, String> {
    let j = disk::read(f)?.ok_or_else(|| disk::problem(f, &std::io::ErrorKind::NotFound.into()))?;
    Ok(list(if j.is_array() { &j } else { &j["compras"] }).iter().filter(|c| field(c, "mes") >= SINCE && c["tipo"] != "Débito" && c["moneda"] == "COP")
        .map(|c| json!({ "f": c["fecha"], "m": c["mes"], "c": c["comercio"], "k": c["categoria"], "v": choice(c["valor"].as_f64().or_else(|| c["valor"].as_str()?.parse().ok())), "b": c["banco"] })).collect())
}
/// December belongs to the previous year: the first installment was paid before the start.
fn installments(t: &str) -> Vec<Value> {
    t.split('\n').filter_map(|l| {
        let m = INSTALLMENT.captures(l)?;
        let month = crate::dates::MONTHS.iter().position(|x| *x == &m[3])? as i64 + 1;
        Some(json!({ "n": m[1].parse::<i64>().ok()?, "fecha": format!("{}-{month:02}-{:0>2}", if month == 12 { YEAR - 1 } else { YEAR }, &m[2]), "valor": choice(number(&m[4])), "pagada": l.contains('✅') }))
    }).collect()
}
fn funds(t: &str, balances: &Balances) -> Vec<Value> {
    t.split('\n').filter_map(|l| {
        let c: Vec<&str> = l.split('|').map(str::trim).collect();
        let (f, key) = (DATE.captures(c.get(4)?)?, c.get(5).copied().unwrap_or(""));
        let balance: f64 = balances.iter().filter(|(k, _)| k.contains(key)).map(|x| x.1).sum();
        Some(json!({ "nombre": c[1].trim_start_matches(|x: char| !x.is_alphabetic()), "monto": choice(number(c[2])), "fecha": format!("{}-{}-{}", &f[3], &f[2], &f[1]), "clave": key, "saldo": num(balance) }))
    }).collect()
}
fn owed_to_me(t: &str) -> Vec<Value> {
    let (mut r, mut p): (Vec<(String, f64, f64, Vec<String>)>, _) = (vec![], String::new());
    for l in t.split('\n') {
        if let Some(n) = l.strip_prefix("## ") { p = n.chars().filter(|c| c.is_alphabetic() || c.is_whitespace()).collect::<String>().trim().into(); continue; }
        let Some(m) = OWED_TO_ME.captures(l).filter(|_| !p.is_empty()) else { continue };
        let i = r.iter().position(|x| x.0 == p).unwrap_or_else(|| { r.push((p.clone(), 0., 0., vec![])); r.len() - 1 });
        let v = number(&m[2]).unwrap_or(0.);
        if l.contains('✅') { r[i].1 += v } else { r[i].2 += v; r[i].3.push(m[1].replacen("Cuota ", "", 1)); }
    }
    r.into_iter().filter(|x| x.2 != 0.).map(|(p, a, b, f)| json!({ "persona": p, "pagado": num(a), "pendiente": num(b), "faltan": f })).collect()
}

/// Anything that fails is noted in `errores` and the rest still shows. Without a configured folder there are no finances and no error.
pub fn read(folder: Option<&Path>, file: Option<&Path>) -> Value {
    let mut errors: Vec<String> = vec![];
    let mut o = json!({ "meses": [], "compras": [], "cuotas": [], "fondos": [], "meDeben": [] });
    let mut set = |k: &str, n: &str, r: Result<Vec<Value>, String>| match r { Ok(v) => o[k] = v.into(), Err(e) => errors.push(format!("{n}: {e}")) };
    if let Some(c) = folder {
        let (m, balances) = match months(c) { Ok((m, s)) => (Ok(m), s), Err(e) => (Err(e), vec![]) };
        set("meses", "Notas mensuales", m);
        let note = |n: &str| disk::text(&c.join(n));
        set("cuotas", "Debo", note("Debo.md").map(|t| installments(&t)));
        set("meDeben", "Me deben", note("Me deben.md").map(|t| owed_to_me(&t)));
        set("fondos", "Fondos", note("Fondos anuales.md").map(|t| funds(&t, &balances)));
    }
    if let Some(f) = file { set("compras", "Compras", purchases(f)); }
    o["errores"] = errors.into();
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_up_the_paycheck_and_respects_totals() {
        let t = "Pago nomina -> 2.000.000 ✅\n- Gastos esenciales\n    - Arriendo ⭐️ -> 900.000 ✅\n    - Luz -> 100.000\n- Ahorros\n    - Viaje -> 100.000\n    - Otro -> 50.000\n    - Total -> 200.000\n- Suelto -> 5\nTotal general -> 1.200.000\n---\nPago nomina -> 1.000.000\n- Gastos esenciales\n\t- Mercado -> 300.000\nTotal -> 300.000\n## Notas\nTotal -> 9\n## Detalle de compras\nPago nomina -> 7";
        let (i, g, s) = parse_note(t);
        assert_eq!((i, g, Value::Object(s)), (3e6, 1.5e6, json!({"Esenciales": 1300000, "Ahorros": 200000})));
    }
    #[test]
    fn installments_funds_and_debts() {
        assert_eq!(installments("- Cuota 1, 5 de diciembre -> 100.000 ✅\n- Cuota 2, 15 de enero -> 100.000\n- Otra"), [json!({"n": 1, "fecha": "2026-12-05", "valor": 100000, "pagada": true}), json!({"n": 2, "fecha": "2027-01-15", "valor": 100000, "pagada": false})]);
        let t = "| Fondo | Monto | Mes | Fecha | Clave |\n|---|---|---|---|---|\n| 🎓 Matrícula | 3.000.000 | 250.000 | 20/06/2027 | matricula |";
        assert_eq!(funds(t, &vec![("matricula uni".into(), 5e5), ("otro".into(), 1.)]), [json!({"nombre": "Matrícula", "monto": 3000000, "fecha": "2027-06-20", "clave": "matricula", "saldo": 500000})]);
        assert_eq!(owed_to_me("## 🧑 Sam\n- Cuota enero -> 50.000 ✅\n- Cuota febrero -> 50.000\n## Lu\n- Cuota 1 -> 10 ✅"), [json!({"persona": "Sam", "pagado": 50000, "pendiente": 50000, "faltan": ["febrero"]})]);
    }
    #[test]
    fn reports_what_is_missing_and_no_folder_is_not_an_error() {
        assert_eq!(read(None, None)["errores"], json!([]));
        let e = read(Some(Path::new("/does/not/exist")), Some(Path::new("/does/not/exist.json")));
        assert_eq!(list(&e["errores"]).len(), 5, "{e}");
    }
}

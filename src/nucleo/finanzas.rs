//! Las notas de finanzas en Markdown (una por mes, deudas y fondos) y las compras de los extractos. Solo se leen: aquí nunca se escribe.
use super::{disco, valor::*};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{fs, path::{Path, PathBuf}, sync::LazyLock};

const DESDE: &str = "2026-01";
const ANIO: i64 = 2027;
const MESES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
macro_rules! patron { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
patron!(NUMERO, r"(-?)\s*(\d[\d.]*)");
patron!(NIVEL, r"^([ \t]*)-\s+");
patron!(TOTAL, r"(?i)\btotal\b");
patron!(FONDO, r"-\s+Fondo\s+(.+?)\s*->(.*)✅");
patron!(CUOTA, r"-\s+Cuota (\d+), (\d+) de (\w+)\s*->(.*)");
patron!(ME_DEBEN, r"-\s+(Cuota .+?)\s*->(.*)");
patron!(FECHA, r"^(\d\d)/(\d\d)/(\d{4})$");

/// `-> 1.234.567 ✅` es 1234567.
fn numero(s: &str) -> Option<f64> {
    let m = NUMERO.captures(s)?;
    let n: f64 = m[2].replace('.', "").parse().ok()?;
    Some(if m[1].is_empty() { n } else { -n })
}
fn valor(l: &str) -> Option<f64> { numero(l.split_once("->")?.1) }
/// Qué tan adentro de la lista está un renglón; 0 si no es de la lista.
fn nivel(l: &str) -> usize { NIVEL.captures(l).map_or(0, |m| m[1].replace('\t', "    ").len() / 4 + 1) }
fn etiqueta(l: &str) -> String { NIVEL.replace(l, "").split("->").next().unwrap_or("").replace(['⭐', '\u{fe0f}', '✅'], "").trim().into() }
fn sin_tildes(s: &str) -> String { s.to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect() }
fn seccion(n: &str) -> &'static str {
    let n = n.to_lowercase();
    if n.contains("esencial") { "Esenciales" } else if n.starts_with("ahorro") { "Ahorros" } else if n.contains("cesant") || n.contains("aporte") { "Cesantías y aportes" } else if n.contains("tarjeta") { "Tarjetas" } else if n.contains("adicional") { "Adicionales" } else if n.starts_with("deb") { "Deudas" } else { "Otros" }
}

/// Lo que se escribe a mano cada quincena: la nómina, sus secciones y el total.
fn nota(t: &str) -> (f64, f64, Map<String, Value>) {
    let t = t.split("## Detalle de compras").next().unwrap_or("");
    let (mut ingresos, mut gastos, mut secciones) = (0., 0., Map::new());
    let mut bloques: Vec<Vec<&str>> = vec![vec![]];
    for l in t.split('\n') {
        if l.trim_end() == "---" || (l.starts_with("##") && l[2..].starts_with(char::is_whitespace)) { bloques.push(vec![]); }
        if let Some(b) = bloques.last_mut() { b.push(l); }
    }
    for b in &bloques {
        let sueltas: Vec<(String, f64)> = b.iter().filter(|l| l.contains("->") && !l.starts_with([' ', '\t', '-'])).map(|l| (etiqueta(l).to_lowercase(), valor(l).unwrap_or(0.))).collect();
        let entra: f64 = sueltas.iter().filter(|x| x.0.contains("pago nomina") || x.0.contains("pago de liquidaci")).map(|x| x.1).sum();
        if entra == 0. { continue; }
        ingresos += entra;
        gastos += sueltas.iter().find(|x| x.0 == "total general").or_else(|| sueltas.iter().rev().find(|x| x.0 == "total" || x.0 == "total gastado")).map_or(0., |x| x.1);
        // de cada sección vale su "Total"; si no lo tiene, la suma de sus renglones
        let (mut sec, mut suma, mut total) = (None::<&str>, 0., None::<f64>);
        let mut cerrar = |sec: &mut Option<&'static str>, suma: &mut f64, total: &mut Option<f64>| {
            if let Some(s) = sec.take() { let a = secciones.get(s).and_then(Value::as_f64).unwrap_or(0.); secciones.insert(s.into(), num(a + total.unwrap_or(*suma))); }
            (*suma, *total) = (0., None);
        };
        for l in b {
            match (nivel(l), sec) {
                (1, _) => { cerrar(&mut sec, &mut suma, &mut total); if !l.contains("->") { sec = Some(seccion(&etiqueta(l))); } }
                (2, Some(_)) => if let Some(v) = valor(l) { if TOTAL.is_match(&etiqueta(l)) { total = Some(total.unwrap_or(0.) + v) } else { suma += v } },
                _ => {}
            }
        }
        cerrar(&mut sec, &mut suma, &mut total);
    }
    (ingresos, gastos, secciones)
}
type Saldos = Vec<(String, f64)>;
fn meses(c: &Path) -> Result<(Vec<Value>, Saldos), String> {
    let carpeta = |c: &Path| -> Result<Vec<PathBuf>, String> { let mut v: Vec<PathBuf> = fs::read_dir(c).map_err(|e| disco::problema(c, &e))?.flatten().map(|e| e.path()).collect(); v.sort(); Ok(v) };
    let (mut v, mut saldos) = (vec![], Saldos::new());
    for a in carpeta(&c.join("Monthly finances"))? {
        let Some(anio) = a.file_name().and_then(|n| n.to_str()).filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())).map(String::from) else { continue };
        for f in carpeta(&a)?.into_iter().filter(|f| f.extension().is_some_and(|x| x == "md")) {
            let t = disco::texto(&f)?;
            for m in t.split('\n').filter_map(|l| FONDO.captures(l)) {
                let (k, n) = (sin_tildes(&m[1]), numero(&m[2]).unwrap_or(0.));
                match saldos.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += n, None => saldos.push((k, n)) }
            }
            let Some(m) = f.file_stem().and_then(|n| n.to_str()?.strip_prefix("Money record - ")).and_then(|m| MESES.iter().position(|x| *x == m)) else { continue };
            let key = format!("{anio}-{:02}", m + 1);
            if key.as_str() < DESDE { continue; }
            let (i, g, s) = nota(&t);
            v.push(json!({ "key": key, "ingresos": num(i), "gastos": num(g), "secciones": s }));
        }
    }
    v.sort_by(|a, b| de(a, "key").cmp(de(b, "key")));
    Ok((v, saldos))
}
fn compras(f: &Path) -> Result<Vec<Value>, String> {
    let j = disco::leer(f)?.ok_or_else(|| disco::problema(f, &std::io::ErrorKind::NotFound.into()))?;
    Ok(lista(if j.is_array() { &j } else { &j["compras"] }).iter().filter(|c| de(c, "mes") >= DESDE && c["tipo"] != "Débito" && c["moneda"] == "COP")
        .map(|c| json!({ "f": c["fecha"], "m": c["mes"], "c": c["comercio"], "k": c["categoria"], "v": opcion(c["valor"].as_f64().or_else(|| c["valor"].as_str()?.parse().ok())), "b": c["banco"] })).collect())
}
/// Diciembre es del año anterior: la primera cuota se pagó antes de empezar.
fn cuotas(t: &str) -> Vec<Value> {
    t.split('\n').filter_map(|l| {
        let m = CUOTA.captures(l)?;
        let mes = crate::fechas::MESES.iter().position(|x| *x == &m[3])? as i64 + 1;
        Some(json!({ "n": m[1].parse::<i64>().ok()?, "fecha": format!("{}-{mes:02}-{:0>2}", if mes == 12 { ANIO - 1 } else { ANIO }, &m[2]), "valor": opcion(numero(&m[4])), "pagada": l.contains('✅') }))
    }).collect()
}
fn fondos(t: &str, saldos: &Saldos) -> Vec<Value> {
    t.split('\n').filter_map(|l| {
        let c: Vec<&str> = l.split('|').map(str::trim).collect();
        let (f, clave) = (FECHA.captures(c.get(4)?)?, c.get(5).copied().unwrap_or(""));
        let saldo: f64 = saldos.iter().filter(|(k, _)| k.contains(clave)).map(|x| x.1).sum();
        Some(json!({ "nombre": c[1].trim_start_matches(|x: char| !x.is_alphabetic()), "monto": opcion(numero(c[2])), "fecha": format!("{}-{}-{}", &f[3], &f[2], &f[1]), "clave": clave, "saldo": num(saldo) }))
    }).collect()
}
fn me_deben(t: &str) -> Vec<Value> {
    let (mut r, mut p): (Vec<(String, f64, f64, Vec<String>)>, _) = (vec![], String::new());
    for l in t.split('\n') {
        if let Some(n) = l.strip_prefix("## ") { p = n.chars().filter(|c| c.is_alphabetic() || c.is_whitespace()).collect::<String>().trim().into(); continue; }
        let Some(m) = ME_DEBEN.captures(l).filter(|_| !p.is_empty()) else { continue };
        let i = r.iter().position(|x| x.0 == p).unwrap_or_else(|| { r.push((p.clone(), 0., 0., vec![])); r.len() - 1 });
        let v = numero(&m[2]).unwrap_or(0.);
        if l.contains('✅') { r[i].1 += v } else { r[i].2 += v; r[i].3.push(m[1].replacen("Cuota ", "", 1)); }
    }
    r.into_iter().filter(|x| x.2 != 0.).map(|(p, a, b, f)| json!({ "persona": p, "pagado": num(a), "pendiente": num(b), "faltan": f })).collect()
}

/// Lo que falle queda anotado en `errores` y lo demás sale igual. Sin carpeta configurada no hay finanzas ni error.
pub fn leer(carpeta: Option<&Path>, archivo: Option<&Path>) -> Value {
    let mut errores: Vec<String> = vec![];
    let mut o = json!({ "meses": [], "compras": [], "cuotas": [], "fondos": [], "meDeben": [] });
    let mut poner = |k: &str, n: &str, r: Result<Vec<Value>, String>| match r { Ok(v) => o[k] = v.into(), Err(e) => errores.push(format!("{n}: {e}")) };
    if let Some(c) = carpeta {
        let (m, saldos) = match meses(c) { Ok((m, s)) => (Ok(m), s), Err(e) => (Err(e), vec![]) };
        poner("meses", "Notas mensuales", m);
        let de = |n: &str| disco::texto(&c.join(n));
        poner("cuotas", "Debo", de("Debo.md").map(|t| cuotas(&t)));
        poner("meDeben", "Me deben", de("Me deben.md").map(|t| me_deben(&t)));
        poner("fondos", "Fondos", de("Fondos anuales.md").map(|t| fondos(&t, &saldos)));
    }
    if let Some(f) = archivo { poner("compras", "Compras", compras(f)); }
    o["errores"] = errores.into();
    o
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn suma_la_quincena_y_respeta_los_totales() {
        let t = "Pago nomina -> 2.000.000 ✅\n- Gastos esenciales\n    - Arriendo ⭐️ -> 900.000 ✅\n    - Luz -> 100.000\n- Ahorros\n    - Viaje -> 100.000\n    - Otro -> 50.000\n    - Total -> 200.000\n- Suelto -> 5\nTotal general -> 1.200.000\n---\nPago nomina -> 1.000.000\n- Gastos esenciales\n\t- Mercado -> 300.000\nTotal -> 300.000\n## Notas\nTotal -> 9\n## Detalle de compras\nPago nomina -> 7";
        let (i, g, s) = nota(t);
        assert_eq!((i, g, Value::Object(s)), (3e6, 1.5e6, json!({"Esenciales": 1300000, "Ahorros": 200000})));
    }
    #[test]
    fn cuotas_fondos_y_lo_que_deben() {
        assert_eq!(cuotas("- Cuota 1, 5 de diciembre -> 100.000 ✅\n- Cuota 2, 15 de enero -> 100.000\n- Otra"), [json!({"n": 1, "fecha": "2026-12-05", "valor": 100000, "pagada": true}), json!({"n": 2, "fecha": "2027-01-15", "valor": 100000, "pagada": false})]);
        let t = "| Fondo | Monto | Mes | Fecha | Clave |\n|---|---|---|---|---|\n| 🎓 Matrícula | 3.000.000 | 250.000 | 20/06/2027 | matricula |";
        assert_eq!(fondos(t, &vec![("matricula uni".into(), 5e5), ("otro".into(), 1.)]), [json!({"nombre": "Matrícula", "monto": 3000000, "fecha": "2027-06-20", "clave": "matricula", "saldo": 500000})]);
        assert_eq!(me_deben("## 🧑 Sam\n- Cuota enero -> 50.000 ✅\n- Cuota febrero -> 50.000\n## Lu\n- Cuota 1 -> 10 ✅"), [json!({"persona": "Sam", "pagado": 50000, "pendiente": 50000, "faltan": ["febrero"]})]);
    }
    #[test]
    fn lo_que_falta_se_avisa_y_sin_carpeta_no_hay_error() {
        assert_eq!(leer(None, None)["errores"], json!([]));
        let e = leer(Some(Path::new("/no/existe")), Some(Path::new("/no/existe.json")));
        assert_eq!(lista(&e["errores"]).len(), 5, "{e}");
    }
}

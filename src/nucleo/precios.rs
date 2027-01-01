//! Precios públicos: acciones y Bitcoin de Yahoo, el dólar y los fondos de datos.gov.co. Solo se envía el símbolo, nunca cantidades.
use super::{disco::Disco, hora, red, valor::*};
use crate::fechas;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const CADA: i64 = 300_000;
fn pedir(u: &str) -> Option<Value> { red::pedir(u, &[], 9).ok().filter(red::Respuesta::bien)?.json().ok() }
fn numero(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.as_str()?.parse().ok()) }
fn dia_utc(s: f64) -> String { fechas::iso((s / 86_400.).floor() as i64) }
fn serie(v: &[(String, f64)]) -> Value { v.iter().map(|(d, n)| json!([d, num(*n)])).collect() }

fn fondo(j: &Value) -> Option<Value> {
    let mut s: Vec<(String, f64)> = lista(j).iter().filter_map(|x| Some((de(x, "fecha_corte").get(..10)?.into(), numero(&x["valor_unidad_operaciones"]).filter(|n| *n > 0.)?))).collect();
    s.reverse();
    let (f, p) = s.last()?;
    Some(json!({ "precio": num(*p), "antes": opcion(s.iter().rev().nth(1).map(|x| x.1)), "fecha": f, "serie": serie(&s) }))
}
fn accion(simbolo: &str, j: &Value, hoy: &str) -> Option<Value> {
    let r = &j["chart"]["result"][0];
    let (q, m) = (lista(&r["indicators"]["quote"][0]["close"]), &r["meta"]);
    let s: Vec<(String, f64)> = lista(&r["timestamp"]).iter().zip(q).filter_map(|(t, v)| Some((dia_utc(t.as_f64()?), v.as_f64()?))).collect();
    let (precio, antes) = (m["regularMarketPrice"].as_f64()?, s.iter().rev().nth(1).map(|x| x.1));
    // Bitcoin cierra el día en hora de Londres: en la tarde ya trae la fecha de mañana y se cuenta como hoy
    let s: BTreeMap<String, f64> = s.into_iter().map(|(d, v)| (if d.as_str() > hoy { hoy.into() } else { d }, v)).collect();
    let mut o = json!({ "precio": num(precio), "antes": opcion(antes), "fecha": s.keys().last()?, "serie": serie(&s.into_iter().collect::<Vec<_>>()) });
    // el historial de la bolsa de Colombia viene congelado en Yahoo: el cambio del día sale del dato en vivo
    if simbolo.ends_with(".CL") {
        o["antes"] = opcion(m["regularMarketChangePercent"].as_f64().map(|c| precio / (1. + c / 100.)));
        if let Some(t) = m["regularMarketTime"].as_f64() { o["fecha"] = dia_utc(t).into(); }
    }
    Some(o)
}
fn leer(simbolo: &str, hoy: &str) -> Option<Value> {
    let Some(f) = simbolo.strip_prefix("FIC:") else { return accion(simbolo, &pedir(&format!("https://query1.finance.yahoo.com/v8/finance/chart/{}?range=6mo&interval=1d", red::codificar(simbolo)))?, hoy) };
    let (codigo, clase) = f.split_once(':').filter(|(a, b)| [a, b].iter().all(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_alphanumeric())))?;
    let q = red::consulta(&[("$select", "fecha_corte,valor_unidad_operaciones"), ("$where", &format!("codigo_negocio='{codigo}' AND tipo_participacion='{clase}'")), ("$order", "fecha_corte DESC"), ("$limit", "190")]);
    fondo(&pedir(&format!("https://www.datos.gov.co/resource/qhpu-8ixx.json?{q}"))?)
}
/// Se releen cada 5 minutos, salvo que se pidan solo los guardados. Lo que no llegue queda con el último precio.
pub fn precios(d: &Disco, simbolos: &[String], guardados: bool) -> Result<Value, String> {
    let mut c = d.leer("precios.json").ok().flatten().filter(|c| c["activos"].is_object()).unwrap_or_else(|| json!({ "t": 0, "trm": null, "activos": {} })); // si se daña, se baja de nuevo
    let ahora = hora::ahora();
    if guardados || (ahora - c["t"].as_i64().unwrap_or(0) < CADA && simbolos.iter().all(|s| c["activos"][s].is_object())) { return Ok(c); }
    let hoy = hora::dia(ahora);
    let (trm, nuevos) = std::thread::scope(|s| {
        let t = s.spawn(|| numero(&pedir("https://www.datos.gov.co/resource/32sa-8pi3.json?$order=vigenciadesde%20DESC&$limit=1")?[0]["valor"]));
        let v: Vec<_> = simbolos.iter().map(|x| (x, s.spawn(|| leer(x, &hoy)))).collect();
        (t.join().ok().flatten(), v.into_iter().filter_map(|(x, h)| Some((x.clone(), h.join().ok().flatten()?))).collect::<Map<_, _>>())
    });
    if trm.is_none() && nuevos.is_empty() { return Ok(c); }
    if let Some(t) = trm { c["trm"] = num(t); }
    for (k, v) in nuevos { c["activos"][&k] = v; }
    c["t"] = hora::ahora().into();
    d.guardar("precios.json", &c)?;
    Ok(c)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_una_accion_y_un_fondo() {
        let j = |m: Value| json!({"chart": {"result": [{"meta": m, "timestamp": [1798675200, 1798761600, 1798848000], "indicators": {"quote": [{"close": [10, null, 12]}]}}]}});
        let a = accion("X", &j(json!({"regularMarketPrice": 12})), "2026-12-31").unwrap();
        assert_eq!(a, json!({"precio": 12, "antes": 10, "fecha": "2026-12-31", "serie": [["2026-12-31", 12]]}), "lo de mañana se cuenta como hoy");
        let b = accion("X.CL", &j(json!({"regularMarketPrice": 11, "regularMarketChangePercent": 10, "regularMarketTime": 1798848000})), "2027-01-02").unwrap();
        assert_eq!((b["antes"].as_f64().map(|n| redondo(n, 6)), &b["fecha"]), (Some(10.), &json!("2027-01-02")));
        let f = fondo(&json!([{"fecha_corte": "2027-01-02T00:00:00.000", "valor_unidad_operaciones": "101.5"}, {"fecha_corte": "2027-01-01T00:00:00.000", "valor_unidad_operaciones": "100"}])).unwrap();
        assert_eq!(f, json!({"precio": 101.5, "antes": 100, "fecha": "2027-01-02", "serie": [["2027-01-01", 100], ["2027-01-02", 101.5]]}));
        assert!(accion("X", &json!({}), "").is_none() && fondo(&json!([])).is_none() && leer("FIC:1'; x:2", "").is_none());
    }
}

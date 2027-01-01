//! Public prices: stocks and Bitcoin from Yahoo, the dollar and funds from datos.gov.co. Only the symbol is sent, never amounts.
use super::{disk::Disk, clock, net, value::*};
use crate::dates;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const EVERY: i64 = 300_000;
fn request(u: &str) -> Option<Value> { net::request(u, &[], 9).ok().filter(net::Response::is_ok)?.json().ok() }
fn number(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.as_str()?.parse().ok()) }
fn utc_day(s: f64) -> String { dates::iso((s / 86_400.).floor() as i64) }
fn series(v: &[(String, f64)]) -> Value { v.iter().map(|(d, n)| json!([d, num(*n)])).collect() }

fn fund(j: &Value) -> Option<Value> {
    let mut s: Vec<(String, f64)> = list(j).iter().filter_map(|x| Some((field(x, "fecha_corte").get(..10)?.into(), number(&x["valor_unidad_operaciones"]).filter(|n| *n > 0.)?))).collect();
    s.reverse();
    let (f, p) = s.last()?;
    Some(json!({ "precio": num(*p), "antes": choice(s.iter().rev().nth(1).map(|x| x.1)), "fecha": f, "serie": series(&s) }))
}
fn stock(symbol: &str, j: &Value, today: &str) -> Option<Value> {
    let r = &j["chart"]["result"][0];
    let (q, m) = (list(&r["indicators"]["quote"][0]["close"]), &r["meta"]);
    let s: Vec<(String, f64)> = list(&r["timestamp"]).iter().zip(q).filter_map(|(t, v)| Some((utc_day(t.as_f64()?), v.as_f64()?))).collect();
    let (price, before) = (m["regularMarketPrice"].as_f64()?, s.iter().rev().nth(1).map(|x| x.1));
    // Bitcoin closes its day in London time: by the afternoon it already has tomorrow's date, and it counts as today
    let s: BTreeMap<String, f64> = s.into_iter().map(|(d, v)| (if d.as_str() > today { today.into() } else { d }, v)).collect();
    let mut o = json!({ "precio": num(price), "antes": choice(before), "fecha": s.keys().last()?, "serie": series(&s.into_iter().collect::<Vec<_>>()) });
    // the Colombian exchange's history is frozen on Yahoo: the day's change comes from the live figure
    if symbol.ends_with(".CL") {
        o["antes"] = choice(m["regularMarketChangePercent"].as_f64().map(|c| price / (1. + c / 100.)));
        if let Some(t) = m["regularMarketTime"].as_f64() { o["fecha"] = utc_day(t).into(); }
    }
    Some(o)
}
fn fetch(symbol: &str, today: &str) -> Option<Value> {
    let Some(f) = symbol.strip_prefix("FIC:") else { return stock(symbol, &request(&format!("https://query1.finance.yahoo.com/v8/finance/chart/{}?range=6mo&interval=1d", net::encode(symbol)))?, today) };
    let (code, class) = f.split_once(':').filter(|(a, b)| [a, b].iter().all(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_alphanumeric())))?;
    let q = net::query(&[("$select", "fecha_corte,valor_unidad_operaciones"), ("$where", &format!("codigo_negocio='{code}' AND tipo_participacion='{class}'")), ("$order", "fecha_corte DESC"), ("$limit", "190")]);
    fund(&request(&format!("https://www.datos.gov.co/resource/qhpu-8ixx.json?{q}"))?)
}
/// Refreshed every 5 minutes, unless only the stored ones are wanted. Whatever does not arrive keeps its last price.
pub fn prices(d: &Disk, symbols: &[String], cached_only: bool) -> Result<Value, String> {
    let mut c = d.read("precios.json").ok().flatten().filter(|c| c["activos"].is_object()).unwrap_or_else(|| json!({ "t": 0, "trm": null, "activos": {} })); // if it is damaged, it is downloaded again
    let now = clock::now();
    if cached_only || (now - c["t"].as_i64().unwrap_or(0) < EVERY && symbols.iter().all(|s| c["activos"][s].is_object())) { return Ok(c); }
    let today = clock::day(now);
    let (trm, new_ones) = std::thread::scope(|s| {
        let t = s.spawn(|| number(&request("https://www.datos.gov.co/resource/32sa-8pi3.json?$order=vigenciadesde%20DESC&$limit=1")?[0]["valor"]));
        let v: Vec<_> = symbols.iter().map(|x| (x, s.spawn(|| fetch(x, &today)))).collect();
        (t.join().ok().flatten(), v.into_iter().filter_map(|(x, h)| Some((x.clone(), h.join().ok().flatten()?))).collect::<Map<_, _>>())
    });
    if trm.is_none() && new_ones.is_empty() { return Ok(c); }
    if let Some(t) = trm { c["trm"] = num(t); }
    for (k, v) in new_ones { c["activos"][&k] = v; }
    c["t"] = clock::now().into();
    d.save("precios.json", &c)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_stock_and_a_fund() {
        let j = |m: Value| json!({"chart": {"result": [{"meta": m, "timestamp": [1798675200, 1798761600, 1798848000], "indicators": {"quote": [{"close": [10, null, 12]}]}}]}});
        let a = stock("X", &j(json!({"regularMarketPrice": 12})), "2026-12-31").unwrap();
        assert_eq!(a, json!({"precio": 12, "antes": 10, "fecha": "2026-12-31", "serie": [["2026-12-31", 12]]}), "tomorrow's date counts as today");
        let b = stock("X.CL", &j(json!({"regularMarketPrice": 11, "regularMarketChangePercent": 10, "regularMarketTime": 1798848000})), "2027-01-02").unwrap();
        assert_eq!((b["antes"].as_f64().map(|n| rounded(n, 6)), &b["fecha"]), (Some(10.), &json!("2027-01-02")));
        let f = fund(&json!([{"fecha_corte": "2027-01-02T00:00:00.000", "valor_unidad_operaciones": "101.5"}, {"fecha_corte": "2027-01-01T00:00:00.000", "valor_unidad_operaciones": "100"}])).unwrap();
        assert_eq!(f, json!({"precio": 101.5, "antes": 100, "fecha": "2027-01-02", "serie": [["2027-01-01", 100], ["2027-01-02", 101.5]]}));
        assert!(stock("X", &json!({}), "").is_none() && fund(&json!([])).is_none() && fetch("FIC:1'; x:2", "").is_none());
    }
}

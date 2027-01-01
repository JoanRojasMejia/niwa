//! Ayudas para tratar JSON igual que JavaScript: la app del iPhone lee y escribe los mismos archivos.
use serde_json::{Map, Value};

/// Un número sin decimales se guarda como entero: `5` y no `5.0`.
pub fn num(n: f64) -> Value {
    if !n.is_finite() { Value::Null } else if n.fract() == 0. && n.abs() < 9e15 { Value::from(n as i64) } else { Value::from(n) }
}
pub fn opcion(n: Option<f64>) -> Value { n.map_or(Value::Null, num) }
/// Redondea como `Math.round`: los medios siempre van hacia arriba.
pub fn redondo(n: f64, decimales: i32) -> f64 { let p = 10f64.powi(decimales); (n * p + 0.5).floor() / p }
pub fn de<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// Sin espacios a los lados y hasta `n` unidades UTF-16, que es como cuenta JavaScript.
pub fn texto(v: &Value, n: usize) -> String {
    let s = match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => compacto(v) };
    let mut van = 0;
    s.trim().chars().take_while(|c| { van += c.len_utf16(); van <= n }).collect()
}
pub fn verdad(v: &Value) -> bool { match v { Value::Null => false, Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.), Value::String(s) => !s.is_empty(), _ => true } }
/// Compara por contenido: `5` y `5.0` son lo mismo.
pub fn igual(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| igual(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| igual(v, w))),
        _ => a == b,
    }
}
pub fn limpio(v: &Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().filter(|_| n.is_f64()).map_or_else(|| v.clone(), num),
        Value::Array(a) => a.iter().map(limpio).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), limpio(v))).collect()),
        _ => v.clone(),
    }
}
pub fn compacto(v: &Value) -> String { limpio(v).to_string() }
/// Con un espacio de sangría, como lo escribía la app anterior.
pub fn con_sangria(v: &Value) -> Vec<u8> {
    let mut o = Vec::new();
    let mut s = serde_json::Serializer::with_formatter(&mut o, serde_json::ser::PrettyFormatter::with_indent(b" "));
    serde::Serialize::serialize(&limpio(v), &mut s).expect("un Value siempre se puede escribir");
    o
}
pub fn lista(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
pub fn objeto(v: impl IntoIterator<Item = (String, Value)>) -> Value { Value::Object(v.into_iter().collect::<Map<_, _>>()) }

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;
    #[test]
    fn los_numeros_se_escriben_y_comparan_como_en_javascript() {
        assert_eq!(compacto(&json!({"a": 5.0, "b": [1.5, 2.0], "c": null})), r#"{"a":5,"b":[1.5,2],"c":null}"#);
        assert!(igual(&json!({"a": 5, "b": 1}), &json!({"b": 1.0, "a": 5.0})) && !igual(&json!([1]), &json!([1, 2])));
        assert_eq!(String::from_utf8(con_sangria(&json!({"a": [1.0], "b": {}}))).unwrap(), "{\n \"a\": [\n  1\n ],\n \"b\": {}\n}");
        assert_eq!([redondo(2.5, 0), redondo(-2.5, 0), redondo(1.005, 1)], [3., -2., 1.]);
        assert_eq!([texto(&json!("  hola  "), 3), texto(&json!(null), 9), texto(&json!(7.0), 9), texto(&json!("a🌱b"), 2)], ["hol", "", "7", "a"]);
    }
}

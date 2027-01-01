//! Helpers to treat JSON just like JavaScript: the iPhone app reads and writes the same files.
use serde_json::{Map, Value};

/// A number without decimals is stored as an integer: `5`, not `5.0`.
pub fn num(n: f64) -> Value {
    if !n.is_finite() { Value::Null } else if n.fract() == 0. && n.abs() < 9e15 { Value::from(n as i64) } else { Value::from(n) }
}
pub fn choice(n: Option<f64>) -> Value { n.map_or(Value::Null, num) }
/// Rounds like `Math.round`: halves always go up.
pub fn rounded(n: f64, decimals: i32) -> f64 { let p = 10f64.powi(decimals); (n * p + 0.5).floor() / p }
pub fn field<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// Trimmed and up to `n` UTF-16 units, which is how JavaScript counts.
pub fn text(v: &Value, n: usize) -> String {
    let s = match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => compact(v) };
    let mut so_far = 0;
    s.trim().chars().take_while(|c| { so_far += c.len_utf16(); so_far <= n }).collect()
}
pub fn truthy(v: &Value) -> bool { match v { Value::Null => false, Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.), Value::String(s) => !s.is_empty(), _ => true } }
/// Compares by content: `5` and `5.0` are the same.
pub fn equals(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| equals(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| equals(v, w))),
        _ => a == b,
    }
}
pub fn trimmed(v: &Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().filter(|_| n.is_f64()).map_or_else(|| v.clone(), num),
        Value::Array(a) => a.iter().map(trimmed).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), trimmed(v))).collect()),
        _ => v.clone(),
    }
}
pub fn compact(v: &Value) -> String { trimmed(v).to_string() }
/// Indented with one space, as the previous app wrote it.
pub fn indented(v: &Value) -> Vec<u8> {
    let mut o = Vec::new();
    let mut s = serde_json::Serializer::with_formatter(&mut o, serde_json::ser::PrettyFormatter::with_indent(b" "));
    serde::Serialize::serialize(&trimmed(v), &mut s).expect("a Value can always be written");
    o
}
pub fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
pub fn object(v: impl IntoIterator<Item = (String, Value)>) -> Value { Value::Object(v.into_iter().collect::<Map<_, _>>()) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn numbers_are_written_and_compared_like_javascript() {
        assert_eq!(compact(&json!({"a": 5.0, "b": [1.5, 2.0], "c": null})), r#"{"a":5,"b":[1.5,2],"c":null}"#);
        assert!(equals(&json!({"a": 5, "b": 1}), &json!({"b": 1.0, "a": 5.0})) && !equals(&json!([1]), &json!([1, 2])));
        assert_eq!(String::from_utf8(indented(&json!({"a": [1.0], "b": {}}))).unwrap(), "{\n \"a\": [\n  1\n ],\n \"b\": {}\n}");
        assert_eq!([rounded(2.5, 0), rounded(-2.5, 0), rounded(1.005, 1)], [3., -2., 1.]);
        assert_eq!([text(&json!("  hola  "), 3), text(&json!(null), 9), text(&json!(7.0), 9), text(&json!("a🌱b"), 2)], ["hol", "", "7", "a"]);
    }
}

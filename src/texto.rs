//! Números escritos como en Colombia: punto para los miles y coma para los decimales.
pub fn numero(n: f64, decimales: usize) -> String {
    let s = format!("{:.*}", decimales, n.abs());
    let (e, d) = s.split_once('.').unwrap_or((&s, ""));
    let mut o = String::new();
    for (i, c) in e.chars().enumerate() { if i > 0 && (e.len() - i).is_multiple_of(3) { o.push('.'); } o.push(c); }
    let menos = if n < 0. && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" };
    if d.is_empty() { format!("{menos}{o}") } else { format!("{menos}{o},{d}") }
}
/// Hasta `max` decimales, sin ceros de sobra.
pub fn corto(n: f64, max: usize) -> String { let s = numero(n, max); if s.contains(',') { s.trim_end_matches('0').trim_end_matches(',').into() } else { s } }
pub fn pesos(n: f64) -> String { if n.round() < 0. { format!("-${}", numero(-n, 0)) } else { format!("${}", numero(n.abs(), 0)) } }
pub fn dolares(n: f64) -> String { format!("{}US${}", if n < 0. { "-" } else { "" }, numero(n.abs(), 2)) }
pub fn moneda(n: f64, m: &str) -> String { if m == "USD" { dolares(n) } else { pesos(n) } }
pub fn millones(n: f64) -> String { if n.abs() >= 1e6 { format!("${} M", numero(n / 1e6, 1)) } else { pesos(n) } }
pub fn por_ciento(n: f64) -> String { format!("{}%", corto(n.abs() * 100., 1)) }
pub fn horas(h: f64) -> String { let m = (h * 60.).round() as i64; if m % 60 == 0 { format!("{} h", m / 60) } else { format!("{} h {} min", m / 60, m % 60) } }
pub fn minutos(m: f64) -> String { if m >= 60. { horas(m / 60.) } else { format!("{} min", m.round()) } }
pub fn mayuscula(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect()) }
pub fn cuantos(n: usize, uno: &str, varios: &str) -> String { format!("{n} {}", if n == 1 { uno } else { varios }) }
/// Lee un número como se escribe en Colombia: `1.250,50`. También acepta `0.0025`.
pub fn leer_numero(s: &str) -> Option<f64> {
    let s: String = s.chars().filter(|c| !c.is_whitespace() && *c != '$').collect();
    let p: Vec<&str> = s.split('.').collect();
    let miles = p.len() > 1 && (1..=3).contains(&p[0].len()) && !s.starts_with('0') && p[1..].iter().all(|x| x.len() == 3) && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if !s.bytes().all(|b| b.is_ascii_digit() || b"-.,".contains(&b)) { return None; }
    if s.contains(',') { s.replace('.', "").replace(',', ".") } else if miles { s.replace('.', "") } else { s }.parse().ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn plata_y_numeros() {
        assert_eq!([pesos(26032785.4), pesos(-1500.), pesos(0.2), pesos(-0.2)], ["$26.032.785", "-$1.500", "$0", "$0"]);
        assert_eq!([dolares(7509.474), numero(999., 0), numero(1000., 0), corto(0.00250, 8), corto(140., 1)], ["US$7.509,47", "999", "1.000", "0,0025", "140"]);
        assert_eq!([por_ciento(-0.1144), horas(2.2834), minutos(116.), minutos(45.)], ["11,4%", "2 h 17 min", "1 h 56 min", "45 min"]);
        assert_eq!(["1.250,50", "$ 1.250", "0.0025", "0,5", "12.5", "1.234.567", "", "abc", "1,2,3", "inf"].map(leer_numero), [Some(1250.5), Some(1250.), Some(0.0025), Some(0.5), Some(12.5), Some(1234567.), None, None, None, None]);
        assert_eq!((mayuscula("ética"), mayuscula("")), ("Ética".into(), String::new()));
    }
}

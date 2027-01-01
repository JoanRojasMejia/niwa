//! Numbers as written in Colombia: a dot for thousands and a comma for decimals.
pub fn number(n: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, n.abs());
    let (e, d) = s.split_once('.').unwrap_or((&s, ""));
    let mut o = String::new();
    for (i, c) in e.chars().enumerate() { if i > 0 && (e.len() - i).is_multiple_of(3) { o.push('.'); } o.push(c); }
    let sign = if n < 0. && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" };
    if d.is_empty() { format!("{sign}{o}") } else { format!("{sign}{o},{d}") }
}
/// Up to `max` decimals, without trailing zeros.
pub fn short(n: f64, max: usize) -> String { let s = number(n, max); if s.contains(',') { s.trim_end_matches('0').trim_end_matches(',').into() } else { s } }
pub fn pesos(n: f64) -> String { if n.round() < 0. { format!("-${}", number(-n, 0)) } else { format!("${}", number(n.abs(), 0)) } }
pub fn dollars(n: f64) -> String { format!("{}US${}", if n < 0. { "-" } else { "" }, number(n.abs(), 2)) }
pub fn currency(n: f64, m: &str) -> String { if m == "USD" { dollars(n) } else { pesos(n) } }
pub fn millions(n: f64) -> String { if n.abs() >= 1e6 { format!("${} M", number(n / 1e6, 1)) } else { pesos(n) } }
pub fn percent(n: f64) -> String { format!("{}%", short(n.abs() * 100., 1)) }
pub fn hours(h: f64) -> String { let m = (h * 60.).round() as i64; if m % 60 == 0 { format!("{} h", m / 60) } else { format!("{} h {} min", m / 60, m % 60) } }
pub fn minutes(m: f64) -> String { if m >= 60. { hours(m / 60.) } else { format!("{} min", m.round()) } }
pub fn capitalize(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect()) }
pub fn count_of(n: usize, one: &str, several: &str) -> String { format!("{n} {}", if n == 1 { one } else { several }) }
/// Reads a number as written in Colombia: `1.250,50`. Also accepts `0.0025`.
pub fn parse_number(s: &str) -> Option<f64> {
    let s: String = s.chars().filter(|c| !c.is_whitespace() && *c != '$').collect();
    let p: Vec<&str> = s.split('.').collect();
    let thousands = p.len() > 1 && (1..=3).contains(&p[0].len()) && !s.starts_with('0') && p[1..].iter().all(|x| x.len() == 3) && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if !s.bytes().all(|b| b.is_ascii_digit() || b"-.,".contains(&b)) { return None; }
    if s.contains(',') { s.replace('.', "").replace(',', ".") } else if thousands { s.replace('.', "") } else { s }.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn money_and_numbers() {
        assert_eq!([pesos(26032785.4), pesos(-1500.), pesos(0.2), pesos(-0.2)], ["$26.032.785", "-$1.500", "$0", "$0"]);
        assert_eq!([dollars(7509.474), number(999., 0), number(1000., 0), short(0.00250, 8), short(140., 1)], ["US$7.509,47", "999", "1.000", "0,0025", "140"]);
        assert_eq!([percent(-0.1144), hours(2.2834), minutes(116.), minutes(45.)], ["11,4%", "2 h 17 min", "1 h 56 min", "45 min"]);
        assert_eq!(["1.250,50", "$ 1.250", "0.0025", "0,5", "12.5", "1.234.567", "", "abc", "1,2,3", "inf"].map(parse_number), [Some(1250.5), Some(1250.), Some(0.0025), Some(0.5), Some(12.5), Some(1234567.), None, None, None, None]);
        assert_eq!((capitalize("ética"), capitalize("")), ("Ética".into(), String::new()));
    }
}

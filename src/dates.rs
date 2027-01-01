//! Dates without libraries: a day is how many have passed since January 1, 1970.
pub type Day = i64;
pub const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const WEEKDAYS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
pub const MONDAY_FIRST: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];

pub fn from_parts(a: i64, m: i64, d: i64) -> Day {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let (year, day) = (a - era * 400, (153 * ((m + 9) % 12) + 2) / 5 + d - 1);
    era * 146_097 + year * 365 + year / 4 - year / 100 + day - 719_468
}
pub fn parts(x: Day) -> (i64, i64, i64) {
    let z = x + 719_468;
    let era = z.div_euclid(146_097);
    let e = z - era * 146_097;
    let year = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
    let d = e - (365 * year + year / 4 - year / 100);
    let m = (5 * d + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (year + era * 400 + i64::from(month <= 2), month, d - (153 * m + 2) / 5 + 1)
}
/// Reads `YYYY-MM-DD` (or a date with a time); `None` if it makes no sense.
pub fn parse(s: &str) -> Option<Day> {
    let mut p = s.get(..10)?.split('-').map(|x| x.parse::<i64>().ok());
    let (a, m, d) = (p.next()??, p.next()??, p.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| from_parts(a, m, d))
}
pub fn iso(x: Day) -> String { let (a, m, d) = parts(x); format!("{a:04}-{m:02}-{d:02}") }
/// 0 is Sunday.
pub fn weekday(x: Day) -> usize { (x + 4).rem_euclid(7) as usize }
pub fn monday_of(x: Day) -> Day { x - (weekday(x) as i64 + 6) % 7 }
pub fn short(s: &str) -> String { parse(s).map_or_else(String::new, |x| { let (_, m, d) = parts(x); format!("{d} de {}", MONTHS[m as usize - 1]) }) }
/// From `YYYY-MM` to the month's name.
pub fn month(k: &str) -> &'static str { k.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().unwrap_or("") }
pub fn shift_month(k: &str, n: i64) -> String {
    let (a, m) = (k.get(..4).and_then(|x| x.parse::<i64>().ok()).unwrap_or(2027), k.get(5..7).and_then(|x| x.parse::<i64>().ok()).unwrap_or(1));
    let t = a * 12 + m - 1 + n;
    format!("{:04}-{:02}", t.div_euclid(12), t.rem_euclid(12) + 1)
}
pub fn when(s: &str, today: Day) -> String {
    match parse(s).map(|x| x - today) {
        None => String::new(),
        Some(0) => "hoy".into(),
        Some(1) => "mañana".into(),
        Some(-1) => "hace 1 día".into(),
        Some(n) if n < 0 => format!("hace {} días", -n),
        Some(n) => format!("en {n} días"),
    }
}
/// Understands a typed date: `15/3`, `15/03/2027` or `15 de marzo`. Without a year, it is the next one.
pub fn typed(s: &str, today: Day) -> Option<Day> {
    let s = s.trim().to_lowercase().replace(" de ", " ");
    if s.len() == 10 && s.as_bytes()[4] == b'-' { return parse(&s); }
    let p: Vec<&str> = s.split(|c: char| "/- .".contains(c)).filter(|x| !x.is_empty()).collect();
    let (d, a) = (p.first()?.parse::<i64>().ok()?, match p.get(2) { Some(a) => Some(a.parse::<i64>().ok().filter(|a| (2000..2100).contains(a))?), None => None });
    let m = p.get(1)?;
    let m = m.parse::<i64>().ok().or_else(|| (m.chars().count() >= 3).then(|| MONTHS.iter().position(|x| x.starts_with(m))?.try_into().ok()).flatten().map(|m: i64| m + 1))?;
    let make = |a| parse(&format!("{a:04}-{m:02}-{d:02}")).filter(|x| parts(*x) == (a, m, d));
    if p.len() > 3 { return None; }
    match a { Some(a) => make(a), None => { let a = parts(today).0; make(a).filter(|x| *x >= today).or_else(|| make(a + 1)) } }
}
/// From minutes since midnight to `9:20 a. m.`
pub fn time(min: i64) -> String {
    let (h, m) = (min / 60, min % 60);
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}{}\u{a0}{}", if m > 0 { format!(":{m:02}") } else { String::new() }, if min < 720 { "a.\u{a0}m." } else { "p.\u{a0}m." }) // with non-breaking spaces
}
/// The local time right now, with decimals.
pub fn now() -> f32 {
    // SAFETY: both functions only write to the variables they are given.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut p: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut p);
        p.tm_hour as f32 + p.tm_min as f32 / 60.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trips_for_over_a_century() {
        for x in -20_000..40_000 { let (a, m, d) = parts(x); assert_eq!(from_parts(a, m, d), x); }
        assert_eq!(iso(0), "1970-01-01");
        assert_eq!(parse("2028-02-29").map(|x| iso(x + 1)).as_deref(), Some("2028-03-01"));
        assert_eq!((parse("nada"), parse("2027-13-01")), (None, None));
    }
    #[test]
    fn first_of_january_2027_is_a_friday() {
        let x = parse("2027-01-01").unwrap();
        assert_eq!(WEEKDAYS[weekday(x)], "viernes");
        assert_eq!(iso(monday_of(x)), "2026-12-28");
    }
    #[test]
    fn typed_dates() {
        let h = parse("2027-03-10").unwrap();
        for (s, f) in [("15/3", "2027-03-15"), ("1/3", "2028-03-01"), ("15/03/2029", "2029-03-15"), (" 7 de Abril ", "2027-04-07"), ("7 abr", "2027-04-07"), ("2027-05-01", "2027-05-01")] { assert_eq!(typed(s, h).map(iso).as_deref(), Some(f), "{s}"); }
        for s in ["", "31/2", "hola", "15", "15/13", "1/2/3", "15/3/2027/1", "5 m"] { assert_eq!(typed(s, h), None, "{s}"); }
    }
    #[test]
    fn texts() {
        let h = parse("2027-01-01").unwrap();
        assert_eq!([when("2027-01-02", h), when("2026-12-30", h), when("2027-01-20", h)], ["mañana", "hace 2 días", "en 19 días"]);
        assert_eq!([time(560), time(0), time(720), time(1110)].map(|h| h.replace('\u{a0}', " ")), ["9:20 a. m.", "12 a. m.", "12 p. m.", "6:30 p. m."]);
        assert_eq!([shift_month("2027-01", -1), shift_month("2027-12", 1)], ["2026-12", "2028-01"]);
    }
}

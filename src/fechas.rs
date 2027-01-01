//! Fechas sin librerías: un día es cuántos han pasado desde el 1 de enero de 1970.
pub type Dia = i64;
pub const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const SEMANA: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
pub const LUNES_PRIMERO: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];

pub fn de_partes(a: i64, m: i64, d: i64) -> Dia {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let (ano, dia) = (a - era * 400, (153 * ((m + 9) % 12) + 2) / 5 + d - 1);
    era * 146_097 + ano * 365 + ano / 4 - ano / 100 + dia - 719_468
}
pub fn partes(x: Dia) -> (i64, i64, i64) {
    let z = x + 719_468;
    let era = z.div_euclid(146_097);
    let e = z - era * 146_097;
    let ano = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
    let d = e - (365 * ano + ano / 4 - ano / 100);
    let m = (5 * d + 2) / 153;
    let mes = if m < 10 { m + 3 } else { m - 9 };
    (ano + era * 400 + i64::from(mes <= 2), mes, d - (153 * m + 2) / 5 + 1)
}
/// Lee `AAAA-MM-DD` (o una fecha con hora); si no se entiende, `None`.
pub fn leer(s: &str) -> Option<Dia> {
    let mut p = s.get(..10)?.split('-').map(|x| x.parse::<i64>().ok());
    let (a, m, d) = (p.next()??, p.next()??, p.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| de_partes(a, m, d))
}
pub fn iso(x: Dia) -> String { let (a, m, d) = partes(x); format!("{a:04}-{m:02}-{d:02}") }
/// 0 es domingo.
pub fn dia_semana(x: Dia) -> usize { (x + 4).rem_euclid(7) as usize }
pub fn lunes_de(x: Dia) -> Dia { x - (dia_semana(x) as i64 + 6) % 7 }
pub fn corta(s: &str) -> String { leer(s).map_or_else(String::new, |x| { let (_, m, d) = partes(x); format!("{d} de {}", MESES[m as usize - 1]) }) }
/// De `AAAA-MM` al nombre del mes.
pub fn mes(k: &str) -> &'static str { k.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| MESES.get(m.wrapping_sub(1))).copied().unwrap_or("") }
pub fn mover_mes(k: &str, n: i64) -> String {
    let (a, m) = (k.get(..4).and_then(|x| x.parse::<i64>().ok()).unwrap_or(2027), k.get(5..7).and_then(|x| x.parse::<i64>().ok()).unwrap_or(1));
    let t = a * 12 + m - 1 + n;
    format!("{:04}-{:02}", t.div_euclid(12), t.rem_euclid(12) + 1)
}
pub fn cuando(s: &str, hoy: Dia) -> String {
    match leer(s).map(|x| x - hoy) {
        None => String::new(),
        Some(0) => "hoy".into(),
        Some(1) => "mañana".into(),
        Some(-1) => "hace 1 día".into(),
        Some(n) if n < 0 => format!("hace {} días", -n),
        Some(n) => format!("en {n} días"),
    }
}
/// Entiende una fecha escrita a mano: `15/3`, `15/03/2027` o `15 de marzo`. Sin año, es la próxima.
pub fn escrita(s: &str, hoy: Dia) -> Option<Dia> {
    let s = s.trim().to_lowercase().replace(" de ", " ");
    if s.len() == 10 && s.as_bytes()[4] == b'-' { return leer(&s); }
    let p: Vec<&str> = s.split(|c: char| "/- .".contains(c)).filter(|x| !x.is_empty()).collect();
    let (d, a) = (p.first()?.parse::<i64>().ok()?, match p.get(2) { Some(a) => Some(a.parse::<i64>().ok().filter(|a| (2000..2100).contains(a))?), None => None });
    let m = p.get(1)?;
    let m = m.parse::<i64>().ok().or_else(|| (m.chars().count() >= 3).then(|| MESES.iter().position(|x| x.starts_with(m))?.try_into().ok()).flatten().map(|m: i64| m + 1))?;
    let de = |a| leer(&format!("{a:04}-{m:02}-{d:02}")).filter(|x| partes(*x) == (a, m, d));
    if p.len() > 3 { return None; }
    match a { Some(a) => de(a), None => { let a = partes(hoy).0; de(a).filter(|x| *x >= hoy).or_else(|| de(a + 1)) } }
}
/// De minutos desde la medianoche a `9:20 a. m.`
pub fn hora(min: i64) -> String {
    let (h, m) = (min / 60, min % 60);
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}{}\u{a0}{}", if m > 0 { format!(":{m:02}") } else { String::new() }, if min < 720 { "a.\u{a0}m." } else { "p.\u{a0}m." }) // con espacios que no se parten
}
/// La hora local de este momento, con decimales.
pub fn ahora() -> f32 {
    // SAFETY: las dos funciones solo escriben en las variables que reciben.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut p: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut p);
        p.tm_hour as f32 + p.tm_min as f32 / 60.
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn va_y_vuelve_por_mas_de_un_siglo() {
        for x in -20_000..40_000 { let (a, m, d) = partes(x); assert_eq!(de_partes(a, m, d), x); }
        assert_eq!(iso(0), "1970-01-01");
        assert_eq!(leer("2028-02-29").map(|x| iso(x + 1)).as_deref(), Some("2028-03-01"));
        assert_eq!((leer("nada"), leer("2027-13-01")), (None, None));
    }
    #[test]
    fn el_primero_de_enero_de_2027_es_viernes() {
        let x = leer("2027-01-01").unwrap();
        assert_eq!(SEMANA[dia_semana(x)], "viernes");
        assert_eq!(iso(lunes_de(x)), "2026-12-28");
    }
    #[test]
    fn fechas_escritas_a_mano() {
        let h = leer("2027-03-10").unwrap();
        for (s, f) in [("15/3", "2027-03-15"), ("1/3", "2028-03-01"), ("15/03/2029", "2029-03-15"), (" 7 de Abril ", "2027-04-07"), ("7 abr", "2027-04-07"), ("2027-05-01", "2027-05-01")] { assert_eq!(escrita(s, h).map(iso).as_deref(), Some(f), "{s}"); }
        for s in ["", "31/2", "hola", "15", "15/13", "1/2/3", "15/3/2027/1", "5 m"] { assert_eq!(escrita(s, h), None, "{s}"); }
    }
    #[test]
    fn textos() {
        let h = leer("2027-01-01").unwrap();
        assert_eq!([cuando("2027-01-02", h), cuando("2026-12-30", h), cuando("2027-01-20", h)], ["mañana", "hace 2 días", "en 19 días"]);
        assert_eq!([hora(560), hora(0), hora(720), hora(1110)].map(|h| h.replace('\u{a0}', " ")), ["9:20 a. m.", "12 a. m.", "12 p. m.", "6:30 p. m."]);
        assert_eq!([mover_mes("2027-01", -1), mover_mes("2027-12", 1)], ["2026-12", "2028-01"]);
    }
}

//! Google Calendar por su dirección secreta, en formato iCalendar: eventos sueltos, de varios días y repetidos.
use super::{hora, red::{self, Llave}, valor::*};
use crate::fechas::{self, Dia};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, sync::LazyLock};

const DIAS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
const DIA_MS: i64 = 86_400_000;
/// El día y el minuto en la zona del evento. Sin minuto, dura todo el día.
#[derive(Clone, Debug)]
struct Cuando { f: Dia, min: Option<i64>, tz: Option<String> }
impl Cuando {
    fn leer(v: &str, tz: Option<&String>) -> Option<Self> {
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)\d\d(Z)?)?$").unwrap());
        let m = R.captures(v)?;
        let n = |i: usize| m.get(i).and_then(|x| x.as_str().parse::<i64>().ok());
        Some(Self { f: fechas::de_partes(n(1)?, n(2)?, n(3)?), min: n(4).zip(n(5)).map(|(h, m)| h * 60 + m), tz: if m.get(6).is_some() { Some("UTC".into()) } else { tz.cloned() } })
    }
    fn instante(&self) -> i64 { hora::en(self.f, self.min.unwrap_or(0), self.tz.as_deref().filter(|_| self.min.is_some())) }
}
#[derive(Default)]
struct Evento { uid: String, ini: Option<Cuando>, fin: Option<Cuando>, titulo: String, lugar: String, cancelado: bool, rec: Option<Cuando>, regla: Option<HashMap<String, String>>, fuera: Vec<Cuando>, rechazo: Vec<String> }

fn sin_barras(s: &str) -> String {
    let (mut o, mut c) = (String::new(), s.chars().peekable());
    while let Some(x) = c.next() {
        match (x, c.peek()) { ('\\', Some('n' | 'N')) => { c.next(); o.push(' ') } ('\\', Some(&y @ (',' | ';' | '\\'))) => { c.next(); o.push(y) } _ => o.push(x) }
    }
    o.trim().into()
}
fn eventos(ics: &str) -> Vec<Evento> {
    static RENGLON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^([A-Z-]+)((?:;[^=;:]+=(?:"[^"]*"|[^;:]*))*):(.*)$"#).unwrap());
    static PARTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#";([^=]+)=("[^"]*"|[^;:]*)"#).unwrap());
    let (mut v, mut e, mut dentro) = (vec![], None::<Evento>, 0);
    // los renglones largos vienen partidos y siguen con un espacio
    for l in ics.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "").lines() {
        if l == "BEGIN:VEVENT" { e = Some(Evento::default()); dentro = 0; continue; }
        let Some(x) = e.as_mut() else { continue };
        if l == "END:VEVENT" { v.extend(e.take().filter(|x| x.ini.is_some())); continue; }
        if l.starts_with("BEGIN:") { dentro += 1; continue; }
        if l.starts_with("END:") { dentro -= 1; continue; }
        let Some(m) = (dentro == 0).then(|| RENGLON.captures(l)).flatten() else { continue };
        let par: HashMap<&str, String> = PARTE.captures_iter(m.get(2).map_or("", |x| x.as_str())).map(|c| (c.get(1).map_or("", |x| x.as_str()), c[2].replace('"', ""))).collect();
        let (val, tz) = (&m[3], par.get("TZID"));
        match &m[1] {
            "DTSTART" => x.ini = Cuando::leer(val, tz), "DTEND" => x.fin = Cuando::leer(val, tz), "SUMMARY" => x.titulo = sin_barras(val), "LOCATION" => x.lugar = sin_barras(val),
            "UID" => x.uid = val.into(), "STATUS" => x.cancelado = val == "CANCELLED", "RECURRENCE-ID" => x.rec = Cuando::leer(val, tz),
            "RRULE" => x.regla = Some(val.split(';').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect()),
            "EXDATE" => x.fuera.extend(val.split(',').filter_map(|f| Cuando::leer(f, tz))),
            "ATTENDEE" if par.get("PARTSTAT").is_some_and(|p| p == "DECLINED") => x.rechazo.push(val.to_lowercase()),
            _ => {}
        }
    }
    v
}

/// Lo que pasa entre dos días, con las repeticiones ya desplegadas.
pub fn leer_ics(ics: &str, desde: Dia, hasta: Dia) -> Vec<Value> {
    let evs = eventos(ics);
    let yo: Option<String> = ics.lines().find_map(|l| l.strip_prefix("X-WR-CALNAME:")).filter(|n| n.contains('@')).map(|n| n.chars().filter(|c| c.is_ascii_alphanumeric() || "_.@+-".contains(*c)).collect::<String>().to_lowercase());
    let cambiadas: HashSet<(&str, i64)> = evs.iter().filter_map(|x| Some((x.uid.as_str(), x.rec.as_ref()?.instante()))).collect();
    let mut sale: Vec<(Dia, i64, Value)> = vec![];
    let mut poner = |x: &Evento, ini: &Cuando| {
        if x.cancelado || yo.as_ref().is_some_and(|y| x.rechazo.iter().any(|a| a.ends_with(y.as_str()))) { return; }
        let (t0, todo) = (ini.instante(), ini.min.is_none());
        let dur = match (&x.fin, &x.ini) { (Some(b), Some(a)) => b.instante() - a.instante(), _ => 0 };
        let ((f, a), (_, b)) = (hora::local(t0), hora::local(t0 + dur));
        // el final no se incluye: un evento de todo el día termina el día anterior
        let h = if !todo { hora::local(t0 + (dur - 1).max(0)).0 } else if x.fin.is_some() { hora::local(t0 + dur + 3_600_000).0 - 1 } else { f };
        if h < desde || f > hasta { return; }
        let mut o = json!({ "fecha": fechas::iso(f) });
        if h > f { o["hasta"] = fechas::iso(h).into(); }
        o["titulo"] = if x.titulo.is_empty() { "Ocupado" } else { &x.titulo }.into();
        if !todo { o["ini"] = a.into(); o["fin"] = b.into(); }
        if !x.lugar.is_empty() { o["lugar"] = x.lugar.clone().into(); }
        sale.push((f, if todo { -1 } else { a }, o));
    };
    for x in &evs {
        let Some(ini) = &x.ini else { continue };
        let Some(r) = &x.regla else { poner(x, ini); continue };
        let numero = |k: &str| r.get(k).and_then(|n| n.parse::<i64>().ok()).filter(|n| *n > 0);
        let numeros = |k: &str| r.get(k).map(|v| v.split(',').filter_map(|n| n.parse::<i64>().ok()).collect::<Vec<_>>());
        let c = numero("INTERVAL").unwrap_or(1);
        // `2MO` es el segundo lunes y `-1FR` el último viernes
        let por: Option<Vec<(i64, usize)>> = r.get("BYDAY").map(|v| v.split(',').filter_map(|d| { let (n, d) = d.split_at_checked(d.len().checked_sub(2)?)?; Some((n.parse().unwrap_or(0), DIAS.iter().position(|x| *x == d)?)) }).collect());
        let (dm, meses) = (numeros("BYMONTHDAY"), numeros("BYMONTH"));
        let fuera: HashSet<i64> = x.fuera.iter().map(Cuando::instante).collect();
        let ((a0, m0, d0), lun) = (fechas::partes(ini.f), fechas::lunes_de(ini.f));
        let tope = r.get("UNTIL").and_then(|u| Cuando::leer(u, None)).map_or(i64::MAX, |l| l.instante() + if l.min.is_none() { DIA_MS - 1 } else { 0 });
        let (mut van, max) = (0, numero("COUNT").unwrap_or(i64::MAX));
        for f in ini.f..=hasta.min(ini.f + 20_000) {
            if van >= max { break; }
            let ((a, m, d), s) = (fechas::partes(f), fechas::dia_semana(f));
            let ult = fechas::partes(fechas::de_partes(if m == 12 { a + 1 } else { a }, m % 12 + 1, 1) - 1).2;
            let semana = |si: bool| por.as_ref().map_or(si, |p| p.iter().any(|q| q.1 == s));
            let en_mes = || match (&dm, &por) {
                (Some(v), _) => v.iter().any(|n| if *n > 0 { *n == d } else { ult + 1 + n == d }),
                (_, Some(p)) => p.iter().any(|&(n, q)| q == s && (n == 0 || if n > 0 { (d + 6) / 7 == n } else { (ult - d + 7) / 7 == -n })),
                _ => d == d0,
            };
            let si = meses.as_ref().is_none_or(|v| v.contains(&m)) && match r.get("FREQ").map_or("", String::as_str) {
                "DAILY" => (f - ini.f) % c == 0 && semana(true),
                "WEEKLY" => (f - lun) / 7 % c == 0 && semana(s == fechas::dia_semana(ini.f)),
                "MONTHLY" => ((a - a0) * 12 + m - m0) % c == 0 && en_mes(),
                "YEARLY" => (a - a0) % c == 0 && (meses.is_some() || m == m0) && en_mes(),
                _ => false,
            };
            if !si { continue; }
            let o = Cuando { f, ..ini.clone() };
            let t = o.instante();
            if t > tope { break; }
            van += 1;
            if !fuera.contains(&t) && !cambiadas.contains(&(x.uid.as_str(), t)) { poner(x, &o); }
        }
    }
    sale.sort_by_key(|x| (x.0, x.1));
    sale.into_iter().map(|x| x.2).collect()
}
pub fn leer(k: &Llave, desde: Dia, hasta: Dia) -> Result<Value, String> {
    // solo se acepta la dirección de Google, para no mandar nada a otro lado
    if !(k.clave.starts_with("https://calendar.google.com/calendar/ical/") && k.clave.ends_with(".ics") && !k.clave.contains(char::is_whitespace)) { return Err("la dirección guardada no es la secreta de Google Calendar".into()); }
    let r = red::pedir(&k.clave, &[], 9)?;
    if !r.bien() { return Err(if r.estado == 404 { "la dirección secreta ya no sirve".into() } else { format!("respondió {}", r.estado) }); }
    let t = r.texto()?;
    if !t.starts_with("BEGIN:VCALENDAR") { return Err("no llegó un calendario".into()); }
    Ok(objeto([("eventos".into(), leer_ics(&t, desde, hasta).into())]))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn de(cuerpo: &str) -> Vec<Value> {
        let t = format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:alex@ejemplo.com\r\n{}\r\nEND:VCALENDAR", cuerpo.trim().lines().map(str::trim_start).collect::<Vec<_>>().join("\r\n"));
        leer_ics(&t, fechas::leer("2027-01-01").unwrap(), fechas::leer("2027-12-31").unwrap())
    }
    fn dias(v: &[Value]) -> Vec<&str> { v.iter().map(|e| e["fecha"].as_str().unwrap()).collect() }
    #[test]
    fn todo_el_dia_y_varios_dias() {
        let v = de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270310\nDTEND;VALUE=DATE:20270313\nSUMMARY:Viaje\\, por fin\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20270301\nDTEND;VALUE=DATE:20270302\nEND:VEVENT");
        assert_eq!(v, [json!({"fecha": "2027-03-01", "titulo": "Ocupado"}), json!({"fecha": "2027-03-10", "hasta": "2027-03-12", "titulo": "Viaje, por fin"})]);
    }
    #[test]
    fn cada_semana_con_dias_quitados_y_uno_movido() {
        let v = de("BEGIN:VEVENT\nUID:a\nDTSTART;TZID=America/Bogota:20270104T180000\nDTEND;TZID=America/Bogota:20270104T200000\nRRULE:FREQ=WEEKLY;UNTIL=20270204T235959Z;BYDAY=MO,WE\nEXDATE;TZID=America/Bogota:20270111T180000\nSUMMARY:Clase\nEND:VEVENT
            BEGIN:VEVENT\nUID:a\nRECURRENCE-ID;TZID=America/Bogota:20270113T180000\nDTSTART;TZID=America/Bogota:20270114T180000\nDTEND;TZID=America/Bogota:20270114T200000\nSUMMARY:Clase\nEND:VEVENT");
        assert_eq!(dias(&v), ["2027-01-04", "2027-01-06", "2027-01-14", "2027-01-18", "2027-01-20", "2027-01-25", "2027-01-27", "2027-02-01", "2027-02-03"]);
    }
    #[test]
    fn cada_mes_y_cada_año() {
        assert_eq!(dias(&de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270129\nRRULE:FREQ=MONTHLY;BYDAY=-1FR;COUNT=3\nEND:VEVENT")), ["2027-01-29", "2027-02-26", "2027-03-26"]);
        assert_eq!(dias(&de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20200229\nRRULE:FREQ=MONTHLY;INTERVAL=6;BYMONTHDAY=-1\nEND:VEVENT")), ["2027-02-28", "2027-08-31"]);
        assert_eq!(dias(&de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:19990507\nRRULE:FREQ=YEARLY\nEND:VEVENT")), ["2027-05-07"]);
        assert_eq!(dias(&de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nRRULE:FREQ=DAILY;INTERVAL=10;COUNT=3\nEND:VEVENT")), ["2027-01-01", "2027-01-11", "2027-01-21"]);
    }
    #[test]
    fn no_salen_los_cancelados_ni_los_rechazados_y_las_alarmas_no_confunden() {
        let v = de("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nSTATUS:CANCELLED\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nATTENDEE;CN=\"a:b\";PARTSTAT=DECLINED:mailto:alex@ejemplo.com\nEND:VEVENT
            BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270102\nSUMMARY:Sí\nBEGIN:VALARM\nSUMMARY:No\nEND:VALARM\nEND:VEVENT");
        assert_eq!(v, [json!({"fecha": "2027-01-02", "titulo": "Sí"})]);
    }
}

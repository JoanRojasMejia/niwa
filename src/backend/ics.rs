//! Google Calendar through its secret address, in iCalendar format: single, multi-day and recurring events.
use super::{clock, net::{self, Secret}, value::*};
use crate::dates::{self, Day};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, sync::LazyLock};

const DAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
const DAY_MS: i64 = 86_400_000;
/// The day and minute in the event's zone. Without a minute, it lasts all day.
#[derive(Clone, Debug)]
struct When { f: Day, min: Option<i64>, tz: Option<String> }
impl When {
    fn read(v: &str, tz: Option<&String>) -> Option<Self> {
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)\d\d(Z)?)?$").unwrap());
        let m = R.captures(v)?;
        let n = |i: usize| m.get(i).and_then(|x| x.as_str().parse::<i64>().ok());
        Some(Self { f: dates::from_parts(n(1)?, n(2)?, n(3)?), min: n(4).zip(n(5)).map(|(h, m)| h * 60 + m), tz: if m.get(6).is_some() { Some("UTC".into()) } else { tz.cloned() } })
    }
    fn instant(&self) -> i64 { clock::at(self.f, self.min.unwrap_or(0), self.tz.as_deref().filter(|_| self.min.is_some())) }
}
#[derive(Default)]
struct CalendarEvent { uid: String, start: Option<When>, end: Option<When>, title: String, place: String, cancelled: bool, rec: Option<When>, rule: Option<HashMap<String, String>>, excluded: Vec<When>, declined: Vec<String> }

fn without_slashes(s: &str) -> String {
    let (mut o, mut c) = (String::new(), s.chars().peekable());
    while let Some(x) = c.next() {
        match (x, c.peek()) { ('\\', Some('n' | 'N')) => { c.next(); o.push(' ') } ('\\', Some(&y @ (',' | ';' | '\\'))) => { c.next(); o.push(y) } _ => o.push(x) }
    }
    o.trim().into()
}
fn events(ics: &str) -> Vec<CalendarEvent> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^([A-Z-]+)((?:;[^=;:]+=(?:"[^"]*"|[^;:]*))*):(.*)$"#).unwrap());
    static PARAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#";([^=]+)=("[^"]*"|[^;:]*)"#).unwrap());
    let (mut v, mut e, mut inside) = (vec![], None::<CalendarEvent>, 0);
    // long lines are folded and continue with a space
    for l in ics.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "").lines() {
        if l == "BEGIN:VEVENT" { e = Some(CalendarEvent::default()); inside = 0; continue; }
        let Some(x) = e.as_mut() else { continue };
        if l == "END:VEVENT" { v.extend(e.take().filter(|x| x.start.is_some())); continue; }
        if l.starts_with("BEGIN:") { inside += 1; continue; }
        if l.starts_with("END:") { inside -= 1; continue; }
        let Some(m) = (inside == 0).then(|| LINE.captures(l)).flatten() else { continue };
        let params: HashMap<&str, String> = PARAM.captures_iter(m.get(2).map_or("", |x| x.as_str())).map(|c| (c.get(1).map_or("", |x| x.as_str()), c[2].replace('"', ""))).collect();
        let (val, tz) = (&m[3], params.get("TZID"));
        match &m[1] {
            "DTSTART" => x.start = When::read(val, tz), "DTEND" => x.end = When::read(val, tz), "SUMMARY" => x.title = without_slashes(val), "LOCATION" => x.place = without_slashes(val),
            "UID" => x.uid = val.into(), "STATUS" => x.cancelled = val == "CANCELLED", "RECURRENCE-ID" => x.rec = When::read(val, tz),
            "RRULE" => x.rule = Some(val.split(';').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect()),
            "EXDATE" => x.excluded.extend(val.split(',').filter_map(|f| When::read(f, tz))),
            "ATTENDEE" if params.get("PARTSTAT").is_some_and(|p| p == "DECLINED") => x.declined.push(val.to_lowercase()),
            _ => {}
        }
    }
    v
}

/// What happens between two days, with recurrences expanded.
pub fn read_ics(ics: &str, since: Day, until: Day) -> Vec<Value> {
    let evs = events(ics);
    let this: Option<String> = ics.lines().find_map(|l| l.strip_prefix("X-WR-CALNAME:")).filter(|n| n.contains('@')).map(|n| n.chars().filter(|c| c.is_ascii_alphanumeric() || "_.@+-".contains(*c)).collect::<String>().to_lowercase());
    let changed: HashSet<(&str, i64)> = evs.iter().filter_map(|x| Some((x.uid.as_str(), x.rec.as_ref()?.instant()))).collect();
    let mut out: Vec<(Day, i64, Value)> = vec![];
    let mut push = |x: &CalendarEvent, start: &When| {
        if x.cancelled || this.as_ref().is_some_and(|y| x.declined.iter().any(|a| a.ends_with(y.as_str()))) { return; }
        let (t0, all_day) = (start.instant(), start.min.is_none());
        let dur = match (&x.end, &x.start) { (Some(b), Some(a)) => b.instant() - a.instant(), _ => 0 };
        let ((f, a), (_, b)) = (clock::local(t0), clock::local(t0 + dur));
        // the end is exclusive: an all-day event ends the day before
        let h = if !all_day { clock::local(t0 + (dur - 1).max(0)).0 } else if x.end.is_some() { clock::local(t0 + dur + 3_600_000).0 - 1 } else { f };
        if h < since || f > until { return; }
        let mut o = json!({ "fecha": dates::iso(f) });
        if h > f { o["hasta"] = dates::iso(h).into(); }
        o["titulo"] = if x.title.is_empty() { "Ocupado" } else { &x.title }.into();
        if !all_day { o["ini"] = a.into(); o["fin"] = b.into(); }
        if !x.place.is_empty() { o["lugar"] = x.place.clone().into(); }
        out.push((f, if all_day { -1 } else { a }, o));
    };
    for x in &evs {
        let Some(start) = &x.start else { continue };
        let Some(r) = &x.rule else { push(x, start); continue };
        let number = |k: &str| r.get(k).and_then(|n| n.parse::<i64>().ok()).filter(|n| *n > 0);
        let numbers = |k: &str| r.get(k).map(|v| v.split(',').filter_map(|n| n.parse::<i64>().ok()).collect::<Vec<_>>());
        let c = number("INTERVAL").unwrap_or(1);
        // `2MO` is the second Monday and `-1FR` the last Friday
        let by_day: Option<Vec<(i64, usize)>> = r.get("BYDAY").map(|v| v.split(',').filter_map(|d| { let (n, d) = d.split_at_checked(d.len().checked_sub(2)?)?; Some((n.parse().unwrap_or(0), DAYS.iter().position(|x| *x == d)?)) }).collect());
        let (dm, months) = (numbers("BYMONTHDAY"), numbers("BYMONTH"));
        let excluded: HashSet<i64> = x.excluded.iter().map(When::instant).collect();
        let ((a0, m0, d0), mon) = (dates::parts(start.f), dates::monday_of(start.f));
        let limit = r.get("UNTIL").and_then(|u| When::read(u, None)).map_or(i64::MAX, |l| l.instant() + if l.min.is_none() { DAY_MS - 1 } else { 0 });
        let (mut so_far, max) = (0, number("COUNT").unwrap_or(i64::MAX));
        for f in start.f..=until.min(start.f + 20_000) {
            if so_far >= max { break; }
            let ((a, m, d), s) = (dates::parts(f), dates::weekday(f));
            let last = dates::parts(dates::from_parts(if m == 12 { a + 1 } else { a }, m % 12 + 1, 1) - 1).2;
            let week = |matches: bool| by_day.as_ref().map_or(matches, |p| p.iter().any(|q| q.1 == s));
            let in_month = || match (&dm, &by_day) {
                (Some(v), _) => v.iter().any(|n| if *n > 0 { *n == d } else { last + 1 + n == d }),
                (_, Some(p)) => p.iter().any(|&(n, q)| q == s && (n == 0 || if n > 0 { (d + 6) / 7 == n } else { (last - d + 7) / 7 == -n })),
                _ => d == d0,
            };
            let matches = months.as_ref().is_none_or(|v| v.contains(&m)) && match r.get("FREQ").map_or("", String::as_str) {
                "DAILY" => (f - start.f) % c == 0 && week(true),
                "WEEKLY" => (f - mon) / 7 % c == 0 && week(s == dates::weekday(start.f)),
                "MONTHLY" => ((a - a0) * 12 + m - m0) % c == 0 && in_month(),
                "YEARLY" => (a - a0) % c == 0 && (months.is_some() || m == m0) && in_month(),
                _ => false,
            };
            if !matches { continue; }
            let o = When { f, ..start.clone() };
            let t = o.instant();
            if t > limit { break; }
            so_far += 1;
            if !excluded.contains(&t) && !changed.contains(&(x.uid.as_str(), t)) { push(x, &o); }
        }
    }
    out.sort_by_key(|x| (x.0, x.1));
    out.into_iter().map(|x| x.2).collect()
}
pub fn read(k: &Secret, since: Day, until: Day) -> Result<Value, String> {
    // only Google's address is accepted, so nothing is sent anywhere else
    if !(k.key.starts_with("https://calendar.google.com/calendar/ical/") && k.key.ends_with(".ics") && !k.key.contains(char::is_whitespace)) { return Err("la dirección guardada no es la secreta de Google Calendar".into()); }
    let r = net::request(&k.key, &[], 9)?;
    if !r.is_ok() { return Err(if r.status == 404 { "la dirección secreta ya no sirve".into() } else { format!("respondió {}", r.status) }); }
    let t = r.text()?;
    if !t.starts_with("BEGIN:VCALENDAR") { return Err("no llegó un calendario".into()); }
    Ok(object([("eventos".into(), read_ics(&t, since, until).into())]))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(body: &str) -> Vec<Value> {
        let t = format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:alex@ejemplo.com\r\n{}\r\nEND:VCALENDAR", body.trim().lines().map(str::trim_start).collect::<Vec<_>>().join("\r\n"));
        read_ics(&t, dates::parse("2027-01-01").unwrap(), dates::parse("2027-12-31").unwrap())
    }
    fn days(v: &[Value]) -> Vec<&str> { v.iter().map(|e| e["fecha"].as_str().unwrap()).collect() }
    #[test]
    fn all_day_and_multi_day() {
        let v = parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270310\nDTEND;VALUE=DATE:20270313\nSUMMARY:Viaje\\, por fin\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20270301\nDTEND;VALUE=DATE:20270302\nEND:VEVENT");
        assert_eq!(v, [json!({"fecha": "2027-03-01", "titulo": "Ocupado"}), json!({"fecha": "2027-03-10", "hasta": "2027-03-12", "titulo": "Viaje, por fin"})]);
    }
    #[test]
    fn weekly_with_skipped_days_and_one_moved() {
        let v = parse("BEGIN:VEVENT\nUID:a\nDTSTART;TZID=America/Bogota:20270104T180000\nDTEND;TZID=America/Bogota:20270104T200000\nRRULE:FREQ=WEEKLY;UNTIL=20270204T235959Z;BYDAY=MO,WE\nEXDATE;TZID=America/Bogota:20270111T180000\nSUMMARY:Clase\nEND:VEVENT
            BEGIN:VEVENT\nUID:a\nRECURRENCE-ID;TZID=America/Bogota:20270113T180000\nDTSTART;TZID=America/Bogota:20270114T180000\nDTEND;TZID=America/Bogota:20270114T200000\nSUMMARY:Clase\nEND:VEVENT");
        assert_eq!(days(&v), ["2027-01-04", "2027-01-06", "2027-01-14", "2027-01-18", "2027-01-20", "2027-01-25", "2027-01-27", "2027-02-01", "2027-02-03"]);
    }
    #[test]
    fn monthly_and_yearly() {
        assert_eq!(days(&parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270129\nRRULE:FREQ=MONTHLY;BYDAY=-1FR;COUNT=3\nEND:VEVENT")), ["2027-01-29", "2027-02-26", "2027-03-26"]);
        assert_eq!(days(&parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20200229\nRRULE:FREQ=MONTHLY;INTERVAL=6;BYMONTHDAY=-1\nEND:VEVENT")), ["2027-02-28", "2027-08-31"]);
        assert_eq!(days(&parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:19990507\nRRULE:FREQ=YEARLY\nEND:VEVENT")), ["2027-05-07"]);
        assert_eq!(days(&parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nRRULE:FREQ=DAILY;INTERVAL=10;COUNT=3\nEND:VEVENT")), ["2027-01-01", "2027-01-11", "2027-01-21"]);
    }
    #[test]
    fn skips_cancelled_and_declined_events_and_ignores_alarms() {
        let v = parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nSTATUS:CANCELLED\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20270101\nATTENDEE;CN=\"a:b\";PARTSTAT=DECLINED:mailto:alex@ejemplo.com\nEND:VEVENT
            BEGIN:VEVENT\nDTSTART;VALUE=DATE:20270102\nSUMMARY:Sí\nBEGIN:VALARM\nSUMMARY:No\nEND:VALARM\nEND:VEVENT");
        assert_eq!(v, [json!({"fecha": "2027-01-02", "titulo": "Sí"})]);
    }
}

//! Momentos con hora y zona. Un momento son los milisegundos desde 1970, como en los archivos que se comparten.
use crate::fechas::{self, Dia};
use jiff::{Timestamp, civil, tz::TimeZone};

pub fn ahora() -> i64 { Timestamp::now().as_millisecond() }
pub fn hoy() -> Dia { local(ahora()).0 }
/// El día y el minuto de ese día en la zona de este Mac.
pub fn local(ms: i64) -> (Dia, i64) {
    let z = Timestamp::from_millisecond(ms).unwrap_or_default().to_zoned(TimeZone::system());
    (fechas::de_partes(z.year().into(), z.month().into(), z.day().into()), i64::from(z.hour()) * 60 + i64::from(z.minute()))
}
pub fn dia(ms: i64) -> String { fechas::iso(local(ms).0) }
/// El momento en que empieza ese minuto del día, en la zona que se pida o en la de este Mac.
pub fn en(d: Dia, min: i64, zona: Option<&str>) -> i64 {
    let tz = zona.and_then(|z| TimeZone::get(z).ok()).unwrap_or_else(TimeZone::system);
    let (d, min) = (d + min.div_euclid(1440), min.rem_euclid(1440));
    let (a, m, x) = fechas::partes(d);
    civil::Date::new(a as i16, m as i8, x as i8).ok().and_then(|f| tz.to_zoned(f.at((min / 60) as i8, (min % 60) as i8, 0, 0)).ok()).map_or(0, |z| z.timestamp().as_millisecond())
}
/// `2026-12-31T17:05:00.000Z`
pub fn utc(ms: i64) -> String { Timestamp::from_millisecond(ms).unwrap_or_default().strftime("%Y-%m-%dT%H:%M:%S.%3fZ").to_string() }
/// Lee una fecha con hora. Sola es la medianoche de Londres; con hora y sin zona, la de este Mac.
pub fn leer(s: &str) -> Option<i64> {
    if s.len() == 10 { return fechas::leer(s).map(|d| d * 86_400_000); }
    s.parse::<Timestamp>().ok().map(|t| t.as_millisecond()).or_else(|| s.parse::<civil::DateTime>().ok()?.to_zoned(TimeZone::system()).ok().map(|z| z.timestamp().as_millisecond()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn zonas() {
        let d = fechas::leer("2027-07-01").unwrap();
        assert_eq!(utc(en(d, 600, Some("America/Bogota"))), "2027-07-01T15:00:00.000Z");
        assert_eq!(utc(en(d, 600, Some("America/New_York"))), "2027-07-01T14:00:00.000Z");
        assert_eq!((leer("2027-07-01T10:00:00-05:00"), leer("2027-07-01")), (Some(en(d, 600, Some("America/Bogota"))), Some(en(d, 0, Some("UTC")))));
        assert_eq!((local(en(d, 75, None)), leer("nada")), ((d, 75), None));
    }
}

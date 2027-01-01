//! Moments with time and zone. A moment is milliseconds since 1970, as in the shared files.
use crate::dates::{self, Day};
use jiff::{Timestamp, civil, tz::TimeZone};

pub fn now() -> i64 { Timestamp::now().as_millisecond() }
pub fn today() -> Day { local(now()).0 }
/// The day and its minute in this Mac's time zone.
pub fn local(ms: i64) -> (Day, i64) {
    let z = Timestamp::from_millisecond(ms).unwrap_or_default().to_zoned(TimeZone::system());
    (dates::from_parts(z.year().into(), z.month().into(), z.day().into()), i64::from(z.hour()) * 60 + i64::from(z.minute()))
}
pub fn day(ms: i64) -> String { dates::iso(local(ms).0) }
/// The moment when that minute of the day starts, in the given zone or this Mac's.
pub fn at(d: Day, min: i64, zone: Option<&str>) -> i64 {
    let tz = zone.and_then(|z| TimeZone::get(z).ok()).unwrap_or_else(TimeZone::system);
    let (d, min) = (d + min.div_euclid(1440), min.rem_euclid(1440));
    let (a, m, x) = dates::parts(d);
    civil::Date::new(a as i16, m as i8, x as i8).ok().and_then(|f| tz.to_zoned(f.at((min / 60) as i8, (min % 60) as i8, 0, 0)).ok()).map_or(0, |z| z.timestamp().as_millisecond())
}
/// `2026-12-31T17:05:00.000Z`
pub fn utc(ms: i64) -> String { Timestamp::from_millisecond(ms).unwrap_or_default().strftime("%Y-%m-%dT%H:%M:%S.%3fZ").to_string() }
/// Reads a date with a time. Alone, it is midnight in London; with a time and no zone, it is this Mac's.
pub fn parse(s: &str) -> Option<i64> {
    if s.len() == 10 { return dates::parse(s).map(|d| d * 86_400_000); }
    s.parse::<Timestamp>().ok().map(|t| t.as_millisecond()).or_else(|| s.parse::<civil::DateTime>().ok()?.to_zoned(TimeZone::system()).ok().map(|z| z.timestamp().as_millisecond()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zones() {
        let d = dates::parse("2027-07-01").unwrap();
        assert_eq!(utc(at(d, 600, Some("America/Bogota"))), "2027-07-01T15:00:00.000Z");
        assert_eq!(utc(at(d, 600, Some("America/New_York"))), "2027-07-01T14:00:00.000Z");
        assert_eq!((parse("2027-07-01T10:00:00-05:00"), parse("2027-07-01")), (Some(at(d, 600, Some("America/Bogota"))), Some(at(d, 0, Some("UTC")))));
        assert_eq!((local(at(d, 75, None)), parse("nada")), ((d, 75), None));
    }
}

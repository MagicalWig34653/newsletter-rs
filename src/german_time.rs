//! German wall-clock time. The database holds UTC; whatever a person reads, and every calendar day a person
//! means, goes through here.

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

pub const ZONE: Tz = chrono_tz::Europe::Berlin;

/// A stored (UTC) instant on the German clock.
pub fn german_time(utc: DateTime<Utc>) -> DateTime<Tz> {
    utc.with_timezone(&ZONE)
}

/// „Montag, 28.12.2026 um 08:00 Uhr“ on the German clock.
pub fn german_moment(utc: DateTime<Utc>) -> String {
    let t = german_time(utc);
    let day = [
        "Montag",
        "Dienstag",
        "Mittwoch",
        "Donnerstag",
        "Freitag",
        "Samstag",
        "Sonntag",
    ][t.weekday().num_days_from_monday() as usize];
    format!(
        "{day}, {} um {} Uhr",
        t.format("%d.%m.%Y"),
        t.format("%H:%M")
    )
}

/// A send time as the administration and the assistant give it: with offset as written, without one as German
/// time. A time skipped by the change to summer time is none; a repeated one is the earlier.
pub fn parse_send_time(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(text) {
        return Some(t.with_timezone(&Utc));
    }
    let wall = ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())?;
    ZONE.from_local_datetime(&wall)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
}

/// Midnight of a calendar day in Germany, as stored (UTC).
pub fn midnight_utc(day: NaiveDate) -> Option<NaiveDateTime> {
    ZONE.from_local_datetime(&day.and_time(NaiveTime::MIN))
        .earliest()
        .map(|t| t.naive_utc())
}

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

/// A time without an offset, as the date and time fields give it.
fn wall_time(text: &str) -> Option<NaiveDateTime> {
    ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
}

/// A send time as the administration and the assistant give it: with offset as written, without one as German
/// time. A time skipped by the change to summer time is none; a repeated one is the earlier.
pub fn parse_send_time(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(text) {
        return Some(t.with_timezone(&Utc));
    }
    let wall = wall_time(text)?;
    ZONE.from_local_datetime(&wall)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
}

/// What to tell a person whose time the change to summer time skips; none for every other text.
pub fn skipped_send_time(text: &str) -> Option<String> {
    let wall = wall_time(text.trim())?;
    // The only gap of this zone ahead of us: from 2 to 3 on the last Sunday of March.
    ZONE.from_local_datetime(&wall).earliest().is_none().then(|| {
        format!(
            "Diese Uhrzeit gibt es nicht: Am {} springt die Uhr von 2 auf 3 Uhr. Bitte eine andere Uhrzeit wählen.",
            wall.format("%d.%m.%Y")
        )
    })
}

/// Midnight of a calendar day in Germany, as stored (UTC).
pub fn midnight_utc(day: NaiveDate) -> Option<NaiveDateTime> {
    ZONE.from_local_datetime(&day.and_time(NaiveTime::MIN))
        .earliest()
        .map(|t| t.naive_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_skipped_by_summer_time_is_explained() {
        assert_eq!(
            skipped_send_time("2027-03-28T02:30").as_deref(),
            Some(
                "Diese Uhrzeit gibt es nicht: Am 28.03.2027 springt die Uhr von 2 auf 3 Uhr. Bitte eine andere Uhrzeit wählen."
            )
        );
        for other in [
            "2027-03-28T01:59",
            "2027-03-28T03:00",
            "2027-10-31T02:30",
            "2027-03-28",
            "",
        ] {
            assert_eq!(skipped_send_time(other), None, "{other}");
        }
    }
}

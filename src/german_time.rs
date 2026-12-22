//! German wall-clock time. The database holds UTC; whatever a person reads, and every calendar day a person
//! means, goes through here.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

pub const ZONE: Tz = chrono_tz::Europe::Berlin;

/// A stored (UTC) instant on the German clock.
pub fn german_time(utc: DateTime<Utc>) -> DateTime<Tz> {
    utc.with_timezone(&ZONE)
}

/// Midnight of a calendar day in Germany, as stored (UTC).
pub fn midnight_utc(day: NaiveDate) -> Option<NaiveDateTime> {
    ZONE.from_local_datetime(&day.and_time(NaiveTime::MIN))
        .earliest()
        .map(|t| t.naive_utc())
}

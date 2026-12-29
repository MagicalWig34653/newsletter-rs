//! Time series for the overview charts: subscribers over time, signups and unsubscribes, and the latest sends.
//! One function for the HTTP endpoint and the MCP tool, so both always show the same numbers. Everything is
//! computed in SQL from `contacts` and `deliveries`; there is no counter table. Days and months are UTC.
use super::UNZUSTELLBAR;
use crate::permissions::Scope;
use crate::store::{Store, StoreError};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, Utc};
use serde::Serialize;
use std::collections::HashMap;

/// How many sends the third chart shows at most.
const MAX_SENDS: i64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Range {
    Days30,
    Months12,
    All,
}

impl Range {
    pub(crate) fn parse(text: &str) -> Option<Range> {
        match text {
            "30d" => Some(Range::Days30),
            "12m" => Some(Range::Months12),
            "all" => Some(Range::All),
            _ => None,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Range::Days30 => "30d",
            Range::Months12 => "12m",
            Range::All => "all",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct SubscriberPoint {
    date: String,
    value: i64,
}

#[derive(Serialize)]
pub(crate) struct ChangePoint {
    date: String,
    signups: i64,
    unsubscribes: i64,
}

#[derive(Serialize)]
pub(crate) struct SendBar {
    id: u64,
    subject: String,
    approved_at: NaiveDateTime,
    delivered: i64,
    failed: i64,
}

#[derive(Serialize)]
pub(crate) struct Series {
    range: &'static str,
    /// `day` (dates as `YYYY-MM-DD`) or `month` (`YYYY-MM`).
    unit: &'static str,
    subscribers: Vec<SubscriberPoint>,
    changes: Vec<ChangePoint>,
    /// `None` without the right to read sends.
    sends: Option<Vec<SendBar>>,
}

impl Series {
    /// New signups in the whole window.
    pub(crate) fn signups(&self) -> i64 {
        self.changes.iter().map(|c| c.signups).sum()
    }
}

/// The numbers of the overview tiles; the last point of the subscriber line is `subscribed`.
#[derive(Serialize)]
pub(crate) struct Counts {
    pub(crate) subscribed: i64,
    pub(crate) pending: i64,
    pub(crate) unsubscribed: i64,
    pub(crate) cleaned: i64,
    pub(crate) undeliverable: i64,
    /// Every address once, whatever its state; undeliverable ones are part of their state.
    pub(crate) total: i64,
}

pub(crate) async fn counts(store: &Store, scope: &Scope) -> Result<Counts, StoreError> {
    // nl-frei: `Scope::contacts_sql`
    let by_status: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT c.status, COUNT(*) FROM contacts c WHERE c.mandant_id = ? AND {} GROUP BY c.status",
        scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .fetch_all(store.pool())
    .await?;
    let of = |status: &str| {
        by_status
            .iter()
            .find(|(s, _)| s == status)
            .map_or(0, |(_, n)| *n)
    };
    // nl-frei: `Scope::contacts_sql`
    let (undeliverable, never_confirmed): (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*), CAST(COALESCE(SUM(c.status = 'pending'), 0) AS SIGNED) FROM contacts c \
         WHERE c.mandant_id = ? AND {UNZUSTELLBAR} AND {}",
        scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .fetch_one(store.pool())
    .await?;
    Ok(Counts {
        subscribed: of("subscribed"),
        // Like the filter „unbestätigt“: an undeliverable address does not wait for a click.
        pending: of("pending") - never_confirmed,
        unsubscribed: of("unsubscribed"),
        cleaned: of("cleaned"),
        undeliverable,
        total: by_status.iter().map(|(_, n)| n).sum(),
    })
}

/// A person counts from this moment on: confirmation, else sign-up, else creation (older imports).
pub(super) const SINCE: &str = "COALESCE(c.confirmed_at, c.signup_at, c.created_at)";
/// Ever a subscriber: still subscribed, or confirmed and left later. Removed addresses (`cleaned`) have no date
/// for leaving and never count; people who never confirmed do not either.
pub(super) const EVER: &str = "(c.status = 'subscribed' OR (c.status = 'unsubscribed' AND c.confirmed_at IS NOT NULL \
                    AND c.unsubscribed_at IS NOT NULL))";

/// First day of the last 30 days.
pub(super) fn new_since(today: NaiveDate) -> NaiveDate {
    today - Duration::days(29)
}

fn day_start(date: NaiveDate) -> NaiveDateTime {
    date.and_hms_opt(0, 0, 0).expect("midnight exists")
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("day 1 exists")
}

fn next_month(date: NaiveDate) -> NaiveDate {
    let (year, month) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    NaiveDate::from_ymd_opt(year, month, 1).expect("valid month")
}

fn months_back(date: NaiveDate, months: u32) -> NaiveDate {
    let index = date.year() * 12 + date.month0() as i32 - months as i32;
    NaiveDate::from_ymd_opt(index.div_euclid(12), index.rem_euclid(12) as u32 + 1, 1)
        .expect("valid month")
}

pub(crate) async fn series(
    store: &Store,
    contacts_scope: &Scope,
    sends_scope: Option<&Scope>,
    range: Range,
    now: DateTime<Utc>,
) -> Result<Series, StoreError> {
    let today = now.date_naive();
    let daily = range == Range::Days30;
    // Where the window nominally starts, and the first day after it.
    let nominal_start = match range {
        Range::Days30 => new_since(today),
        Range::Months12 => months_back(today, 11),
        Range::All => NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid date"),
    };
    let end = if daily {
        today + Duration::days(1)
    } else {
        next_month(today)
    };
    // The first person who ever counted. Nothing is drawn before that: no invented zeros.
    // nl-frei: `Scope::contacts_sql` filters the people here and in every query below
    let first: Option<NaiveDateTime> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT MIN({SINCE}) FROM contacts c WHERE c.mandant_id = ? AND {EVER} AND {}",
        contacts_scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .fetch_one(store.pool())
    .await?;
    let mut sends = None;
    if let Some(scope) = sends_scope {
        sends = Some(send_bars(store, scope, nominal_start, range).await?);
    }
    let unit = if daily { "day" } else { "month" };
    let empty = Series {
        range: range.code(),
        unit,
        subscribers: vec![],
        changes: vec![],
        sends: None,
    };
    let Some(first) = first else {
        return Ok(Series { sends, ..empty });
    };
    let first_day = first.date();
    let start = match (daily, range) {
        (true, _) => nominal_start.max(first_day),
        (false, Range::All) => first_of_month(first_day),
        (false, _) => nominal_start.max(first_of_month(first_day)),
    };
    // A first person in the future (clock skew) leaves nothing to draw.
    if start >= end {
        return Ok(Series { sends, ..empty });
    }
    let key = if daily { "%Y-%m-%d" } else { "%Y-%m" };
    let (start_at, end_at) = (day_start(start), day_start(end));
    // Who counted when the window opens.
    // nl-frei: `Scope::contacts_sql`
    let base: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM contacts c WHERE c.mandant_id = ? AND {EVER} AND {SINCE} < ? \
         AND (c.status = 'subscribed' OR c.unsubscribed_at >= ?) AND {}",
        contacts_scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .bind(start_at)
    .bind(start_at)
    .fetch_one(store.pool())
    .await?;
    // nl-frei: `Scope::contacts_sql`
    let signups: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT DATE_FORMAT({SINCE}, '{key}'), COUNT(*) FROM contacts c WHERE c.mandant_id = ? AND {EVER} \
         AND {SINCE} >= ? AND {SINCE} < ? AND {} GROUP BY 1",
        contacts_scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .bind(start_at)
    .bind(end_at)
    .fetch_all(store.pool())
    .await?;
    // nl-frei: `Scope::contacts_sql`
    let left: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT DATE_FORMAT(c.unsubscribed_at, '{key}'), COUNT(*) FROM contacts c WHERE c.mandant_id = ? \
         AND c.status = 'unsubscribed' AND c.confirmed_at IS NOT NULL AND c.unsubscribed_at >= ? \
         AND c.unsubscribed_at < ? AND {} GROUP BY 1",
        contacts_scope.contacts_sql("c")
    )))
    .bind(store.mandant())
    .bind(start_at)
    .bind(end_at)
    .fetch_all(store.pool())
    .await?;
    let signups: HashMap<String, i64> = signups.into_iter().collect();
    let left: HashMap<String, i64> = left.into_iter().collect();
    let mut subscribers = vec![];
    let mut changes = vec![];
    let mut value = base;
    let mut at = start;
    while at < end {
        let date = if daily {
            at.format("%Y-%m-%d").to_string()
        } else {
            at.format("%Y-%m").to_string()
        };
        let (joined, gone) = (
            signups.get(&date).copied().unwrap_or(0),
            left.get(&date).copied().unwrap_or(0),
        );
        value = (value + joined - gone).max(0);
        subscribers.push(SubscriberPoint {
            date: date.clone(),
            value,
        });
        changes.push(ChangePoint {
            date,
            signups: joined,
            unsubscribes: gone,
        });
        at = if daily {
            at + Duration::days(1)
        } else {
            next_month(at)
        };
    }
    Ok(Series {
        range: range.code(),
        unit,
        subscribers,
        changes,
        sends,
    })
}

/// The latest sends approved in the window, oldest first.
async fn send_bars(
    store: &Store,
    scope: &Scope,
    nominal_start: NaiveDate,
    _range: Range,
) -> Result<Vec<SendBar>, StoreError> {
    // `nominal_start` is 1970 for "all".
    let from = day_start(nominal_start);
    // nl-frei: `Scope::campaigns_sql`
    let rows: Vec<(u64, String, NaiveDateTime, i64, i64)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT k.id, k.subject, k.approved_at, \
             CAST(COALESCE(SUM(d.status = 'sent' AND d.bounced_at IS NULL), 0) AS SIGNED), \
             CAST(COALESCE(SUM(d.status = 'failed' OR d.bounced_at IS NOT NULL), 0) AS SIGNED) \
             FROM campaigns k LEFT JOIN deliveries d ON d.campaign_id = k.id \
             WHERE k.mandant_id = ? AND k.approved_at IS NOT NULL AND k.approved_at >= ? AND {} \
             GROUP BY k.id, k.subject, k.approved_at ORDER BY k.approved_at DESC, k.id DESC LIMIT {MAX_SENDS}",
            scope.campaigns_sql("k")
        )))
        .bind(store.mandant())
        .bind(from)
        .fetch_all(store.pool())
        .await?;
    Ok(rows
        .into_iter()
        .rev()
        .map(|(id, subject, approved_at, delivered, failed)| SendBar {
            id,
            subject,
            approved_at,
            delivered,
            failed,
        })
        .collect())
}

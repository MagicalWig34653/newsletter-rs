//! Deletion periods (card 934BA115): per newsletter, addresses that nobody confirmed and addresses that unsubscribed
//! long ago are deleted by themselves. Off until somebody switches it on after seeing how many addresses go; nothing
//! goes in the first day after that.

use crate::benutzer::protokollieren;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, Utc};
use sqlx::MySqlConnection;

/// Never confirmed: at the latest this many days after the confirmation link expired. The confirmation mail says so.
pub const UNCONFIRMED_DAYS: i64 = 30;
/// Unsubscribed: the end of the third year after unsubscribing, unless somebody chooses otherwise.
pub const SUGGESTED_YEARS: u8 = 3;
pub const YEARS: std::ops::RangeInclusive<u8> = 1..=10;

/// The periods of a newsletter that are switched on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, sqlx::FromRow)]
pub struct Periods {
    pub years: u8,
    /// Nothing goes before this moment.
    pub from: NaiveDateTime,
    pub set_at: NaiveDateTime,
    pub set_by: Option<String>,
}

/// How many addresses are due.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct Due {
    pub unconfirmed: u64,
    pub unsubscribed: u64,
}

impl Due {
    pub fn total(self) -> u64 {
        self.unconfirmed + self.unsubscribed
    }
}

/// Who switches the periods.
pub struct By<'a> {
    pub user: Option<u64>,
    pub name: &'a str,
    pub channel: &'a str,
}

/// What became of a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    Done,
    /// More addresses are due than the person has seen; nothing changed.
    MoreDue(Due),
}

/// The periods of the store's newsletter; `None` while switched off.
pub async fn periods(st: &Store) -> Result<Option<Periods>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT deletion_years AS years, deletion_from AS `from`, deletion_set_at AS set_at, deletion_set_by AS set_by \
         FROM mandanten WHERE id = ? AND deletion_years IS NOT NULL",
    )
    .bind(st.mandant())
    .fetch_optional(st.pool())
    .await?)
}

/// What a confirmation mail says where the periods are switched on.
pub fn note() -> String {
    format!("Ihre Adresse wird spätestens {UNCONFIRMED_DAYS} Tage nach Ablauf des Links gelöscht.")
}

/// The sentence for a confirmation mail to this address; `None` where the periods are off and for everybody who stays
/// without a click: readers, and who was one before.
pub(crate) async fn note_for(st: &Store, address: &str) -> Option<String> {
    let goes: Result<Option<i64>, sqlx::Error> = async {
        if periods(st).await.is_ok_and(|p| p.is_none()) {
            return Ok(None);
        }
        // nl-frei: Systemlauf: only the wording of the mail to this address, no view of a person
        let known: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT CAST({NOBODY_CONFIRMED} AS SIGNED) FROM contacts c WHERE c.mandant_id = ? AND c.email_norm = ?"
        )))
        .bind(st.mandant())
        .bind(crate::store::norm_key(address))
        .fetch_optional(st.pool())
        .await?;
        Ok(known)
    }
    .await;
    match goes {
        Ok(Some(1)) => Some(note()),
        Ok(_) => None,
        Err(e) => {
            // Saying nothing is never wrong.
            tracing::error!("Deletion note of a confirmation mail: {e}");
            None
        }
    }
}

/// A moment as SQL text; only ever made from times of this program.
fn literal(t: NaiveDateTime) -> String {
    t.format("'%Y-%m-%d %H:%M:%S%.3f'").to_string()
}

/// Links that expired before this are due. A day early, so that „spätestens“ stays true when a run is late.
fn expired_before(now: DateTime<Utc>) -> String {
    literal((now - Duration::days(UNCONFIRMED_DAYS - 1)).naive_utc())
}

/// Condition on `contacts c`: nobody ever confirmed this address, for no newsletter and no tag.
// nl-frei: Systemlauf: condition for the periods of one newsletter, used with its number
const NOBODY_CONFIRMED: &str = "c.status = 'pending' AND c.confirmed_at IS NULL AND c.unsubscribed_at IS NULL \
     AND c.ohne_bestaetigung = 0 \
     AND NOT EXISTS (SELECT 1 FROM abos a WHERE a.contact_id = c.id AND (a.status <> 'pending' \
       OR a.confirmed_at IS NOT NULL OR a.unsubscribed_at IS NOT NULL OR a.ohne_bestaetigung = 1)) \
     AND NOT EXISTS (SELECT 1 FROM tag_anmeldungen t WHERE t.mandant_id = c.mandant_id \
       AND (t.contact_id = c.id OR t.email_norm = c.email_norm) \
       AND (t.confirmed_at IS NOT NULL OR t.ohne_bestaetigung = 1)) \
     AND NOT EXISTS (SELECT 1 FROM consent_history h WHERE h.contact_id = c.id) \
     AND NOT EXISTS (SELECT 1 FROM merged_consents m WHERE m.contact_id = c.id)";

/// Condition on `contacts c`: nobody ever confirmed this address, and every link is long expired.
fn never_confirmed(now: DateTime<Utc>) -> String {
    let before = expired_before(now);
    let ttl = crate::store::confirm_ttl().num_days();
    // nl-frei: Systemlauf: condition for the periods of one newsletter, used with its number
    format!(
        "({NOBODY_CONFIRMED} \
          AND COALESCE(c.confirm_expires_at, c.created_at + INTERVAL {ttl} DAY) < {before} \
          AND NOT EXISTS (SELECT 1 FROM abos a WHERE a.contact_id = c.id AND a.confirm_expires_at >= {before}) \
          AND NOT EXISTS (SELECT 1 FROM tag_anmeldungen t WHERE t.mandant_id = c.mandant_id \
            AND (t.contact_id = c.id OR t.email_norm = c.email_norm) AND t.expires_at >= {before}) \
          AND NOT EXISTS (SELECT 1 FROM confirmation_queue q WHERE q.contact_id = c.id AND q.sent_at IS NULL \
            AND q.failed_at IS NULL))"
    )
}

/// Condition on `contacts c`: unsubscribed from everything, no open request to come back, no tag confirmed since, and
/// the period is over.
fn long_unsubscribed(years: u8, now: DateTime<Utc>) -> String {
    let before = expired_before(now);
    // Who left in a year that ended `years` years ago or earlier, by the German calendar.
    let year = crate::german_time::german_time(now).year() - i32::from(years);
    let first_kept = NaiveDate::from_ymd_opt(year, 1, 1)
        .and_then(crate::german_time::midnight_utc)
        .map_or_else(|| "NULL".into(), literal);
    // nl-frei: Systemlauf: condition for the periods of one newsletter, used with its number
    format!(
        "(c.status = 'unsubscribed' AND COALESCE(c.confirm_expires_at, '1970-01-01') < {before} \
          AND GREATEST(COALESCE(c.unsubscribed_at, a_last.at), COALESCE(a_last.at, c.unsubscribed_at)) < {first_kept} \
          AND NOT EXISTS (SELECT 1 FROM abos a WHERE a.contact_id = c.id AND (a.status = 'subscribed' \
            OR a.confirm_expires_at >= {before})) \
          AND NOT EXISTS (SELECT 1 FROM tag_anmeldungen t WHERE t.mandant_id = c.mandant_id \
            AND (t.contact_id = c.id OR t.email_norm = c.email_norm) AND t.widerrufen_at IS NULL \
            AND (t.confirmed_at >= {first_kept} OR t.expires_at >= {before})))"
    )
}

// nl-frei: Systemlauf: condition for the periods of one newsletter, used with its number
const LAST_LEFT: &str = "LEFT JOIN (SELECT a.contact_id, MAX(a.unsubscribed_at) AS at FROM abos a \
     GROUP BY a.contact_id) a_last ON a_last.contact_id = c.id";

/// Condition on `contacts c`: a new address was asked for and never confirmed.
fn stale_new_address(now: DateTime<Utc>) -> String {
    format!(
        "(c.request_email IS NOT NULL AND c.confirm_expires_at < {})",
        expired_before(now)
    )
}

/// Condition on `tag_anmeldungen t`: entered for a tag, never confirmed and never a recipient.
fn loose_entry(now: DateTime<Utc>) -> String {
    // nl-frei: Systemlauf: condition for the periods of one newsletter, used with its number
    format!(
        "(t.contact_id IS NULL AND t.confirmed_at IS NULL AND t.ohne_bestaetigung = 0 AND t.widerrufen_at IS NULL \
          AND t.expires_at < {} AND NOT EXISTS (SELECT 1 FROM contacts x WHERE x.mandant_id = t.mandant_id \
            AND x.email_norm = t.email_norm))",
        expired_before(now)
    )
}

/// How many addresses would go now with this period, whether it is switched on or not.
pub async fn due(st: &Store, years: u8, now: DateTime<Utc>) -> Result<Due, StoreError> {
    let (unconfirmed, new_address) = (never_confirmed(now), stale_new_address(now));
    // nl-frei: whoever may see this has the right `kontakte.loeschen` for all newsletters
    let row: (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT CAST(COALESCE(SUM({unconfirmed} OR {new_address}), 0) AS SIGNED), \
                CAST(COALESCE(SUM({}), 0) AS SIGNED) \
         FROM contacts c {LAST_LEFT} WHERE c.mandant_id = ?",
        long_unsubscribed(years, now)
    )))
    .bind(st.mandant())
    .fetch_one(st.pool())
    .await?;
    let loose: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(DISTINCT t.email_norm) FROM tag_anmeldungen t WHERE t.mandant_id = ? AND {}",
        loose_entry(now)
    )))
    .bind(st.mandant())
    .fetch_one(st.pool())
    .await?;
    Ok(Due {
        unconfirmed: (row.0 + loose) as u64,
        unsubscribed: row.1 as u64,
    })
}

/// Switches the periods on, changes them, or off (`None`). `seen`: how many addresses the person was told; with more
/// due by now nothing changes. The first addresses go a day later at the earliest.
pub async fn set(
    st: &Store,
    years: Option<u8>,
    seen: u64,
    by: By<'_>,
    now: DateTime<Utc>,
) -> Result<Changed, StoreError> {
    let details = match years {
        Some(y) if !YEARS.contains(&y) => {
            return Err(StoreError::State(format!(
                "Bitte {} bis {} Jahre wählen.",
                YEARS.start(),
                YEARS.end()
            )));
        }
        Some(y) => {
            let now_due = due(st, y, now).await?;
            if now_due.total() > seen {
                return Ok(Changed::MoreDue(now_due));
            }
            format!(
                "Automatisch löschen: nie bestätigt spätestens {UNCONFIRMED_DAYS} Tage nach Ablauf des Links, abgemeldet \
                 am Ende des {y}. Jahres nach der Abmeldung. Beim Einschalten betroffen: {} nie bestätigt, {} abgemeldet",
                now_due.unconfirmed, now_due.unsubscribed
            )
        }
        None => "Automatisches Löschen ausgeschaltet".into(),
    };
    let mut tx = st.pool().begin().await?;
    let from = years.map(|_| millis(now + Duration::days(1)));
    sqlx::query(
        "UPDATE mandanten SET deletion_years = ?, deletion_from = ?, deletion_set_at = ?, deletion_set_by = LEFT(?, 200) \
         WHERE id = ?",
    )
    .bind(years)
    .bind(from)
    .bind(millis(now))
    .bind(by.name)
    .bind(st.mandant())
    .execute(&mut *tx)
    .await?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        by.user,
        by.channel,
        "deletion_periods.set",
        ("mandant", Some(st.mandant())),
        &details,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(Changed::Done)
}

/// Refusal for somebody who may delete recipients of a part of the newsletters only.
pub const ALL_RECIPIENTS: &str =
    "Die Löschfrist gilt für alle Empfänger. Dafür braucht es das Recht, alle zu löschen.";

/// The periods with the number of addresses due now, for the page and the assistant. `years`: count for this period
/// instead of the one switched on.
pub async fn overview(
    st: &Store,
    years: Option<u8>,
    now: DateTime<Utc>,
) -> Result<serde_json::Value, StoreError> {
    let periods = periods(st).await?;
    let years = years
        .filter(|y| YEARS.contains(y))
        .or(periods.as_ref().map(|p| p.years))
        .unwrap_or(SUGGESTED_YEARS);
    Ok(serde_json::json!({
        "periods": periods,
        "years": years,
        "due": due(st, years, now).await?,
        "suggested_years": SUGGESTED_YEARS,
        "max_years": YEARS.end(),
        "unconfirmed_days": UNCONFIRMED_DAYS,
    }))
}

/// Recipients per transaction: small enough that a signup never waits long for the rows.
const BATCH: u32 = 100;
/// Batches per newsletter and run; the rest goes with the next run.
const BATCHES: usize = 20;

/// Deletes what is due in every newsletter whose periods are switched on. One that fails does not hold up the others.
pub async fn run(st: &Store, now: DateTime<Utc>) -> Result<Due, StoreError> {
    let ids: Vec<u64> = sqlx::query_scalar(
        "SELECT id FROM mandanten WHERE deletion_years IS NOT NULL AND deletion_from <= ? ORDER BY id",
    )
    .bind(millis(now))
    .fetch_all(st.pool())
    .await?;
    let mut all = Due::default();
    for id in ids {
        let own = st.fuer(id);
        for _ in 0..BATCHES {
            match batch(&own, now).await {
                Ok(d) if d.total() == 0 => break,
                Ok(d) => {
                    all.unconfirmed += d.unconfirmed;
                    all.unsubscribed += d.unsubscribed;
                }
                Err(e) => {
                    tracing::error!("Deletion periods of newsletter {id}: {e}");
                    break;
                }
            }
        }
    }
    Ok(all)
}

/// One transaction: up to [`BATCH`] recipients, and the entries and new addresses nobody confirmed.
async fn batch(st: &Store, now: DateTime<Utc>) -> Result<Due, StoreError> {
    let mut tx = st.pool().begin().await?;
    // Holds off a change of the periods until these are gone, and sees one that came first.
    let years: Option<u8> = sqlx::query_scalar(
        "SELECT deletion_years FROM mandanten WHERE id = ? AND deletion_years IS NOT NULL AND deletion_from <= ? \
         LOCK IN SHARE MODE",
    )
    .bind(st.mandant())
    .bind(millis(now))
    .fetch_optional(&mut *tx)
    .await?;
    let Some(years) = years else {
        return Ok(Due::default());
    };
    let (unconfirmed, unsubscribed) = (never_confirmed(now), long_unsubscribed(years, now));
    // nl-frei: Systemlauf: the periods of this newsletter
    let pick = format!(
        "SELECT c.id, CAST({unconfirmed} AS SIGNED) FROM contacts c {LAST_LEFT} WHERE c.mandant_id = ? \
         AND ({unconfirmed} OR {unsubscribed}) \
         AND NOT EXISTS (SELECT 1 FROM deliveries d WHERE d.contact_id = c.id AND d.status = 'sending')"
    );
    // Found on another connection, locked, then asked again: whoever signs up in between stays.
    // nl-frei: Systemlauf: the periods of this newsletter, switched on by whoever may delete all its recipients
    let candidates: Vec<(u64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{pick} ORDER BY c.id LIMIT {BATCH}"
    )))
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    let mut due = Due::default();
    if !candidates.is_empty() {
        let list = candidates
            .iter()
            .map(|(id, _)| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        // nl-frei: Systemlauf: see above
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM contacts WHERE id IN ({list}) ORDER BY id FOR UPDATE"
        )))
        .fetch_all(&mut *tx)
        .await?;
        // nl-frei: Systemlauf: see above
        let still: Vec<(u64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{pick} AND c.id IN ({list}) ORDER BY c.id"
        )))
        .bind(st.mandant())
        .fetch_all(&mut *tx)
        .await?;
        for (id, never) in still {
            crate::removal::wipe_contact(&mut tx, st.mandant(), id).await?;
            if never == 1 {
                due.unconfirmed += 1;
            } else {
                due.unsubscribed += 1;
            }
        }
    }
    due.unconfirmed += loose_entries(&mut tx, st.mandant(), now).await?;
    due.unconfirmed += new_addresses(&mut tx, st.mandant(), now).await?;
    if due.total() == 0 {
        return Ok(due);
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        None,
        "system",
        "contact.delete_due",
        ("contact", None),
        &format!(
            "Nach Ablauf der Frist gelöscht: {} nie bestätigt, {} abgemeldet",
            due.unconfirmed, due.unsubscribed
        ),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(due)
}

/// Addresses entered for a tag that never became a recipient; how many went.
async fn loose_entries(
    tx: &mut MySqlConnection,
    customer: u64,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let addresses: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT t.email_norm FROM tag_anmeldungen t WHERE t.mandant_id = ? AND {} LIMIT {BATCH}",
        loose_entry(now)
    )))
    .bind(customer)
    .fetch_all(&mut *tx)
    .await?;
    for address in &addresses {
        crate::removal::wipe_loose_address(tx, customer, address).await?;
    }
    Ok(addresses.len() as u64)
}

/// New addresses nobody confirmed; the recipient keeps the address in use. How many went.
async fn new_addresses(
    tx: &mut MySqlConnection,
    customer: u64,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    // nl-frei: Systemlauf: the periods of this newsletter
    let rows: Vec<(u64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT c.id, LOWER(c.request_email) FROM contacts c WHERE c.mandant_id = ? AND {} LIMIT {BATCH} FOR UPDATE",
        stale_new_address(now)
    )))
    .bind(customer)
    .fetch_all(&mut *tx)
    .await?;
    for (id, address) in &rows {
        // nl-frei: Systemlauf: the periods of this newsletter
        sqlx::query(
            "UPDATE contacts SET request_email = NULL, confirm_token = NULL, confirm_expires_at = NULL WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        // nl-frei: Systemlauf: the periods of this newsletter
        sqlx::query(
            "DELETE m FROM confirmation_mails m JOIN contacts c ON c.id = m.contact_id \
             WHERE m.contact_id = ? AND m.email_norm = ? AND c.email_norm <> m.email_norm",
        )
        .bind(id)
        .bind(address)
        .execute(&mut *tx)
        .await?;
    }
    Ok(rows.len() as u64)
}

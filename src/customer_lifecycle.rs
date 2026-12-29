//! Deactivating and deleting a customer (docs/konzept/customers-users.md, part A). Deactivating is reversible: no
//! sign-up, no sending and nobody works there, unsubscribe links keep working. Only a deactivated customer can be
//! deleted, in one transaction: everything of it goes, or nothing.

use crate::benutzer::protokollieren;
use crate::mailserver::MANDANT;
use crate::store::{Store, StoreError, millis};
use crate::verwaltung::csv_feld;
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use sqlx::MySqlConnection;

/// Code of the API when the deletion has to wait for mails that are on their way.
pub const MAILS_IN_FLIGHT: &str = "mails_in_flight";
const CODE_MINUTES: i64 = 30;
const CODE_TRIES: u32 = 5;

/// What deleting the customer would remove.
#[derive(Debug, serde::Serialize)]
pub struct Deletion {
    pub name: String,
    pub recipients: i64,
    pub campaigns: i64,
    /// People who only belong to this customer and are deleted with it.
    pub persons: Vec<String>,
    /// Mails that were already being sent when the customer was deactivated.
    pub mails_in_flight: i64,
}

struct Row {
    name: String,
    key: Option<String>,
    archived: bool,
}

/// The customer, locked until the end of the transaction. The first customer cannot be deactivated or deleted:
/// sign-in and invitation mails go through it.
async fn lock(c: &mut MySqlConnection, id: u64) -> Result<Row, StoreError> {
    let (name, key, archived): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT name, kennung, archived_at IS NOT NULL FROM mandanten WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(c)
    .await?
    .ok_or(StoreError::NotFound)?;
    if id == MANDANT {
        return Err(StoreError::State(
            "Der erste Newsletter lässt sich nicht stilllegen oder löschen: Über ihn laufen die Anmelde- und \
             Einladungsmails."
                .into(),
        ));
    }
    Ok(Row {
        name,
        key,
        archived,
    })
}

/// Stops the released and running sends of the newsletter; nothing new goes out until someone resumes them.
async fn pause_sends(c: &mut MySqlConnection, id: u64) -> Result<(), StoreError> {
    // nl-frei: only who manages all newsletters (`superadmin_gate`); pauses every send of exactly this one
    sqlx::query(
        "UPDATE campaigns SET status = 'paused', pause_reason = NULL \
         WHERE mandant_id = ? AND status IN ('approved', 'sending')",
    )
    .bind(id)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn is_archived(st: &Store, id: u64) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM mandanten WHERE id = ? AND archived_at IS NOT NULL)",
    )
    .bind(id)
    .fetch_one(st.pool())
    .await?)
}

/// Deactivates the customer and stops its released and running sends.
pub async fn archive(
    st: &Store,
    id: u64,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let mut tx = st.pool().begin().await?;
    let row = lock(&mut tx, id).await?;
    if row.archived {
        return Err(StoreError::State(format!(
            "„{}“ ist schon stillgelegt.",
            row.name
        )));
    }
    sqlx::query(
        "UPDATE mandanten SET archived_at = ?, \
         archived_by = (SELECT COALESCE(NULLIF(name, ''), email) FROM users WHERE id = ?) WHERE id = ?",
    )
    .bind(millis(now))
    .bind(by)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    pause_sends(&mut tx, id).await?;
    protokollieren(
        &mut *tx,
        id,
        by,
        way,
        "customer.archive",
        ("mandant", Some(id)),
        &row.name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(row.name)
}

/// Switches the customer on again. Stopped sends stay stopped until someone resumes them.
pub async fn restore(
    st: &Store,
    id: u64,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let mut tx = st.pool().begin().await?;
    let row = lock(&mut tx, id).await?;
    if !row.archived {
        return Err(StoreError::State(format!(
            "„{}“ ist nicht stillgelegt.",
            row.name
        )));
    }
    sqlx::query("UPDATE mandanten SET archived_at = NULL, archived_by = NULL WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM customer_delete_codes WHERE customer_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    protokollieren(
        &mut *tx,
        id,
        by,
        way,
        "customer.restore",
        ("mandant", Some(id)),
        &row.name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(row.name)
}

/// People (ID, name) who belong to no other customer. Who manages all customers always stays.
async fn persons_only_here(
    c: &mut MySqlConnection,
    id: u64,
) -> Result<Vec<(u64, String)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT u.id, COALESCE(NULLIF(u.name, ''), u.email) FROM users u \
         JOIN newsletter_members k ON k.user_id = u.id AND k.newsletter_id = ? \
         WHERE u.superadmin = 0 AND NOT EXISTS (SELECT 1 FROM newsletter_members o \
           WHERE o.user_id = u.id AND o.newsletter_id <> ?) \
         AND NOT EXISTS (SELECT 1 FROM access_grants g \
           WHERE g.user_id = u.id AND g.newsletter_group_id IS NOT NULL) ORDER BY 2, 1",
    )
    .bind(id)
    .bind(id)
    .fetch_all(c)
    .await?)
}

async fn in_flight(c: &mut MySqlConnection, id: u64) -> Result<i64, StoreError> {
    // nl-frei: only who manages all customers (`superadmin_gate`); counts mails that are just going to the mail server
    Ok(sqlx::query_scalar(
        "SELECT CAST((SELECT COUNT(*) FROM deliveries d JOIN campaigns s ON s.id = d.campaign_id \
             WHERE s.mandant_id = ? AND d.status = 'sending') \
         + (SELECT COUNT(*) FROM confirmation_queue WHERE mandant_id = ? AND locked_at IS NOT NULL \
             AND sent_at IS NULL AND failed_at IS NULL) AS SIGNED)",
    )
    .bind(id)
    .bind(id)
    .fetch_one(c)
    .await?)
}

async fn summary(c: &mut MySqlConnection, id: u64, name: String) -> Result<Deletion, StoreError> {
    // nl-frei: only who manages all customers (`superadmin_gate`); numbers for the question before deleting
    let (recipients, campaigns): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM contacts WHERE mandant_id = ?), \
                (SELECT COUNT(*) FROM campaigns WHERE mandant_id = ?)",
    )
    .bind(id)
    .bind(id)
    .fetch_one(&mut *c)
    .await?;
    let persons = persons_only_here(c, id).await?;
    Ok(Deletion {
        name,
        recipients,
        campaigns,
        persons: persons.into_iter().map(|p| p.1).collect(),
        mails_in_flight: in_flight(c, id).await?,
    })
}

/// Preview of the deletion; only for a deactivated customer.
pub async fn deletion(st: &Store, id: u64) -> Result<Deletion, StoreError> {
    let mut tx = st.pool().begin().await?;
    let row = lock(&mut tx, id).await?;
    summary(&mut tx, id, row.name).await
}

/// Deletes the deactivated customer with everything that belongs to it. `confirm_name` must be its exact name.
pub async fn delete(
    st: &Store,
    id: u64,
    confirm_name: &str,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<Deletion, StoreError> {
    let mut tx = st.pool().begin().await?;
    let row = lock(&mut tx, id).await?;
    if confirm_name.trim() != row.name {
        return Err(StoreError::State(format!(
            "Der Name stimmt noch nicht überein: {}",
            row.name
        )));
    }
    // Running and released sends stop first, so nothing new goes out while the data is deleted.
    pause_sends(&mut tx, id).await?;
    let done = summary(&mut tx, id, row.name.clone()).await?;
    if done.mails_in_flight > 0 {
        return Err(StoreError::State(
            "Ein paar Mails sind noch unterwegs. Bitte in ein paar Minuten noch einmal versuchen."
                .into(),
        ));
    }
    let persons: Vec<u64> = persons_only_here(&mut tx, id)
        .await?
        .into_iter()
        .map(|p| p.0)
        .collect();
    if let Some(key) = &row.key {
        sqlx::query(
            "INSERT IGNORE INTO deleted_customers (customer_key, deleted_at) VALUES (?, ?)",
        )
        .bind(key)
        .bind(millis(now))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "REPLACE INTO deleted_customer_hosts (host, customer_key) \
             SELECT host, ? FROM customer_hosts WHERE mandant_id = ?",
        )
        .bind(key)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    // Former addresses stay blocked like the current one; their rows go with the customer.
    sqlx::query(
        "INSERT IGNORE INTO deleted_customers (customer_key, deleted_at) \
         SELECT slug, ? FROM former_customer_slugs WHERE mandant_id = ?",
    )
    .bind(millis(now))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    crate::removal::wipe_customer(&mut tx, id, &persons).await?;
    protokollieren(
        &mut *tx,
        MANDANT,
        by,
        way,
        "customer.delete",
        ("mandant", Some(id)),
        &format!(
            "„{}“ gelöscht: {} Empfänger, {} Personen",
            done.name,
            done.recipients,
            done.persons.len()
        ),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(done)
}

#[derive(sqlx::FromRow)]
struct Proof {
    email: String,
    list: String,
    status: String,
    source: String,
    signup_at: Option<NaiveDateTime>,
    signup_ip: Option<String>,
    confirmed_at: Option<NaiveDateTime>,
    confirm_ip: Option<String>,
    confirm_method: Option<String>,
    version: Option<String>,
    wording: Option<String>,
    unsubscribed_at: Option<NaiveDateTime>,
}

/// The consent proofs of all recipients of the customer as a table (CSV, semicolons, times in UTC), to keep before
/// deleting: who agreed to what, when, from which address.
pub async fn consent_proofs_csv(st: &Store, id: u64) -> Result<String, StoreError> {
    // nl-frei: only who manages all customers (`superadmin_gate`); consent proofs of exactly this customer
    let rows: Vec<Proof> = sqlx::query_as(
        "SELECT c.email, n.name AS list, a.status, a.source, a.signup_at, a.signup_ip, a.confirmed_at, \
                a.confirm_ip, a.confirm_method, a.consent_text_version AS version, a.consent_wording AS wording, \
                a.unsubscribed_at \
         FROM abos a JOIN contacts c ON c.id = a.contact_id JOIN newsletters n ON n.id = a.newsletter_id \
         WHERE c.mandant_id = ? \
         UNION ALL \
         SELECT t.email, t.tag_name, \
                IF(t.widerrufen_at IS NOT NULL, 'unsubscribed', IF(t.confirmed_at IS NULL, 'pending', 'subscribed')), \
                t.quelle, t.signup_at, t.signup_ip, t.confirmed_at, t.confirm_ip, t.confirm_method, t.einwilligung_version, \
                t.einwilligung_text, t.widerrufen_at \
         FROM tag_anmeldungen t WHERE t.mandant_id = ? \
         UNION ALL \
         SELECT c.email, CONCAT('zusammengeführt aus ', m.from_customer), '', '', NULL, NULL, m.merged_at, NULL, NULL, \
                NULL, m.record, NULL \
         FROM merged_consents m JOIN contacts c ON c.id = m.contact_id WHERE c.mandant_id = ? \
         UNION ALL \
         SELECT c.email, n.name, 'earlier', h.source, h.signup_at, h.signup_ip, h.confirmed_at, h.confirm_ip, \
                h.confirm_method, h.consent_text_version, h.consent_wording, h.unsubscribed_at \
         FROM consent_history h JOIN contacts c ON c.id = h.contact_id JOIN newsletters n ON n.id = h.newsletter_id \
         WHERE c.mandant_id = ? \
         ORDER BY 1, 2",
    )
    .bind(id)
    .bind(id)
    .bind(id)
    .bind(id)
    .fetch_all(st.pool())
    .await?;
    let mut out = String::from(
        "E-Mail;Liste;Status;Herkunft;Angemeldet am (UTC);IP bei Anmeldung;Bestätigt am (UTC);IP bei Bestätigung;\
         Bestätigt durch;Fassung der Einwilligung;Wortlaut;Abgemeldet am (UTC)\n",
    );
    let time = |t: Option<NaiveDateTime>| {
        t.map(|t| t.format("%d.%m.%Y %H:%M:%S").to_string())
            .unwrap_or_default()
    };
    for r in rows {
        let status = match r.status.as_str() {
            "subscribed" => "angemeldet",
            "unsubscribed" => "abgemeldet",
            "pending" => "noch nicht bestätigt",
            "ohne" => "nicht angemeldet",
            "earlier" => "früherer Stand",
            other => other,
        };
        let line = [
            csv_feld(&r.email),
            csv_feld(&r.list),
            csv_feld(status),
            csv_feld(&r.source),
            time(r.signup_at),
            csv_feld(&r.signup_ip.unwrap_or_default()),
            time(r.confirmed_at),
            csv_feld(&r.confirm_ip.unwrap_or_default()),
            csv_feld(match r.confirm_method.as_deref() {
                Some("check") => "Sicherheitsprüfung",
                Some("button") => "Knopf",
                _ => "",
            }),
            csv_feld(&r.version.unwrap_or_default()),
            csv_feld(&r.wording.unwrap_or_default()),
            time(r.unsubscribed_at),
        ];
        out.push_str(&line.join(";"));
        out.push('\n');
    }
    Ok(out)
}

fn hash(id: u64, code: &str) -> String {
    crate::util::sha256_hex(format!("customer-delete:{id}:{code}").as_bytes())
}

/// A new code for deleting the customer through the assistant; it replaces an earlier one and is only sent by email.
pub async fn new_delete_code(
    st: &Store,
    id: u64,
    user: Option<u64>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let code = format!("{:06}", rand::random_range(0..1_000_000u32));
    sqlx::query(
        "REPLACE INTO customer_delete_codes (customer_id, user_id, code_hash, expires_at) VALUES (?, ?, ?, ?)",
    )
    .bind(id)
    .bind(user)
    .bind(hash(id, &code))
    .bind(millis(now + Duration::minutes(CODE_MINUTES)))
    .execute(st.pool())
    .await?;
    Ok(code)
}

/// Whether `code` is the mailed code of this person for this customer. Each wrong entry counts.
pub async fn check_delete_code(
    st: &Store,
    id: u64,
    user: Option<u64>,
    code: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let row: Option<(String, u32)> = sqlx::query_as(
        "SELECT code_hash, fails FROM customer_delete_codes \
         WHERE customer_id = ? AND user_id <=> ? AND expires_at > ?",
    )
    .bind(id)
    .bind(user)
    .bind(millis(now))
    .fetch_optional(st.pool())
    .await?;
    let Some((expected, _)) = row.filter(|r| r.1 < CODE_TRIES) else {
        return Err(StoreError::State(
            "Der Code gilt nicht mehr. Ohne code aufrufen, dann geht ein neuer per E-Mail raus."
                .into(),
        ));
    };
    if hash(id, code.trim()) != expected {
        sqlx::query("UPDATE customer_delete_codes SET fails = fails + 1 WHERE customer_id = ?")
            .bind(id)
            .execute(st.pool())
            .await?;
        return Err(StoreError::State("Der Code stimmt nicht.".into()));
    }
    Ok(())
}

/// Whether a deleted customer had this address key.
pub async fn deleted_key(st: &Store, key: &str) -> Result<bool, StoreError> {
    Ok(
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM deleted_customers WHERE customer_key = ?)",
        )
        .bind(key)
        .fetch_one(st.pool())
        .await?,
    )
}

/// The address key of the deleted customer that used this host.
pub async fn deleted_host(st: &Store, host: &str) -> Result<Option<String>, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT customer_key FROM deleted_customer_hosts WHERE host = ?")
            .bind(host)
            .fetch_optional(st.pool())
            .await?,
    )
}

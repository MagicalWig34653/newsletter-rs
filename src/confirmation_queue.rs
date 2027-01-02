//! Confirmation mails requested by staff (card BD23868F). The send loop works them off before the campaigns,
//! under the same limits of the mail server. A mail that fails for good undoes its request, so it can be asked
//! again, and stays listed.

use crate::mailer::{Mailer, SendError};
use crate::store::{Store, StoreError, confirm_ttl, millis, norm_key};
use crate::versand::{RoundClock, Settings, retry_delay};
use chrono::{DateTime, Duration, Utc};

#[derive(sqlx::FromRow)]
struct Row {
    id: u64,
    mandant_id: u64,
    contact_id: u64,
    tag_id: u64,
    token: String,
    attempts: u32,
    confirm_base: Option<String>,
}

/// A public confirmation mail that is queued if it cannot be sent at once.
pub(crate) struct Later {
    pub(crate) store: Store,
    pub(crate) contact: u64,
    /// The link of the open request.
    pub(crate) token: String,
    /// Confirm address of the form the request came from.
    pub(crate) confirm_base: Option<String>,
    pub(crate) now: DateTime<Utc>,
}

impl Later {
    /// Errors are only logged: the public answer has long been given.
    pub(crate) async fn queue(self, error: &str) {
        // nl-frei: Öffentlicher Weg: the request is found by its own link
        let queued = sqlx::query(
            "REPLACE INTO confirmation_queue (mandant_id, contact_id, tag_id, newsletter_id, token, confirm_base, \
               attempts, next_attempt_at, last_error) \
             SELECT c.mandant_id, a.contact_id, 0, a.newsletter_id, ?, ?, 1, ?, ? FROM abos a \
             JOIN contacts c ON c.id = a.contact_id WHERE a.confirm_token = ?",
        )
        .bind(&self.token)
        .bind(&self.confirm_base)
        .bind(millis(self.now + retry_delay(1)))
        .bind(short(error))
        .bind(&self.token)
        .execute(self.store.pool())
        .await;
        if let Err(e) = queued {
            tracing::error!("Queue confirmation mail: {e}");
        }
    }
}

/// One confirmation mail that could not be delivered.
#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct Failed {
    pub contact_id: u64,
    pub email: String,
    pub tag_id: u64,
    pub name: Option<String>,
    pub error: Option<String>,
}

impl Store {
    /// Failed confirmation mails of this customer; `scope` is the SQL filter of the caller for `contacts c`.
    pub async fn failed_confirmations(&self, scope: &str) -> Result<Vec<Failed>, StoreError> {
        // nl-frei: `scope` is `Scope::contacts_sql` of the caller
        let q = format!(
            "SELECT q.contact_id, c.email, q.tag_id, t.name, q.last_error AS error FROM confirmation_queue q \
             JOIN contacts c ON c.id = q.contact_id LEFT JOIN tags t ON t.id = q.tag_id \
             WHERE q.mandant_id = ? AND q.failed_at IS NOT NULL AND {scope} ORDER BY q.id"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// Takes a failed mail off the list (before it is requested again).
    pub async fn forget_confirmation(&self, contact: u64, tag: u64) -> Result<(), StoreError> {
        sqlx::query(
            "DELETE FROM confirmation_queue WHERE mandant_id = ? AND contact_id = ? AND tag_id = ?",
        )
        .bind(self.mandant())
        .bind(contact)
        .bind(tag)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

/// Sends the queued mails whose mail server still has room. Runs under the lock of the send loop.
pub(crate) async fn pass(
    store: &Store,
    mailer: &dyn Mailer,
    s: &Settings,
    clock: &RoundClock,
) -> Result<usize, StoreError> {
    let pool = store.pool();
    let now = clock.now();
    // Stuck after a crash: delivery unknown, so it counts as failed and can be asked again by hand.
    sqlx::query(
        "UPDATE confirmation_queue SET failed_at = ?, locked_at = NULL, last_error = 'unterbrochen' \
         WHERE sent_at IS NULL AND failed_at IS NULL AND locked_at < ?",
    )
    .bind(millis(now))
    .bind(millis(now - Duration::minutes(10)))
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM confirmation_queue WHERE sent_at < ?")
        .bind(millis(now - Duration::days(2)))
        .execute(pool)
        .await?;
    let due: Vec<Row> = sqlx::query_as(
        "SELECT id, mandant_id, contact_id, tag_id, token, attempts, confirm_base FROM confirmation_queue \
         WHERE sent_at IS NULL AND failed_at IS NULL AND locked_at IS NULL AND next_attempt_at <= ? \
         AND mandant_id NOT IN (SELECT id FROM mandanten WHERE archived_at IS NOT NULL) \
         ORDER BY next_attempt_at, id LIMIT 200",
    )
    .bind(millis(now))
    .fetch_all(pool)
    .await?;
    let mut sent = 0;
    for row in due {
        let now = clock.now();
        let customer = store.fuer(row.mandant_id);
        let Some(mut server) = customer.mailserver_fuer(None).await? else {
            continue;
        };
        // A signup confirmation goes out with the sender of the one newsletter, as on the public form.
        if row.tag_id == 0
            && let Some(id) = requested_newsletter(&customer, &row).await?
        {
            server = customer.newsletter(id).await?.absender(&server);
        }
        let counts = store.send_counts_je_mailserver(now).await?;
        if !server
            .grenzen
            .allows(&counts.get(&server.id).copied().unwrap_or_default())
        {
            continue;
        }
        let Some(mail) = build(&customer, &row, s, &server.absender_name, now).await? else {
            // Confirmed, removed or replaced meanwhile.
            sqlx::query("DELETE FROM confirmation_queue WHERE id = ?")
                .bind(row.id)
                .execute(pool)
                .await?;
            continue;
        };
        sqlx::query(
            "UPDATE confirmation_queue SET locked_at = ?, attempts = attempts + 1 WHERE id = ?",
        )
        .bind(millis(now))
        .bind(row.id)
        .execute(pool)
        .await?;
        let attempt = row.attempts + 1;
        let result =
            crate::confirmation_mails::send(store, mailer, &server, mail, row.contact_id, now)
                .await;
        let now = clock.now();
        match result {
            Ok(()) => {
                sent += 1;
                sqlx::query(
                    "UPDATE confirmation_queue SET sent_at = ?, locked_at = NULL, last_error = NULL WHERE id = ?",
                )
                .bind(millis(now))
                .bind(row.id)
                .execute(pool)
                .await?;
            }
            Err(SendError::Temporary(e)) if attempt < s.max_attempts => {
                tracing::warn!(
                    "Confirmation mail to contact {}, attempt {attempt}: {e}",
                    row.contact_id
                );
                retry(store, row.id, now + retry_delay(attempt), attempt, &e).await?;
            }
            Err(SendError::Wartet(e)) => {
                tracing::warn!("Confirmation mail to contact {} waits: {e}", row.contact_id);
                retry(store, row.id, now + Duration::minutes(5), row.attempts, &e).await?;
            }
            Err(e) => {
                tracing::warn!(
                    "Confirmation mail to contact {} failed: {e}",
                    row.contact_id
                );
                give_up(&customer, &row, &e.to_string(), now).await?;
            }
        }
    }
    Ok(sent)
}

async fn retry(
    store: &Store,
    id: u64,
    at: DateTime<Utc>,
    attempts: u32,
    error: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE confirmation_queue SET locked_at = NULL, next_attempt_at = ?, attempts = ?, last_error = ? \
         WHERE id = ?",
    )
    .bind(millis(at))
    .bind(attempts)
    .bind(short(error))
    .bind(id)
    .execute(store.pool())
    .await?;
    Ok(())
}

fn short(s: &str) -> String {
    s.chars().take(500).collect()
}

async fn give_up(
    store: &Store,
    row: &Row,
    error: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = store.pool().begin().await?;
    sqlx::query(
        "UPDATE confirmation_queue SET failed_at = ?, locked_at = NULL, last_error = ? WHERE id = ?",
    )
    .bind(millis(now))
    .bind(short(error))
    .bind(row.id)
    .execute(&mut *tx)
    .await?;
    if row.tag_id == 0 {
        let kind = match requested_newsletter(store, row).await? {
            Some(id) => crate::abos::mail_art(id, store.newsletter(id).await?.standard == 1),
            None => "bestaetigen".into(),
        };
        // nl-frei: Systemlauf (send loop, no person asks)
        sqlx::query(
            "UPDATE abos SET confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, \
             request_source = NULL, request_consent_version = NULL, request_consent_wording = NULL \
             WHERE contact_id = ? AND confirm_token = ?",
        )
        .bind(row.contact_id)
        .bind(&row.token)
        .execute(&mut *tx)
        .await?;
        // nl-frei: Systemlauf (send loop, no person asks)
        sqlx::query(
            "UPDATE contacts SET confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, \
             request_source = NULL, request_consent_version = NULL WHERE id = ? AND confirm_token = ?",
        )
        .bind(row.contact_id)
        .bind(&row.token)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM notify_log WHERE contact_id = ? AND kind = ?")
            .bind(row.contact_id)
            .bind(kind)
            .execute(&mut *tx)
            .await?;
        crate::newsletter::abo_abgleichen(&mut tx, row.contact_id).await?;
    } else {
        sqlx::query("DELETE FROM tag_anmeldungen WHERE token = ? AND offen = 1")
            .bind(&row.token)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The newsletter whose open request carries the token of this queued mail.
async fn requested_newsletter(store: &Store, row: &Row) -> Result<Option<u64>, StoreError> {
    // nl-frei: Systemlauf (send loop, no person asks)
    Ok(sqlx::query_scalar(
        "SELECT newsletter_id FROM abos WHERE contact_id = ? AND confirm_token = ? LIMIT 1",
    )
    .bind(row.contact_id)
    .bind(&row.token)
    .fetch_optional(store.pool())
    .await?)
}

/// The mail of a queued request, or `None` if the request no longer stands. Its link is valid from now on.
async fn build(
    store: &Store,
    row: &Row,
    s: &Settings,
    sender: &str,
    now: DateTime<Utc>,
) -> Result<Option<crate::mailer::Mail>, StoreError> {
    // nl-frei: Systemlauf (send loop, no person asks)
    let found: Option<(String, String)> =
        sqlx::query_as("SELECT email, status FROM contacts WHERE id = ? AND mandant_id = ?")
            .bind(row.contact_id)
            .bind(store.mandant())
            .fetch_optional(store.pool())
            .await?;
    let Some((email, status)) = found else {
        return Ok(None);
    };
    // Unsubscribed or undeliverable since it was queued: no mail, and the open request goes with it. For the
    // newsletter itself the open token tells: unsubscribing clears it, a resubscribe request sets it on someone
    // who is unsubscribed on purpose.
    if status == "cleaned" || (row.tag_id != 0 && status == "unsubscribed") {
        // nl-frei: Systemlauf (send loop, no person asks)
        sqlx::query("DELETE FROM tag_anmeldungen WHERE token = ? AND offen = 1")
            .bind(&row.token)
            .execute(store.pool())
            .await?;
        return Ok(None);
    }
    let Some(customer) = crate::customer::list_all(store)
        .await?
        .into_iter()
        .find(|m| m.id == row.mandant_id)
    else {
        return Ok(None);
    };
    let base = customer.base_url(&s.public_url);
    let valid_until = millis(now + confirm_ttl());
    if row.tag_id == 0 {
        let Some(id) = requested_newsletter(store, row).await? else {
            return Ok(None);
        };
        // nl-frei: Systemlauf (send loop, no person asks)
        for (query, id) in [
            (
                "UPDATE contacts SET confirm_expires_at = ? WHERE id = ? AND confirm_token = ?",
                row.contact_id,
            ),
            (
                "UPDATE abos SET confirm_expires_at = ? WHERE contact_id = ? AND confirm_token = ?",
                row.contact_id,
            ),
        ] {
            sqlx::query(query)
                .bind(valid_until)
                .bind(id)
                .bind(&row.token)
                .execute(store.pool())
                .await?;
        }
        let link = crate::links::confirm_link(
            &customer.confirm_base_url(&s.public_url, row.confirm_base.as_deref()),
            &row.token,
        );
        let n = store.newsletter(id).await?;
        return Ok(Some(
            crate::signup_mails::newsletter_confirm(store, &customer, &n, sender, &email, &link)
                .await,
        ));
    }
    let open = sqlx::query(
        "UPDATE tag_anmeldungen SET expires_at = ? WHERE token = ? AND offen = 1 AND email_norm = ?",
    )
    .bind(valid_until)
    .bind(&row.token)
    .bind(norm_key(&email))
    .execute(store.pool())
    .await?;
    if open.rows_affected() == 0 {
        return Ok(None);
    }
    let tag = store.tag(row.tag_id).await?;
    let links = crate::links::preregistration_links(
        &customer.confirm_base_url(&s.public_url, None),
        &base,
        &row.token,
    );
    Ok(Some(
        crate::signup_mails::tag_confirm(store, &customer, &tag, sender, &email, links).await,
    ))
}

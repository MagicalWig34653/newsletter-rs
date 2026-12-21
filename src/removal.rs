//! Deletion path for a customer and for one newsletter, in one transaction and in the order of the foreign keys:
//! everything that hangs on it goes, or nothing.
//!
//! Groundwork (card 2599BBF6): no page and no assistant tool calls it yet. Customers are to become newsletters; the
//! questions that concept still has to answer (who confirms, what happens to links in old mails, whether recipients
//! without any other subscription go too) are not decided here.

use crate::benutzer::protokollieren;
use crate::mailserver::MANDANT;
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};
use sqlx::MySqlConnection;

const IN_FLIGHT: &str =
    "Ein paar Mails sind noch unterwegs. Bitte in ein paar Minuten noch einmal versuchen.";

/// What deleting a customer removed.
#[derive(Debug)]
pub struct Removed {
    pub name: String,
    pub recipients: i64,
    /// People who only belonged to this customer.
    pub persons: usize,
}

/// Runs each statement with `id` for every `?` in it.
async fn each(
    c: &mut MySqlConnection,
    statements: &[&'static str],
    id: u64,
) -> Result<(), StoreError> {
    for &sql in statements {
        let mut query = sqlx::query(sql);
        for _ in 0..sql.matches('?').count() {
            query = query.bind(id);
        }
        query.execute(&mut *c).await?;
    }
    Ok(())
}

/// Deletes one newsletter of the store's customer with its sends, reports and subscriptions. The recipients stay.
/// The customer's first newsletter cannot be deleted: every recipient hangs on it.
pub async fn delete_newsletter(
    st: &Store,
    id: u64,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let mut tx = st.pool().begin().await?;
    let (name, first): (String, bool) = sqlx::query_as(
        "SELECT name, standard IS NOT NULL FROM newsletters WHERE id = ? AND mandant_id = ? FOR UPDATE",
    )
    .bind(id)
    .bind(st.mandant())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StoreError::NotFound)?;
    if first {
        return Err(StoreError::State(
            "Der erste Newsletter lässt sich nicht löschen.".into(),
        ));
    }
    // nl-frei: deletion without a caller yet; whoever calls it has to pass `superadmin_gate`.
    let sending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM deliveries d JOIN campaigns s ON s.id = d.campaign_id \
         WHERE s.newsletter_id = ? AND d.status = 'sending'",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if sending > 0 {
        return Err(StoreError::State(IN_FLIGHT.into()));
    }
    // nl-frei: deletion without a caller yet; whoever calls it has to pass `superadmin_gate`.
    each(
        &mut tx,
        &[
            "DELETE FROM campaigns WHERE newsletter_id = ?",
            "DELETE FROM abos WHERE newsletter_id = ?",
            "DELETE FROM newsletters WHERE id = ?",
        ],
        id,
    )
    .await?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        by,
        way,
        "newsletter.delete",
        ("newsletter", Some(id)),
        &name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(name)
}

/// Removes everything of a customer in the order of the foreign keys, then the people who only belonged to it and
/// the customer itself. The caller holds the transaction and has checked who may do this.
pub(crate) async fn wipe_customer(
    tx: &mut MySqlConnection,
    id: u64,
    persons: &[u64],
) -> Result<(), StoreError> {
    // nl-frei: only who manages all customers (`superadmin_gate`); deletes exactly this customer
    each(
        &mut *tx,
        &[
            // Reports of other customers keep their lines when a recipient moved here and goes now.
            "UPDATE deliveries d JOIN contacts c ON c.id = d.contact_id JOIN campaigns s ON s.id = d.campaign_id \
             SET d.contact_id = NULL WHERE c.mandant_id = ? AND s.mandant_id <> ?",
            // A photo that a send of another customer shows stays with that customer.
            "UPDATE fotos f SET f.mandant_id = COALESCE((SELECT MIN(s.mandant_id) FROM campaigns s \
               WHERE s.mandant_id <> ? AND LOCATE(f.token, COALESCE(s.body_html, '')) > 0), f.mandant_id) \
             WHERE f.mandant_id = ?",
            // The same for media (and their fetch counts, which go with the medium).
            "UPDATE media m SET m.customer_id = COALESCE((SELECT MIN(s.mandant_id) FROM campaigns s \
               WHERE s.mandant_id <> ? AND LOCATE(m.token, COALESCE(s.body_html, '')) > 0), m.customer_id) \
             WHERE m.customer_id = ?",
            "DELETE FROM campaigns WHERE mandant_id = ?",
            "DELETE FROM confirmation_queue WHERE mandant_id = ?",
            "DELETE FROM tag_anmeldungen WHERE mandant_id = ?",
            "DELETE FROM former_form_customers WHERE customer_id = ? \
             OR public_id IN (SELECT public_id FROM optin_ways WHERE mandant_id = ?)",
            "DELETE FROM optin_ways WHERE mandant_id = ?",
            "DELETE FROM contact_groups WHERE mandant_id = ?",
            "DELETE FROM contacts WHERE mandant_id = ?",
            "DELETE FROM moved_tags WHERE new_tag_id IN (SELECT id FROM tags WHERE mandant_id = ?)",
            "DELETE FROM tags WHERE mandant_id = ?",
            "DELETE FROM abos WHERE newsletter_id IN (SELECT id FROM newsletters WHERE mandant_id = ?)",
            "UPDATE campaigns SET newsletter_id = NULL \
             WHERE newsletter_id IN (SELECT id FROM newsletters WHERE mandant_id = ?)",
            "DELETE FROM newsletters WHERE mandant_id = ?",
            "DELETE FROM mailserver WHERE mandant_id = ?",
            "DELETE FROM fotos WHERE mandant_id = ?",
            "DELETE FROM media WHERE customer_id = ?",
            "DELETE FROM user_groups WHERE mandant_id = ?",
            "DELETE FROM mandant_mitglieder WHERE mandant_id = ?",
            "DELETE FROM audit_log WHERE mandant_id = ?",
            "DELETE FROM customer_delete_codes WHERE customer_id = ?",
        ],
        id,
    )
    .await?;
    for person in persons {
        each(
            &mut *tx,
            &[
                "UPDATE users SET created_by = NULL WHERE created_by = ?",
                "DELETE FROM passkey_challenges WHERE user_id = ?",
                "DELETE FROM users WHERE id = ?",
            ],
            *person,
        )
        .await?;
    }
    // Takes its own addresses and shared-server releases with it (cascade).
    each(&mut *tx, &["DELETE FROM mandanten WHERE id = ?"], id).await?;
    Ok(())
}

/// Deletes a customer with everything that belongs to it, including the people who only belong to it. The first
/// customer cannot be deleted: sign-in and invitation mails go through it.
pub async fn delete_customer(
    st: &Store,
    id: u64,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<Removed, StoreError> {
    if id == MANDANT {
        return Err(StoreError::State(
            "Der erste Newsletter lässt sich nicht löschen: Über ihn laufen die Anmelde- und Einladungsmails."
                .into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    let name: String = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
    // nl-frei: deletion without a caller yet; whoever calls it has to pass `superadmin_gate`.
    let sending: i64 = sqlx::query_scalar(
        "SELECT CAST((SELECT COUNT(*) FROM deliveries d JOIN campaigns s ON s.id = d.campaign_id \
             WHERE s.mandant_id = ? AND d.status = 'sending') \
         + (SELECT COUNT(*) FROM confirmation_queue WHERE mandant_id = ? AND locked_at IS NOT NULL \
             AND sent_at IS NULL AND failed_at IS NULL) AS SIGNED)",
    )
    .bind(id)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if sending > 0 {
        return Err(StoreError::State(IN_FLIGHT.into()));
    }
    // nl-frei: deletion without a caller yet; whoever calls it has to pass `superadmin_gate`.
    let recipients: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE mandant_id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    // Who manages all customers always stays.
    let persons: Vec<u64> = sqlx::query_scalar(
        "SELECT u.id FROM users u JOIN mandant_mitglieder k ON k.user_id = u.id AND k.mandant_id = ? \
         WHERE u.superadmin = 0 AND NOT EXISTS (SELECT 1 FROM mandant_mitglieder o \
           WHERE o.user_id = u.id AND o.mandant_id <> ?)",
    )
    .bind(id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    wipe_customer(&mut tx, id, &persons).await?;
    protokollieren(
        &mut *tx,
        MANDANT,
        by,
        way,
        "customer.delete",
        ("mandant", Some(id)),
        &format!(
            "„{name}“ gelöscht: {recipients} Empfänger, {} Personen",
            persons.len()
        ),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(Removed {
        name,
        recipients,
        persons: persons.len(),
    })
}

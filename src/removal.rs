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
            "DELETE FROM contact_entries WHERE mandant_id = ?",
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
            // The bytes go with the rows (storage "db"); another storage drops its objects here.
            "DELETE FROM media WHERE customer_id = ?",
            "DELETE FROM user_groups WHERE mandant_id = ?",
            "DELETE FROM access_grants WHERE newsletter_id = ?",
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
        "SELECT u.id FROM users u JOIN newsletter_members k ON k.user_id = u.id AND k.newsletter_id = ? \
         WHERE u.superadmin = 0 AND NOT EXISTS (SELECT 1 FROM newsletter_members o \
           WHERE o.user_id = u.id AND o.newsletter_id <> ?) \
         AND NOT EXISTS (SELECT 1 FROM access_grants g \
           WHERE g.user_id = u.id AND g.newsletter_group_id IS NOT NULL)",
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

/// A recipient as the confirmation and the result name it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, sqlx::FromRow)]
pub struct ContactRef {
    pub id: u64,
    pub email: String,
}

/// What deleting recipients did, or would do without `confirm`.
#[derive(Debug, Default, serde::Serialize)]
pub struct ContactDeletion {
    pub deleted: Vec<ContactRef>,
    /// Also subscribed to a newsletter the acting person has no right for: they stay.
    pub other_newsletters: Vec<ContactRef>,
    /// A mail to them is being handed to the mail server right now: they stay, try again in a few minutes.
    pub in_flight: Vec<ContactRef>,
    /// Numbers that are gone already or out of reach.
    pub missing: usize,
    /// How many addresses are blocked from now on.
    pub blocked: usize,
}

/// Who deletes which recipients, and how.
pub struct DeleteContacts<'a> {
    pub ids: &'a [u64],
    pub scope: &'a crate::rechte::Umfang,
    /// Keep a hash of each address so it cannot be imported or entered again.
    pub block: bool,
    /// Without it nothing changes: the result says what would go.
    pub confirm: bool,
    /// Acting person and way ("web", "mcp").
    pub actor: (Option<u64>, &'a str),
    pub now: DateTime<Utc>,
}

/// The only form in which a blocked address is kept: SHA-256 of "<customer>:<address in lower case>".
fn address_hash(customer: u64, email: &str) -> String {
    crate::hilfe::sha256_hex(
        format!("{customer}:{}", crate::store::norm_key(email.trim())).as_bytes(),
    )
}

/// Deletes recipients of the store's customer with every personal trace: the contact with subscriptions, tags,
/// history, consent proofs, open confirmations and preregistrations. Reports keep anonymous numbers (deliveries
/// without person and error text); mails that never left go. Who is also subscribed to a newsletter outside
/// `scope`, or gets a mail handed to the mail server right now, stays. With `block` a hash of each address stays.
pub async fn delete_contacts(
    st: &Store,
    req: DeleteContacts<'_>,
) -> Result<ContactDeletion, StoreError> {
    let mut ids = req.ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let mut d = ContactDeletion::default();
    if ids.is_empty() {
        return Ok(d);
    }
    let mut tx = st.pool().begin().await?;
    let list = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    // nl-frei: the scope is the condition of this query (`Umfang::kontakte`)
    let found: Vec<ContactRef> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT c.id, c.email FROM contacts c WHERE c.mandant_id = ? AND c.id IN ({list}) AND {} \
         ORDER BY c.email_norm FOR UPDATE",
        req.scope.kontakte("c")
    )))
    .bind(st.mandant())
    .fetch_all(&mut *tx)
    .await?;
    d.missing = ids.len() - found.len();
    for c in found {
        if let crate::rechte::Umfang::Auswahl(mine) = req.scope {
            // nl-frei: counts the newsletters outside the scope of `kontakte.loeschen`
            let others: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT COUNT(*) FROM abos WHERE contact_id = ? AND newsletter_id NOT IN ({})",
                mine.iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )))
            .bind(c.id)
            .fetch_one(&mut *tx)
            .await?;
            if others > 0 {
                d.other_newsletters.push(c);
                continue;
            }
        }
        // nl-frei: the recipient passed the scope of `kontakte.loeschen` above
        let sending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM deliveries WHERE contact_id = ? AND status = 'sending'",
        )
        .bind(c.id)
        .fetch_one(&mut *tx)
        .await?;
        if sending > 0 {
            d.in_flight.push(c);
        } else {
            d.deleted.push(c);
        }
    }
    if !req.confirm || d.deleted.is_empty() {
        return Ok(d);
    }
    for c in &d.deleted {
        // nl-frei: the recipients passed the scope of `kontakte.loeschen` above
        each(
            &mut tx,
            &[
                "DELETE FROM deliveries WHERE contact_id = ? AND status = 'pending'",
                "UPDATE deliveries SET contact_id = NULL, last_error = NULL WHERE contact_id = ?",
                "UPDATE audit_log SET object_id = NULL WHERE object_type = 'contact' AND object_id = ?",
            ],
            c.id,
        )
        .await?;
        sqlx::query(
            "DELETE FROM tag_anmeldungen WHERE mandant_id = ? AND (contact_id = ? OR email_norm = ?)",
        )
        .bind(st.mandant())
        .bind(c.id)
        .bind(crate::store::norm_key(&c.email))
        .execute(&mut *tx)
        .await?;
        // The entries of an address that never became a contact (no cascade reaches them).
        sqlx::query("DELETE FROM contact_entries WHERE mandant_id = ? AND email_norm = ?")
            .bind(st.mandant())
            .bind(crate::store::norm_key(&c.email))
            .execute(&mut *tx)
            .await?;
        // Takes subscriptions, tags, groups, history, proofs and waiting mails with it (cascade).
        // nl-frei: the recipients passed the scope of `kontakte.loeschen` above
        each(&mut tx, &["DELETE FROM contacts WHERE id = ?"], c.id).await?;
        if req.block {
            d.blocked += sqlx::query(
                "INSERT IGNORE INTO blocked_addresses (mandant_id, address_hash, created_at) VALUES (?, ?, ?)",
            )
            .bind(st.mandant())
            .bind(address_hash(st.mandant(), &c.email))
            .bind(crate::store::millis(req.now))
            .execute(&mut *tx)
            .await?
            .rows_affected() as usize;
        }
    }
    let mut details = format!("{} Empfänger gelöscht", d.deleted.len());
    if d.blocked > 0 {
        details.push_str(&format!(
            ", {} {} gesperrt",
            d.blocked,
            if d.blocked == 1 {
                "Adresse"
            } else {
                "Adressen"
            }
        ));
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        req.actor.0,
        req.actor.1,
        "contact.delete",
        ("contact", None),
        &details,
        req.now,
    )
    .await?;
    tx.commit().await?;
    Ok(d)
}

/// Whether the address was blocked when it was deleted from this customer.
pub async fn is_blocked(
    c: &mut MySqlConnection,
    customer: u64,
    email: &str,
) -> Result<bool, StoreError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM blocked_addresses WHERE mandant_id = ? AND address_hash = ?",
    )
    .bind(customer)
    .bind(address_hash(customer, email))
    .fetch_one(c)
    .await?;
    Ok(n > 0)
}

/// Lifts the block of one address of the store's customer; true if there was one.
pub async fn unblock(
    st: &Store,
    email: &str,
    actor: (Option<u64>, &str),
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let mut tx = st.pool().begin().await?;
    let gone =
        sqlx::query("DELETE FROM blocked_addresses WHERE mandant_id = ? AND address_hash = ?")
            .bind(st.mandant())
            .bind(address_hash(st.mandant(), email))
            .execute(&mut *tx)
            .await?
            .rows_affected()
            > 0;
    if gone {
        protokollieren(
            &mut *tx,
            st.mandant(),
            actor.0,
            actor.1,
            "contact.unblock",
            ("contact", None),
            "Sperre einer gelöschten Adresse aufgehoben",
            now,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(gone)
}

//! Recipients: move to the target customer, or merge with the entry that already has the address there.

use super::*;
use crate::abos::person_spiegeln;

/// The entry with the stricter status wins: unsubscribed stays unsubscribed.
const RANK: &str = "FIELD(status, 'unsubscribed', 'cleaned', 'subscribed', 'pending', 'ohne')";

fn rank(status: &str) -> usize {
    ["unsubscribed", "cleaned", "subscribed", "pending", "ohne"]
        .iter()
        .position(|s| *s == status)
        .unwrap_or(9)
}

/// The same tag name at the target, created if it is missing.
pub(super) async fn tag_at_target(
    c: &mut MySqlConnection,
    r: &mut Run,
    tag: u64,
) -> Result<u64, StoreError> {
    let (customer, slug, name): (u64, String, String) =
        sqlx::query_as("SELECT mandant_id, kennung, name FROM tags WHERE id = ?")
            .bind(tag)
            .fetch_one(&mut *c)
            .await?;
    if customer == r.target {
        return Ok(tag);
    }
    let found: Option<u64> =
        sqlx::query_scalar("SELECT id FROM tags WHERE mandant_id = ? AND name = ?")
            .bind(r.target)
            .bind(&name)
            .fetch_optional(&mut *c)
            .await?;
    let new = match found {
        Some(id) => id,
        None => {
            let slug = free_slug(c, r.target, &slug).await?;
            r.preview
                .changes
                .push(format!("Tag „{name}“ wird beim Ziel neu angelegt."));
            sqlx::query(
                "INSERT INTO tags (mandant_id, kennung, name, mail_betreff, mail_text, bestaetigungsmail) \
                 SELECT ?, ?, name, mail_betreff, mail_text, bestaetigungsmail FROM tags WHERE id = ?",
            )
            .bind(r.target)
            .bind(slug)
            .bind(tag)
            .execute(&mut *c)
            .await?
            .last_insert_id()
        }
    };
    successor(c, tag, new).await?;
    Ok(new)
}

/// Entries of `old` go on under `new`; unsubscribe links of older mails follow them.
pub(super) async fn successor(
    c: &mut MySqlConnection,
    old: u64,
    new: u64,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT IGNORE INTO moved_tags (old_tag_id, new_tag_id) \
         SELECT old_tag_id, ? FROM moved_tags WHERE new_tag_id = ?",
    )
    .bind(new)
    .bind(old)
    .execute(&mut *c)
    .await?;
    sqlx::query("INSERT IGNORE INTO moved_tags (old_tag_id, new_tag_id) VALUES (?, ?)")
        .bind(old)
        .bind(new)
        .execute(c)
        .await?;
    Ok(())
}

/// Sends that are released, running or paused and have these people as recipients.
async fn active_sends(c: &mut MySqlConnection, ids: &[u64]) -> Result<Vec<String>, StoreError> {
    // nl-frei: `superadmin_gate`
    let q = format!(
        "SELECT DISTINCT k.subject FROM deliveries d JOIN campaigns k ON k.id = d.campaign_id \
         WHERE k.status IN ('approved', 'sending', 'paused') AND d.contact_id IN ({}) ORDER BY k.subject",
        marks(ids)
    );
    let mut q = sqlx::query_scalar(AssertSqlSafe(q));
    for id in ids {
        q = q.bind(id);
    }
    Ok(q.fetch_all(c).await?)
}

pub(super) async fn recipients(
    c: &mut MySqlConnection,
    r: &mut Run,
    q: &Request,
) -> Result<(), StoreError> {
    let (list, list_name) = newsletter_of(c, r.target, q.target_newsletter).await?;
    move_contacts(c, r, &q.ids, list, false).await?;
    if !r.blocked() {
        let n = q.ids.len();
        r.preview.moves.insert(
            0,
            format!(
                "{n} Empfänger mit Einwilligungsnachweisen, Abmelde-Links und Tags, in den Newsletter „{list_name}“."
            ),
        );
    }
    Ok(())
}

/// Moves or merges the people. `keep_deliveries`: their sends move along, so the report keeps the address.
pub(super) async fn move_contacts(
    c: &mut MySqlConnection,
    r: &mut Run,
    ids: &[u64],
    list: u64,
    keep_deliveries: bool,
) -> Result<(), StoreError> {
    if ids.is_empty() {
        return Ok(());
    }
    let sends = active_sends(c, ids).await?;
    if !sends.is_empty() {
        r.preview.blocked.push(format!(
            "Ein Versand an diese Empfänger ist freigegeben, läuft oder ist angehalten: „{}“. Bitte warten Sie, \
             bis er fertig ist.",
            sends.join("“, „")
        ));
        return Ok(());
    }
    // nl-frei: `superadmin_gate`
    let emails: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT email FROM contacts WHERE id IN ({})",
        ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
    )))
    .fetch_all(&mut *c)
    .await?;
    for email in emails {
        if crate::removal::is_blocked(c, r.target, &email).await? {
            r.preview.blocked.push(format!(
                "{email} wurde beim Ziel gelöscht und gesperrt. Die Sperre lässt sich dort beim Hinzufügen der \
                 Adresse aufheben."
            ));
        }
    }
    if r.blocked() {
        return Ok(());
    }
    r.preview.needs_consent = true;
    join_link_groups(c, r.source, r.target).await?;
    let mut merged = Vec::new();
    for id in ids {
        let id = *id;
        // nl-frei: `superadmin_gate`
        let (email, status): (String, String) =
            sqlx::query_as("SELECT email, status FROM contacts WHERE id = ? FOR UPDATE")
                .bind(id)
                .fetch_one(&mut *c)
                .await?;
        r.touch("contact", format!("{id}:{status}"));
        // nl-frei: `superadmin_gate`
        let existing: Option<(u64, String)> = sqlx::query_as(
            "SELECT id, status FROM contacts WHERE mandant_id = ? AND email_norm = ? FOR UPDATE",
        )
        .bind(r.target)
        .bind(norm_key(&email))
        .fetch_optional(&mut *c)
        .await?;
        if !keep_deliveries {
            // The old customer's report keeps its numbers, without the address.
            // nl-frei: `superadmin_gate`
            sqlx::query(
                "UPDATE deliveries d JOIN campaigns k ON k.id = d.campaign_id SET d.contact_id = NULL \
                 WHERE d.contact_id = ? AND k.mandant_id = ?",
            )
            .bind(id)
            .bind(r.source)
            .execute(&mut *c)
            .await?;
        }
        let person = existing.as_ref().map_or(id, |e| e.0);
        move_tags(c, r, id, person, &email).await?;
        // Contact groups belong to the old customer; a waiting confirmation mail follows the person.
        sqlx::query("DELETE FROM contact_group_members WHERE contact_id = ?")
            .bind(id)
            .execute(&mut *c)
            .await?;
        sqlx::query("UPDATE confirmation_mails SET contact_id = ? WHERE contact_id = ?")
            .bind(person)
            .bind(id)
            .execute(&mut *c)
            .await?;
        sqlx::query(
            "UPDATE IGNORE confirmation_queue SET contact_id = ?, mandant_id = ? WHERE contact_id = ?",
        )
        .bind(person)
        .bind(r.target)
        .bind(id)
        .execute(&mut *c)
        .await?;
        if let Some((kept, kept_status)) = existing {
            r.preview.existing.push(format!(
                "{email} gibt es beim Ziel schon: Beides wird zu einem Eintrag, {}.",
                if rank(&status).min(rank(&kept_status)) == 0 {
                    "er bleibt abgemeldet"
                } else {
                    "beide Nachweise bleiben"
                }
            ));
            merge(c, r, id, &status, kept, &kept_status, list).await?;
            merged.push(format!("{id}→{kept}"));
        } else {
            // nl-frei: `superadmin_gate`
            sqlx::query("UPDATE contacts SET mandant_id = ? WHERE id = ?")
                .bind(r.target)
                .bind(id)
                .execute(&mut *c)
                .await?;
            move_subscriptions(c, id, id, list).await?;
            // nl-frei: `superadmin_gate`
            person_spiegeln(c, id).await?;
        }
    }
    if !merged.is_empty() {
        r.preview.warnings.push(
            "Zusammengeführte Einträge lassen sich durch Zurückweisen nicht wieder trennen.".into(),
        );
        r.notes
            .push(format!("zusammengeführt: {}", merged.join(", ")));
    }
    Ok(())
}

/// Tags and tag signups of `from` go to the tags of the same name at the target, on the person `to`.
async fn move_tags(
    c: &mut MySqlConnection,
    r: &mut Run,
    from: u64,
    to: u64,
    email: &str,
) -> Result<(), StoreError> {
    let tags: Vec<u64> =
        sqlx::query_scalar("SELECT tag_id FROM contact_tags WHERE contact_id = ? ORDER BY tag_id")
            .bind(from)
            .fetch_all(&mut *c)
            .await?;
    for tag in tags {
        r.touch("contact_tag", format!("{from}:{tag}"));
        let new = tag_at_target(c, r, tag).await?;
        if new == tag && from == to {
            continue;
        }
        sqlx::query(
            "INSERT IGNORE INTO contact_tags (contact_id, tag_id, seit, herkunft) \
             SELECT ?, ?, seit, herkunft FROM contact_tags WHERE contact_id = ? AND tag_id = ?",
        )
        .bind(to)
        .bind(new)
        .bind(from)
        .bind(tag)
        .execute(&mut *c)
        .await?;
        sqlx::query("DELETE FROM contact_tags WHERE contact_id = ? AND tag_id = ?")
            .bind(from)
            .bind(tag)
            .execute(&mut *c)
            .await?;
    }
    let signups: Vec<(u64, Option<u64>)> = sqlx::query_as(
        "SELECT id, tag_id FROM tag_anmeldungen WHERE mandant_id = ? AND (contact_id = ? OR email_norm = ?) ORDER BY id",
    )
    .bind(r.source)
    .bind(from)
    .bind(norm_key(email))
    .fetch_all(&mut *c)
    .await?;
    for (signup, tag) in signups {
        r.touch("signup", signup);
        let new = match tag {
            Some(t) => Some(tag_at_target(c, r, t).await?),
            None => None,
        };
        move_signup(c, signup, r.target, new, Some(to)).await?;
        if let (Some(old), Some(new)) = (tag, new) {
            sqlx::query(
                "UPDATE IGNORE confirmation_queue SET tag_id = ? WHERE contact_id = ? AND tag_id = ?",
            )
            .bind(new)
            .bind(from)
            .bind(old)
            .execute(&mut *c)
            .await?;
        }
    }
    Ok(())
}

/// Moves one tag signup; an open one that would collide stays as proof but is no longer open.
pub(super) async fn move_signup(
    c: &mut MySqlConnection,
    signup: u64,
    customer: u64,
    tag: Option<u64>,
    contact: Option<u64>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE tag_anmeldungen a JOIN tag_anmeldungen b ON b.tag_id = ? AND b.email_norm = a.email_norm \
         AND b.offen = 1 AND b.id <> a.id SET a.offen = NULL WHERE a.id = ?",
    )
    .bind(tag)
    .bind(signup)
    .execute(&mut *c)
    .await?;
    sqlx::query(
        "UPDATE tag_anmeldungen SET mandant_id = ?, tag_id = ?, contact_id = COALESCE(?, contact_id) WHERE id = ?",
    )
    .bind(customer)
    .bind(tag)
    .bind(contact)
    .bind(signup)
    .execute(c)
    .await?;
    Ok(())
}

async fn former(
    c: &mut MySqlConnection,
    token: Option<String>,
    kind: &str,
    contact: u64,
) -> Result<(), StoreError> {
    if let Some(token) = token {
        sqlx::query(
            "INSERT IGNORE INTO former_link_tokens (token, kind, contact_id) VALUES (?, ?, ?)",
        )
        .bind(token)
        .bind(kind)
        .bind(contact)
        .execute(c)
        .await?;
    }
    Ok(())
}

/// Subscriptions of `from` become those of `to` in the newsletter `list`. Where there already is one, the stricter
/// state wins and the links of the other one keep working.
async fn move_subscriptions(
    c: &mut MySqlConnection,
    from: u64,
    to: u64,
    list: u64,
) -> Result<(), StoreError> {
    // nl-frei: `superadmin_gate`
    let q = format!(
        "SELECT id FROM abos WHERE contact_id = ? ORDER BY newsletter_id = ? DESC, {RANK}, id"
    );
    let ids: Vec<u64> = sqlx::query_scalar(AssertSqlSafe(q))
        .bind(from)
        .bind(list)
        .fetch_all(&mut *c)
        .await?;
    // Earlier proofs follow their person.
    // nl-frei: `superadmin_gate`
    sqlx::query(
        "UPDATE consent_history SET contact_id = ?, newsletter_id = ? WHERE contact_id = ?",
    )
    .bind(to)
    .bind(list)
    .bind(from)
    .execute(&mut *c)
    .await?;
    for abo in ids {
        // nl-frei: `superadmin_gate`
        let there: Option<(u64, String)> = sqlx::query_as(
            "SELECT id, status FROM abos WHERE contact_id = ? AND newsletter_id = ? AND id <> ?",
        )
        .bind(to)
        .bind(list)
        .bind(abo)
        .fetch_optional(&mut *c)
        .await?;
        let Some((kept, kept_status)) = there else {
            // nl-frei: `superadmin_gate`
            sqlx::query("UPDATE abos SET contact_id = ?, newsletter_id = ? WHERE id = ?")
                .bind(to)
                .bind(list)
                .bind(abo)
                .execute(&mut *c)
                .await?;
            continue;
        };
        // nl-frei: `superadmin_gate`
        let (status, unsubscribe, confirm): (String, Option<String>, Option<String>) =
            sqlx::query_as(
                "SELECT status, unsubscribe_token, confirm_token FROM abos WHERE id = ?",
            )
            .bind(abo)
            .fetch_one(&mut *c)
            .await?;
        if rank(&status) < rank(&kept_status) {
            // The stricter proof leads; the other one is kept in `merged_consents`.
            // nl-frei: `superadmin_gate`
            sqlx::query(
                "UPDATE abos k JOIN abos s ON s.id = ? SET k.status = s.status, k.source = s.source, \
                 k.consent_text_version = s.consent_text_version, k.consent_wording = s.consent_wording, k.signup_at = s.signup_at, \
                 k.signup_ip = s.signup_ip, k.confirmed_at = s.confirmed_at, k.confirm_ip = s.confirm_ip, \
                 k.unsubscribed_at = s.unsubscribed_at, k.ohne_bestaetigung = s.ohne_bestaetigung, \
                 k.confirm_token = NULL, k.confirm_expires_at = NULL WHERE k.id = ?",
            )
            .bind(abo)
            .bind(kept)
            .execute(&mut *c)
            .await?;
        }
        former(c, unsubscribe, "unsubscribe", to).await?;
        former(c, confirm, "confirm", to).await?;
        // nl-frei: `superadmin_gate`
        sqlx::query("DELETE FROM abos WHERE id = ?")
            .bind(abo)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

/// Both rows as JSON text: the entry with its subscriptions.
async fn proof(c: &mut MySqlConnection, contact: u64) -> Result<String, StoreError> {
    // nl-frei: `superadmin_gate`
    Ok(sqlx::query_scalar(
        "SELECT CAST(JSON_OBJECT('email', email, 'status', status, 'source', source, \
         'consent_text_version', consent_text_version, 'signup_at', signup_at, 'signup_ip', signup_ip, \
         'confirmed_at', confirmed_at, 'confirm_ip', confirm_ip, 'unsubscribed_at', unsubscribed_at) AS CHAR) \
         FROM contacts WHERE id = ?",
    )
    .bind(contact)
    .fetch_one(c)
    .await?)
}

async fn merge(
    c: &mut MySqlConnection,
    r: &mut Run,
    from: u64,
    status: &str,
    to: u64,
    to_status: &str,
    list: u64,
) -> Result<(), StoreError> {
    r.touch("merge", format!("{from}:{to}:{to_status}"));
    let record = format!("[{},{}]", proof(c, from).await?, proof(c, to).await?);
    sqlx::query(
        "INSERT INTO merged_consents (contact_id, merged_at, from_customer, record) VALUES (?, ?, ?, ?)",
    )
    .bind(to)
    .bind(millis(r.now))
    .bind(&r.preview.source)
    .bind(record)
    .execute(&mut *c)
    .await?;
    // nl-frei: `superadmin_gate`
    let (unsubscribe, confirm): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT unsubscribe_token, confirm_token FROM contacts WHERE id = ?")
            .bind(from)
            .fetch_one(&mut *c)
            .await?;
    move_subscriptions(c, from, to, list).await?;
    for table in [
        "email_changes",
        "notify_log",
        "former_link_tokens",
        "merged_consents",
    ] {
        let q = format!("UPDATE {table} SET contact_id = ? WHERE contact_id = ?");
        sqlx::query(AssertSqlSafe(q))
            .bind(to)
            .bind(from)
            .execute(&mut *c)
            .await?;
    }
    // Deliveries of sends that already moved along keep the address; twice the same send counts once.
    // nl-frei: `superadmin_gate`
    sqlx::query("UPDATE IGNORE deliveries SET contact_id = ? WHERE contact_id = ?")
        .bind(to)
        .bind(from)
        .execute(&mut *c)
        .await?;
    // nl-frei: `superadmin_gate`
    sqlx::query("UPDATE deliveries SET contact_id = NULL WHERE contact_id = ?")
        .bind(from)
        .execute(&mut *c)
        .await?;
    // nl-frei: `superadmin_gate`
    sqlx::query("DELETE FROM contacts WHERE id = ?")
        .bind(from)
        .execute(&mut *c)
        .await?;
    former(c, unsubscribe, "unsubscribe", to).await?;
    former(c, confirm, "confirm", to).await?;
    // nl-frei: `superadmin_gate`
    person_spiegeln(c, to).await?;
    let stricter = if rank(status) < rank(to_status) {
        status
    } else {
        to_status
    };
    if matches!(stricter, "unsubscribed" | "cleaned") {
        // nl-frei: `superadmin_gate`
        sqlx::query("UPDATE contacts SET status = ? WHERE id = ?")
            .bind(stricter)
            .bind(to)
            .execute(&mut *c)
            .await?;
    }
    // nl-frei: `superadmin_gate`
    sqlx::query(
        "UPDATE contacts SET unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
    )
    .bind(crate::links::new_token())
    .bind(to)
    .execute(c)
    .await?;
    Ok(())
}

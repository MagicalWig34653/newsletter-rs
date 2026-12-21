//! Tags, forms, sends, mail servers, address, website connection and a whole newsletter.

use super::contacts::{move_contacts, move_signup, successor, tag_at_target};
use super::*;

/// Tags a send selects (`tag_id`, or the list behind `tag_id = 0`), each with its bucket.
async fn selected_tags(
    c: &mut MySqlConnection,
    campaign: u64,
) -> Result<Vec<(u64, String)>, StoreError> {
    // nl-frei: `superadmin_gate`
    Ok(sqlx::query_as(
        "SELECT tag_id, 'any' FROM campaigns WHERE id = ? AND tag_id > 0 \
         UNION SELECT s.tag_id, s.bucket FROM campaign_tags s JOIN campaigns k ON k.id = s.campaign_id \
         WHERE k.id = ? AND k.tag_id = 0",
    )
    .bind(campaign)
    .bind(campaign)
    .fetch_all(c)
    .await?)
}

/// A finished send keeps the names of its tags, wherever the tags go.
async fn remember_tag_names(c: &mut MySqlConnection, customer: u64) -> Result<(), StoreError> {
    // nl-frei: `superadmin_gate`
    sqlx::query(
        "UPDATE campaigns k SET k.tag_names = (SELECT GROUP_CONCAT(t.name ORDER BY t.name SEPARATOR ', ') \
         FROM tags t WHERE t.id = k.tag_id OR (k.tag_id = 0 AND t.id IN \
         (SELECT s.tag_id FROM campaign_tags s WHERE s.campaign_id = k.id))) \
         WHERE k.mandant_id = ? AND k.status = 'done' AND k.tag_id IS NOT NULL AND k.tag_names IS NULL",
    )
    .bind(customer)
    .execute(c)
    .await?;
    Ok(())
}

/// Unfinished sends of the source that select the tag, as (subject, status).
async fn sends_with_tag(
    c: &mut MySqlConnection,
    customer: u64,
    tag: u64,
) -> Result<Vec<(String, String)>, StoreError> {
    // nl-frei: `superadmin_gate`
    Ok(sqlx::query_as(
        "SELECT subject, status FROM campaigns k WHERE mandant_id = ? AND status <> 'done' AND \
         (tag_id = ? OR (tag_id = 0 AND EXISTS \
         (SELECT 1 FROM campaign_tags s WHERE s.campaign_id = k.id AND s.tag_id = ?))) ORDER BY subject",
    )
    .bind(customer)
    .bind(tag)
    .bind(tag)
    .fetch_all(c)
    .await?)
}

async fn block_tag_in_use(
    c: &mut MySqlConnection,
    r: &mut Run,
    tag: u64,
    name: &str,
) -> Result<(), StoreError> {
    let sends = sends_with_tag(c, r.source, tag).await?;
    let (drafts, active): (Vec<_>, Vec<_>) = sends.into_iter().partition(|s| s.1 == "draft");
    let subjects =
        |l: Vec<(String, String)>| l.into_iter().map(|s| s.0).collect::<Vec<_>>().join("“, „");
    if !active.is_empty() {
        r.preview.blocked.push(format!(
            "Ein Versand mit dem Tag „{name}“ ist freigegeben, läuft oder ist angehalten: „{}“. Bitte warten Sie, \
             bis er fertig ist.",
            subjects(active)
        ));
    }
    if !drafts.is_empty() {
        r.preview.blocked.push(format!(
            "Der Tag „{name}“ ist in diesen Entwürfen ausgewählt: „{}“. Nehmen Sie ihn dort zuerst heraus.",
            subjects(drafts)
        ));
    }
    Ok(())
}

/// Moves the tag row, or merges it into the tag of the same name. Returns the id at the target.
async fn move_tag_row(c: &mut MySqlConnection, r: &mut Run, tag: u64) -> Result<u64, StoreError> {
    let (name, slug): (String, String) =
        sqlx::query_as("SELECT name, kennung FROM tags WHERE id = ?")
            .bind(tag)
            .fetch_one(&mut *c)
            .await?;
    let found: Option<u64> =
        sqlx::query_scalar("SELECT id FROM tags WHERE mandant_id = ? AND name = ?")
            .bind(r.target)
            .bind(&name)
            .fetch_optional(&mut *c)
            .await?;
    let signups: Vec<u64> = sqlx::query_scalar("SELECT id FROM tag_anmeldungen WHERE tag_id = ?")
        .bind(tag)
        .fetch_all(&mut *c)
        .await?;
    let Some(dest) = found else {
        let new_slug = free_slug(c, r.target, &slug).await?;
        if new_slug != slug {
            r.preview.changes.push(format!(
                "Die Kennung von „{name}“ heißt beim Ziel „{new_slug}“. Einbindungen mit „{slug}“ bitte anpassen."
            ));
        }
        sqlx::query("UPDATE tags SET mandant_id = ?, kennung = ? WHERE id = ?")
            .bind(r.target)
            .bind(new_slug)
            .bind(tag)
            .execute(&mut *c)
            .await?;
        for id in signups {
            r.touch("signup", id);
            move_signup(c, id, r.target, Some(tag), None).await?;
        }
        return Ok(tag);
    };
    r.preview.existing.push(format!(
        "Den Tag „{name}“ gibt es beim Ziel schon: Die Einträge kommen dort dazu."
    ));
    r.preview
        .warnings
        .push("Zusammengeführte Tags lassen sich durch Zurückweisen nicht wieder trennen.".into());
    r.notes.push(format!("Tag zusammengeführt: {tag}→{dest}"));
    for id in signups {
        r.touch("signup", id);
        move_signup(c, id, r.target, Some(dest), None).await?;
    }
    sqlx::query(
        "INSERT IGNORE INTO contact_tags (contact_id, tag_id, seit, herkunft) \
         SELECT contact_id, ?, seit, herkunft FROM contact_tags WHERE tag_id = ?",
    )
    .bind(dest)
    .bind(tag)
    .execute(&mut *c)
    .await?;
    sqlx::query("UPDATE optin_ways SET tag_id = ? WHERE tag_id = ?")
        .bind(dest)
        .bind(tag)
        .execute(&mut *c)
        .await?;
    successor(c, tag, dest).await?;
    sqlx::query("DELETE FROM tags WHERE id = ?")
        .bind(tag)
        .execute(&mut *c)
        .await?;
    Ok(dest)
}

/// One form: name, address and the old website's key window.
async fn move_way(
    c: &mut MySqlConnection,
    r: &mut Run,
    way: u64,
    tag: u64,
) -> Result<(), StoreError> {
    let (name, public_id, turnstile, own_address): (String, String, bool, bool) = sqlx::query_as(
        "SELECT name, public_id, turnstile <> 0, link_host IS NOT NULL OR link_page IS NOT NULL \
         FROM optin_ways WHERE id = ?",
    )
    .bind(way)
    .fetch_one(&mut *c)
    .await?;
    if turnstile {
        let key: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM mandanten WHERE id = ? AND COALESCE(turnstile_secret, '') <> ''",
        )
        .bind(r.target)
        .fetch_one(&mut *c)
        .await?;
        if key == 0 {
            r.preview.blocked.push(format!(
                "Das Formular „{name}“ hat den Bot-Schutz an, „{}“ hat dafür noch keinen Schlüssel. Tragen Sie ihn \
                 dort unter „Einstellungen“ ein oder schalten Sie den Bot-Schutz am Formular aus.",
                r.preview.target
            ));
        }
    }
    let new = free_name(c, "optin_ways", "name", r.target, &name, 100).await?;
    sqlx::query(
        "UPDATE optin_ways SET mandant_id = ?, tag_id = ?, name = ?, link_host = NULL, link_page = NULL WHERE id = ?",
    )
    .bind(r.target)
    .bind(tag)
    .bind(&new)
    .bind(way)
    .execute(&mut *c)
    .await?;
    // The former customer's website may keep submitting for 30 days; a way back ends the window.
    sqlx::query("DELETE FROM former_form_customers WHERE public_id = ? AND customer_id = ?")
        .bind(&public_id)
        .bind(r.target)
        .execute(&mut *c)
        .await?;
    sqlx::query(
        "REPLACE INTO former_form_customers (public_id, customer_id, valid_until) VALUES (?, ?, ?)",
    )
    .bind(&public_id)
    .bind(r.source)
    .bind(millis(r.now + chrono::Duration::days(30)))
    .execute(c)
    .await?;
    r.preview.moves.push(format!(
        "Formular „{name}“ mit seiner Bestätigungs-Mail. Die bisherige Website wird noch 30 Tage angenommen."
    ));
    if new != name {
        r.preview.existing.push(format!(
            "Ein Formular „{name}“ gibt es beim Ziel schon: Das zugewiesene heißt dort „{new}“."
        ));
        r.preview
            .warnings
            .push("Die Bezeichnung mit „(2)“ bleibt beim Zurückweisen.".into());
    }
    if own_address {
        r.preview.changes.push(format!(
            "„{name}“ nutzt danach die Adresse in E-Mails von „{}“ statt seiner eigenen.",
            r.preview.target
        ));
        r.preview
            .warnings
            .push("Die eigene Adresse des Formulars kommt durch Zurückweisen nicht wieder.".into());
    }
    r.touch("form", way);
    r.names.push(name);
    Ok(())
}

pub(super) async fn tags(
    c: &mut MySqlConnection,
    r: &mut Run,
    ids: &[u64],
) -> Result<(), StoreError> {
    remember_tag_names(c, r.source).await?;
    join_link_groups(c, r.source, r.target).await?;
    for &tag in ids {
        let name: String = sqlx::query_scalar("SELECT name FROM tags WHERE id = ?")
            .bind(tag)
            .fetch_one(&mut *c)
            .await?;
        block_tag_in_use(c, r, tag, &name).await?;
        if r.blocked() {
            return Ok(());
        }
        transfer_tag(c, r, tag, &name).await?;
    }
    Ok(())
}

/// The tag with its entries and forms. People who only have this tag move; the others get a second entry at the
/// target and stay.
async fn transfer_tag(
    c: &mut MySqlConnection,
    r: &mut Run,
    tag: u64,
    name: &str,
) -> Result<(), StoreError> {
    // nl-frei: `superadmin_gate`
    let people: Vec<(u64, bool)> = sqlx::query_as(
        "SELECT c.id, c.status = 'ohne' AND NOT EXISTS (SELECT 1 FROM contact_tags o \
         WHERE o.contact_id = c.id AND o.tag_id <> ?) FROM contacts c \
         JOIN contact_tags ct ON ct.contact_id = c.id WHERE ct.tag_id = ? AND c.mandant_id = ? ORDER BY c.id",
    )
    .bind(tag)
    .bind(tag)
    .bind(r.source)
    .fetch_all(&mut *c)
    .await?;
    let ways: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM optin_ways WHERE tag_id = ? ORDER BY id")
            .bind(tag)
            .fetch_all(&mut *c)
            .await?;
    let dest = move_tag_row(c, r, tag).await?;
    for way in ways {
        move_way(c, r, way, dest).await?;
    }
    let only: Vec<u64> = people.iter().filter(|p| p.1).map(|p| p.0).collect();
    let others: Vec<u64> = people.iter().filter(|p| !p.1).map(|p| p.0).collect();
    if !only.is_empty() {
        let (list, _) = newsletter_of(c, r.target, None).await?;
        move_contacts(c, r, &only, list, false).await?;
    }
    for id in &others {
        second_entry(c, r, *id, dest).await?;
    }
    if !people.is_empty() {
        r.preview.needs_consent = true;
    }
    r.preview.moves.push(format!(
        "Tag „{name}“ mit {}.",
        counted(people.len(), "Eintrag", "Einträgen")
    ));
    if !only.is_empty() {
        r.preview.changes.push(format!(
            "{} mit nur diesem Tag {} um.",
            counted(only.len(), "Adresse", "Adressen"),
            if only.len() == 1 { "zieht" } else { "ziehen" }
        ));
    }
    if !others.is_empty() {
        r.preview.changes.push(format!(
            "{} Adressen bleiben bei „{}“ und werden beim Ziel zusätzlich angelegt.",
            others.len(),
            r.preview.source
        ));
    }
    r.names.push(name.into());
    Ok(())
}

/// The person stays with the source and gets an entry at the target that carries this tag.
async fn second_entry(
    c: &mut MySqlConnection,
    r: &mut Run,
    contact: u64,
    tag: u64,
) -> Result<(), StoreError> {
    // nl-frei: `superadmin_gate`
    let email: String = sqlx::query_scalar("SELECT email FROM contacts WHERE id = ?")
        .bind(contact)
        .fetch_one(&mut *c)
        .await?;
    if crate::removal::is_blocked(c, r.target, &email).await? {
        r.preview.blocked.push(format!(
            "{email} wurde beim Ziel gelöscht und gesperrt. Die Sperre lässt sich dort beim Hinzufügen der \
             Adresse aufheben."
        ));
        return Ok(());
    }
    // nl-frei: `superadmin_gate`
    sqlx::query(
        "INSERT IGNORE INTO contacts (mandant_id, email, status, source, consent_text_version, signup_at, signup_ip, \
         unsubscribe_token) SELECT ?, email, 'ohne', source, consent_text_version, signup_at, signup_ip, ? \
         FROM contacts WHERE id = ?",
    )
    .bind(r.target)
    .bind(crate::links::new_token())
    .bind(contact)
    .execute(&mut *c)
    .await?;
    // nl-frei: `superadmin_gate`
    let twin: u64 = sqlx::query_scalar(
        "SELECT t.id FROM contacts t JOIN contacts s ON s.email_norm = t.email_norm AND s.id = ? \
         WHERE t.mandant_id = ?",
    )
    .bind(contact)
    .bind(r.target)
    .fetch_one(&mut *c)
    .await?;
    crate::newsletter::abo_abgleichen(c, twin).await?;
    // The tag row may have been merged: the entry carries `tag`, on the old id or already on the new one.
    sqlx::query(
        "INSERT IGNORE INTO contact_tags (contact_id, tag_id, seit, herkunft) \
         SELECT ?, tag_id, seit, herkunft FROM contact_tags WHERE contact_id = ? AND tag_id = ?",
    )
    .bind(twin)
    .bind(contact)
    .bind(tag)
    .execute(&mut *c)
    .await?;
    sqlx::query("DELETE FROM contact_tags WHERE contact_id = ? AND tag_id = ?")
        .bind(contact)
        .bind(tag)
        .execute(&mut *c)
        .await?;
    // nl-frei: `superadmin_gate`
    sqlx::query(
        "UPDATE tag_anmeldungen SET contact_id = ? WHERE mandant_id = ? AND tag_id = ? AND contact_id = ?",
    )
    .bind(twin)
    .bind(r.target)
    .bind(tag)
    .bind(contact)
    .execute(c)
    .await?;
    r.touch("tag_entry", format!("{contact}:{tag}"));
    Ok(())
}

pub(super) async fn forms(
    c: &mut MySqlConnection,
    r: &mut Run,
    ids: &[u64],
) -> Result<(), StoreError> {
    remember_tag_names(c, r.source).await?;
    join_link_groups(c, r.source, r.target).await?;
    let mut done = BTreeSet::new();
    for &way in ids {
        if done.contains(&way) {
            continue;
        }
        let (tag, name): (u64, String) = sqlx::query_as(
            "SELECT w.tag_id, t.name FROM optin_ways w JOIN tags t ON t.id = w.tag_id WHERE w.id = ?",
        )
        .bind(way)
        .fetch_one(&mut *c)
        .await?;
        let users: Vec<u64> = sqlx::query_scalar("SELECT id FROM optin_ways WHERE tag_id = ?")
            .bind(tag)
            .fetch_all(&mut *c)
            .await?;
        if users.iter().all(|w| ids.contains(w)) {
            // Only the chosen forms use the tag: it moves with its entries.
            block_tag_in_use(c, r, tag, &name).await?;
            if r.blocked() {
                return Ok(());
            }
            transfer_tag(c, r, tag, &name).await?;
            done.extend(users);
        } else {
            let dest = tag_at_target(c, r, tag).await?;
            r.preview.changes.push(format!(
                "Der Tag „{name}“ bleibt mit seinen Einträgen bei „{}“, weil ihn auch andere Formulare nutzen.",
                r.preview.source
            ));
            move_way(c, r, way, dest).await?;
            done.insert(way);
        }
    }
    Ok(())
}

/// Photos a send shows: moved along; copied when another send of the old customer shows them too.
async fn move_photos(
    c: &mut MySqlConnection,
    r: &mut Run,
    campaign: u64,
    moving: &[u64],
) -> Result<(), StoreError> {
    // nl-frei: `superadmin_gate`
    let body: String = sqlx::query_scalar(
        "SELECT CONCAT(body_text, ' ', COALESCE(body_html, '')) FROM campaigns WHERE id = ?",
    )
    .bind(campaign)
    .fetch_one(&mut *c)
    .await?;
    // The token alone: the link may have any of its forms (`/media/`, `/fotos/`, the customer's address).
    let tokens: Vec<String> = sqlx::query_scalar(
        "SELECT token FROM media WHERE customer_id = ? AND LOCATE(token, ?) > 0 ORDER BY token",
    )
    .bind(r.source)
    .bind(&body)
    .fetch_all(&mut *c)
    .await?;
    for token in tokens {
        // nl-frei: `superadmin_gate`
        let elsewhere: Vec<u64> = sqlx::query_scalar(
            "SELECT id FROM campaigns WHERE mandant_id = ? AND (LOCATE(?, body_text) > 0 \
             OR LOCATE(?, COALESCE(body_html, '')) > 0)",
        )
        .bind(r.source)
        .bind(&token)
        .bind(&token)
        .fetch_all(&mut *c)
        .await?;
        r.touch("photo", &token);
        if elsewhere.iter().all(|id| moving.contains(id)) {
            sqlx::query("UPDATE media SET customer_id = ? WHERE token = ? AND customer_id = ?")
                .bind(r.target)
                .bind(&token)
                .bind(r.source)
                .execute(&mut *c)
                .await?;
            continue;
        }
        let copy = crate::links::new_token();
        let copied = sqlx::query(
            // The copy happens within the database (storage "db"); another storage copies its object here.
            "INSERT INTO media (customer_id, token, filename, mime, bytes, width, height, original_bytes, \
             first_frame_only, alt_text, data, created_at) SELECT ?, ?, filename, mime, bytes, width, height, \
             original_bytes, first_frame_only, alt_text, data, created_at FROM media \
             WHERE token = ? AND customer_id = ?",
        )
        .bind(r.target)
        .bind(&copy)
        .bind(&token)
        .bind(r.source)
        .execute(&mut *c)
        .await?
        .rows_affected();
        if copied > 0 {
            // nl-frei: `superadmin_gate`
            sqlx::query(
                "UPDATE campaigns SET body_text = REPLACE(body_text, ?, ?), body_html = REPLACE(body_html, ?, ?) \
                 WHERE id = ?",
            )
            .bind(&token)
            .bind(&copy)
            .bind(&token)
            .bind(&copy)
            .bind(campaign)
            .execute(&mut *c)
            .await?;
        }
    }
    Ok(())
}

pub(super) async fn campaigns(
    c: &mut MySqlConnection,
    r: &mut Run,
    ids: &[u64],
) -> Result<(), StoreError> {
    remember_tag_names(c, r.source).await?;
    join_link_groups(c, r.source, r.target).await?;
    let (list, _) = newsletter_of(c, r.target, None).await?;
    let server: Option<u64> = sqlx::query_scalar(
        "SELECT id FROM customer_mailservers WHERE customer_id = ? AND is_default",
    )
    .bind(r.target)
    .fetch_optional(&mut *c)
    .await?;
    let (mut drafts, mut done) = (0, 0);
    for &id in ids {
        // nl-frei: `superadmin_gate`
        let (subject, status, tag_id): (String, String, Option<u64>) =
            sqlx::query_as("SELECT subject, status, tag_id FROM campaigns WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *c)
                .await?;
        r.touch("campaign", format!("{id}:{status}"));
        if status != "draft" && status != "done" {
            r.preview.blocked.push(format!(
                "Der Versand „{subject}“ ist freigegeben, läuft oder ist angehalten. Bitte warten Sie, bis er \
                 fertig ist."
            ));
            continue;
        }
        if status == "draft" && tag_id.is_some() {
            // The draft keeps its choice by name; a missing tag would widen it to everyone.
            let mut mapped = Vec::new();
            let mut missing = Vec::new();
            for (tag, bucket) in selected_tags(c, id).await? {
                // A tag that already moved along (whole newsletter) is found by its successor.
                let found: Option<u64> = sqlx::query_scalar(
                    "SELECT t.id FROM tags t WHERE t.mandant_id = ? AND (t.id = ? \
                     OR t.name = (SELECT name FROM tags WHERE id = ?) \
                     OR t.id IN (SELECT new_tag_id FROM moved_tags WHERE old_tag_id = ?)) LIMIT 1",
                )
                .bind(r.target)
                .bind(tag)
                .bind(tag)
                .bind(tag)
                .fetch_optional(&mut *c)
                .await?;
                match found {
                    Some(new) => mapped.push((new, bucket)),
                    None => {
                        let name: Option<String> =
                            sqlx::query_scalar("SELECT name FROM tags WHERE id = ?")
                                .bind(tag)
                                .fetch_optional(&mut *c)
                                .await?;
                        missing.push(name.unwrap_or_else(|| "gelöscht".into()));
                    }
                }
            }
            if !missing.is_empty() {
                r.preview.blocked.push(format!(
                    "Der Entwurf „{subject}“ ist an den Tag „{}“ gerichtet, den es bei „{}“ nicht gibt. Legen Sie ihn \
                     dort an oder wählen Sie im Entwurf andere Empfänger.",
                    missing.join("“, „"),
                    r.preview.target
                ));
                continue;
            }
            if tag_id == Some(0) {
                sqlx::query("DELETE FROM campaign_tags WHERE campaign_id = ?")
                    .bind(id)
                    .execute(&mut *c)
                    .await?;
                for (tag, bucket) in &mapped {
                    sqlx::query(
                        "INSERT IGNORE INTO campaign_tags (campaign_id, tag_id, bucket) VALUES (?, ?, ?)",
                    )
                    .bind(id)
                    .bind(tag)
                    .bind(bucket)
                    .execute(&mut *c)
                    .await?;
                }
            } else if let Some((first, _)) = mapped.first() {
                // nl-frei: `superadmin_gate`
                sqlx::query("UPDATE campaigns SET tag_id = ? WHERE id = ?")
                    .bind(first)
                    .bind(id)
                    .execute(&mut *c)
                    .await?;
            }
        }
        move_photos(c, r, id, ids).await?;
        // nl-frei: `superadmin_gate`
        sqlx::query(
            "UPDATE campaigns SET mandant_id = ?, newsletter_id = ?, mailserver_id = ? WHERE id = ?",
        )
        .bind(r.target)
        .bind(list)
        .bind(if status == "draft" { server } else { None })
        .bind(id)
        .execute(&mut *c)
        .await?;
        // Addresses in the report stay with the old customer, the numbers move.
        // nl-frei: `superadmin_gate`
        sqlx::query(
            "UPDATE deliveries d JOIN contacts p ON p.id = d.contact_id SET d.contact_id = NULL \
             WHERE d.campaign_id = ? AND p.mandant_id <> ?",
        )
        .bind(id)
        .bind(r.target)
        .execute(&mut *c)
        .await?;
        if status == "draft" {
            drafts += 1;
        } else {
            done += 1;
        }
        r.names.push(subject);
    }
    if drafts > 0 {
        r.preview.moves.push(format!(
            "{}.",
            counted(
                drafts,
                "Entwurf mit seinen Fotos",
                "Entwürfe mit ihren Fotos"
            )
        ));
        r.preview.changes.push(format!(
            "Entwürfe nutzen den Standard-Mailserver von „{}“ und brauchen eine neue Test-Mail.",
            r.preview.target
        ));
        // nl-frei: `superadmin_gate`
        let q = format!(
            "UPDATE campaigns SET tested_hash = NULL, test_code = NULL WHERE status = 'draft' AND mandant_id = ? \
             AND id IN ({})",
            marks(ids)
        );
        let mut q = sqlx::query(AssertSqlSafe(q)).bind(r.target);
        for id in ids {
            q = q.bind(id);
        }
        q.execute(&mut *c).await?;
    }
    if done > 0 {
        r.preview.moves.push(format!(
            "{}. Die Adressen im Bericht bleiben bei „{}“.",
            counted(
                done,
                "Versand mit Zahlen und Fotos",
                "Versände mit Zahlen und Fotos"
            ),
            r.preview.source
        ));
    }
    Ok(())
}

pub(super) async fn mail_servers(
    c: &mut MySqlConnection,
    r: &mut Run,
    ids: &[u64],
) -> Result<(), StoreError> {
    for &id in ids {
        let (name, standard): (String, bool) =
            sqlx::query_as(
                // Shared servers belong to no customer and cannot be assigned.
                "SELECT bezeichnung, standard IS NOT NULL FROM mailserver WHERE id = ? AND mandant_id IS NOT NULL",
            )
                .bind(id)
                .fetch_one(&mut *c)
                .await?;
        r.touch("mail_server", id);
        if standard && r.source == FIRST_CUSTOMER {
            r.preview.blocked.push(format!(
                "„{name}“ verschickt die Anmelde-Mails der Verwaltung. Legen Sie bei „{}“ zuerst einen anderen \
                 Mailserver als Standard fest.",
                r.preview.source
            ));
            continue;
        }
        // nl-frei: `superadmin_gate`
        let active: Vec<String> = sqlx::query_scalar(
            "SELECT subject FROM campaigns WHERE mailserver_id = ? AND status IN ('approved', 'sending', 'paused') \
             ORDER BY subject",
        )
        .bind(id)
        .fetch_all(&mut *c)
        .await?;
        if !active.is_empty() {
            r.preview.blocked.push(format!(
                "Ein freigegebener Versand nutzt „{name}“: „{}“. Bitte warten Sie, bis er fertig ist.",
                active.join("“, „")
            ));
            continue;
        }
        let target_has_standard: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM mailserver WHERE mandant_id = ? AND standard = 1",
        )
        .bind(r.target)
        .fetch_one(&mut *c)
        .await?;
        let new = free_name(c, "mailserver", "bezeichnung", r.target, &name, 100).await?;
        sqlx::query(
            "UPDATE mailserver SET mandant_id = ?, bezeichnung = ?, standard = ? WHERE id = ?",
        )
        .bind(r.target)
        .bind(&new)
        .bind((target_has_standard == 0).then_some(1u8))
        .bind(id)
        .execute(&mut *c)
        .await?;
        if standard {
            sqlx::query(
                "UPDATE mailserver SET standard = 1 WHERE mandant_id = ? ORDER BY id LIMIT 1",
            )
            .bind(r.source)
            .execute(&mut *c)
            .await?;
        }
        // nl-frei: `superadmin_gate`
        let drafts = sqlx::query(
            "UPDATE campaigns SET mailserver_id = IF(status = 'done', NULL, \
             (SELECT m.id FROM customer_mailservers m WHERE m.customer_id = ? AND m.is_default)), tested_hash = NULL, \
             test_code = NULL WHERE mailserver_id = ? AND mandant_id <> ?",
        )
        .bind(r.source)
        .bind(id)
        .bind(r.target)
        .execute(&mut *c)
        .await?
        .rows_affected();
        sqlx::query("UPDATE newsletters SET mailserver_id = NULL WHERE mailserver_id = ? AND mandant_id <> ?")
            .bind(id)
            .bind(r.target)
            .execute(&mut *c)
            .await?;
        r.preview.moves.push(format!(
            "Mailserver „{name}“ mit Zugangsdaten, Absender und Versandgrenzen."
        ));
        if drafts > 0 {
            r.preview.changes.push(format!(
                "Entwürfe und Versände von „{}“, die ihn nicht mehr nutzen, sondern den Standard-Mailserver: {drafts}.",
                r.preview.source
            ));
            r.preview.warnings.push(
                "Die Mailserver-Wahl der Entwürfe kommt durch Zurückweisen nicht wieder.".into(),
            );
        }
        if target_has_standard > 0 {
            r.preview.changes.push(format!(
                "Bei „{}“ bleibt der bisherige Standard; dieser kommt als weiterer dazu.",
                r.preview.target
            ));
        }
        if new != name {
            r.preview.existing.push(format!(
                "„{name}“ gibt es beim Ziel schon: Der zugewiesene heißt dort „{new}“."
            ));
            r.preview
                .warnings
                .push("Die Bezeichnung mit „(2)“ bleibt beim Zurückweisen.".into());
        }
        r.names.push(name);
    }
    Ok(())
}

pub(super) async fn domain(c: &mut MySqlConnection, r: &mut Run) -> Result<(), StoreError> {
    let (mode, url): (String, Option<String>) =
        sqlx::query_as("SELECT link_mode, link_url FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(r.source)
            .fetch_one(&mut *c)
            .await?;
    let host = url
        .as_deref()
        .filter(|_| mode == "subdomain")
        .and_then(|u| url::Url::parse(u).ok())
        .and_then(|u| u.host_str().map(String::from));
    let (Some(url), Some(host)) = (url, host) else {
        r.preview.blocked.push(format!(
            "„{}“ hat keine eigene Adresse in E-Mails.",
            r.preview.source
        ));
        return Ok(());
    };
    let previous: Option<String> =
        sqlx::query_scalar("SELECT link_url FROM mandanten WHERE id = ?")
            .bind(r.target)
            .fetch_one(&mut *c)
            .await?;
    sqlx::query(
        "UPDATE mandanten t JOIN mandanten s ON s.id = ? SET t.link_mode = s.link_mode, t.link_url = s.link_url, \
         t.link_checked_at = s.link_checked_at WHERE t.id = ?",
    )
    .bind(r.source)
    .bind(r.target)
    .execute(&mut *c)
    .await?;
    sqlx::query(
        "UPDATE mandanten SET link_mode = 'system', link_url = NULL, link_checked_at = NULL WHERE id = ?",
    )
    .bind(r.source)
    .execute(&mut *c)
    .await?;
    sqlx::query("UPDATE customer_hosts SET mandant_id = ? WHERE host = ? AND mandant_id = ?")
        .bind(r.target)
        .bind(&host)
        .bind(r.source)
        .execute(&mut *c)
        .await?;
    join_link_groups(c, r.source, r.target).await?;
    r.preview.moves.push(format!(
        "Die Adresse {host}. Links in älteren Mails bleiben gültig."
    ));
    r.preview.changes.push(format!(
        "„{}“ nutzt wieder die Adresse des Newsletter-Systems.",
        r.preview.source
    ));
    if let Some(previous) = previous.filter(|p| !p.is_empty()) {
        r.preview.existing.push(format!(
            "„{}“ hat schon {previous}: Neue Mails nutzen die zugewiesene Adresse, die bisherige bleibt dort \
             eingetragen.",
            r.preview.target
        ));
    }
    r.touch("domain", &url);
    r.names.push(host);
    Ok(())
}

pub(super) async fn website_connection(
    c: &mut MySqlConnection,
    r: &mut Run,
) -> Result<(), StoreError> {
    let has = |id: u64| {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM mandanten WHERE id = ? AND COALESCE(website_schluessel, '') <> ''",
        )
        .bind(id)
    };
    if has(r.source).fetch_one(&mut *c).await? == 0 {
        r.preview.blocked.push(format!(
            "„{}“ hat keine Website-Anbindung.",
            r.preview.source
        ));
        return Ok(());
    }
    let replaced = has(r.target).fetch_one(&mut *c).await? > 0;
    sqlx::query(
        "UPDATE mandanten t JOIN mandanten s ON s.id = ? SET t.website_schluessel = s.website_schluessel, \
         t.turnstile_secret = s.turnstile_secret WHERE t.id = ?",
    )
    .bind(r.source)
    .bind(r.target)
    .execute(&mut *c)
    .await?;
    sqlx::query(
        "UPDATE mandanten SET website_schluessel = NULL, turnstile_secret = NULL WHERE id = ?",
    )
    .bind(r.source)
    .execute(c)
    .await?;
    r.preview
        .moves
        .push("Website-Schlüssel und Bot-Schutz-Schlüssel.".into());
    r.preview.changes.push(format!(
        "Anmeldungen der angebundenen Website gehen danach an „{}“. Formulare, die bei „{}“ bleiben, nimmt sie \
         nicht mehr an.",
        r.preview.target, r.preview.source
    ));
    if replaced {
        r.preview.existing.push(format!(
            "„{}“ hat schon eine Website-Anbindung: Sie wird ersetzt, jene Website muss neu eingerichtet werden.",
            r.preview.target
        ));
        r.preview
            .warnings
            .push("Die ersetzte Anbindung des Ziels ist danach gelöscht.".into());
    }
    Ok(())
}

/// Everything of the customer's one newsletter into the newsletter of the target.
pub(super) async fn newsletter(
    c: &mut MySqlConnection,
    r: &mut Run,
    q: &Request,
) -> Result<(), StoreError> {
    let [id] = q.ids[..] else {
        return Err(state("Bitte genau einen Newsletter wählen."));
    };
    if crate::newsletter::hat_mehrere(c, r.source).await? {
        r.preview.blocked.push(format!(
            "„{}“ hat mehrere Newsletter. Dann lässt sich keiner als Ganzes zuweisen.",
            r.preview.source
        ));
        return Ok(());
    }
    let name: String = sqlx::query_scalar("SELECT name FROM newsletters WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *c)
        .await?;
    let (list, list_name) = newsletter_of(c, r.target, q.target_newsletter).await?;
    // nl-frei: `superadmin_gate`
    let active: Vec<String> = sqlx::query_scalar(
        "SELECT subject FROM campaigns WHERE mandant_id = ? AND status IN ('approved', 'sending', 'paused') \
         ORDER BY subject",
    )
    .bind(r.source)
    .fetch_all(&mut *c)
    .await?;
    if !active.is_empty() {
        r.preview.blocked.push(format!(
            "Ein Versand ist freigegeben, läuft oder ist angehalten: „{}“. Bitte warten Sie, bis er fertig ist.",
            active.join("“, „")
        ));
        return Ok(());
    }
    remember_tag_names(c, r.source).await?;
    join_link_groups(c, r.source, r.target).await?;
    // Order matters: tags and forms first, then the people, then the sends that refer to both.
    let tags: Vec<u64> = sqlx::query_scalar("SELECT id FROM tags WHERE mandant_id = ? ORDER BY id")
        .bind(r.source)
        .fetch_all(&mut *c)
        .await?;
    for tag in &tags {
        let ways: Vec<u64> = sqlx::query_scalar("SELECT id FROM optin_ways WHERE tag_id = ?")
            .bind(tag)
            .fetch_all(&mut *c)
            .await?;
        let dest = move_tag_row(c, r, *tag).await?;
        for way in ways {
            move_way(c, r, way, dest).await?;
        }
    }
    // nl-frei: `superadmin_gate`
    let people: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM contacts WHERE mandant_id = ? ORDER BY id")
            .bind(r.source)
            .fetch_all(&mut *c)
            .await?;
    move_contacts(c, r, &people, list, true).await?;
    // nl-frei: `superadmin_gate`
    let sends: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM campaigns WHERE mandant_id = ? ORDER BY id")
            .bind(r.source)
            .fetch_all(&mut *c)
            .await?;
    if !sends.is_empty() {
        campaigns(c, r, &sends).await?;
    }
    r.preview.needs_consent = true;
    r.preview.confirm_name = Some(r.preview.source.clone());
    r.names.push(name.clone());
    r.preview.moves.insert(
        0,
        format!(
            "{} Empfänger, {} und alle Formulare, Entwürfe und Versände in den Newsletter „{list_name}“.",
            people.len(),
            counted(tags.len(), "Tag", "Tags")
        ),
    );
    r.preview.changes.push(format!(
        "Es gelten Name, Texte und Einstellungen von „{list_name}“. „{}“ behält den leeren Newsletter „{name}“.",
        r.preview.source
    ));
    r.preview.warnings.push(
        "Zusammengeführte Newsletter lassen sich durch Zurückweisen nicht wieder trennen.".into(),
    );
    r.names = vec![name];
    Ok(())
}

/// "1 Entwurf …", "3 Entwürfe …".
fn counted<N: std::fmt::Display + PartialEq + From<u8>>(n: N, one: &str, many: &str) -> String {
    let word = if n == N::from(1) { one } else { many };
    format!("{n} {word}")
}

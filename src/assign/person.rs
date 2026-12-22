//! Persons. Roles are the same for every newsletter, so only a person's access moves.

use super::*;
use crate::benutzer::{membership, verwalter_zahl};

/// Text for every case in which a customer would be left without anyone who manages users.
const LAST_MANAGER: &str = "Danach gäbe es beim alten Newsletter niemanden mehr, der Personen verwalten darf. Geben Sie \
                            dort zuerst jemand anderem dieses Recht.";

/// The customer the person leaves: as asked, otherwise the only one.
pub(super) async fn source(c: &mut MySqlConnection, q: &Request) -> Result<u64, StoreError> {
    let customers: Vec<u64> =
        sqlx::query_scalar("SELECT newsletter_id FROM newsletter_members WHERE user_id = ?")
            .bind(q.ids[0])
            .fetch_all(c)
            .await?;
    match q.source_customer {
        Some(s) if customers.contains(&s) => Ok(s),
        Some(_) => Err(state("Die Person gehört nicht zu diesem Newsletter.")),
        None if customers.len() == 1 => Ok(customers[0]),
        None => Err(state(
            "Die Person gehört zu mehreren Newslettern. Bitte angeben, von welchem sie wechselt.",
        )),
    }
}

/// Roles held for the newsletter itself.
async fn roles_of(
    c: &mut MySqlConnection,
    customer: u64,
    user: u64,
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT r.name FROM roles r JOIN access_grants a ON a.role_id = r.id \
         WHERE a.newsletter_id = ? AND a.user_id = ? ORDER BY r.name",
    )
    .bind(customer)
    .bind(user)
    .fetch_all(c)
    .await?)
}

/// The newsletter group through which the person has access to the newsletter, if any.
async fn group_of_access(
    c: &mut MySqlConnection,
    customer: u64,
    user: u64,
) -> Result<Option<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT g.name FROM newsletter_access a JOIN newsletter_groups g ON g.id = a.newsletter_group_id \
         WHERE a.newsletter_id = ? AND a.user_id = ? LIMIT 1",
    )
    .bind(customer)
    .bind(user)
    .fetch_optional(c)
    .await?)
}

pub(super) async fn person(
    c: &mut MySqlConnection,
    r: &mut Run,
    q: &Request,
) -> Result<(), StoreError> {
    let [user] = q.ids[..] else {
        return Err(state("Bitte genau eine Person wählen."));
    };
    let (name, blocked, all): (String, bool, bool) = sqlx::query_as(
        "SELECT name, disabled_at IS NOT NULL, superadmin <> 0 FROM users WHERE id = ? FOR UPDATE",
    )
    .bind(user)
    .fetch_optional(&mut *c)
    .await?
    .ok_or(StoreError::NotFound)?;
    if all {
        r.preview.blocked.push(format!(
            "{name} verwaltet alle Newsletter und braucht keine Zuordnung."
        ));
        return Ok(());
    }
    if blocked {
        r.preview.blocked.push(format!(
            "Der Zugang von {name} ist gesperrt. Entsperren Sie ihn zuerst auf der Seite der Person."
        ));
        return Ok(());
    }
    let member: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM newsletter_members WHERE user_id = ? AND newsletter_id = ?",
    )
    .bind(user)
    .bind(r.target)
    .fetch_one(&mut *c)
    .await?;
    if let Some(group) = group_of_access(c, r.source, user).await? {
        r.preview.blocked.push(format!(
            "{name} hat bei „{}“ Zugriff über die Gruppe „{group}“. Entziehen Sie ihn zuerst bei der Gruppe.",
            r.preview.source
        ));
        return Ok(());
    }
    let mut roles = roles_of(c, r.target, user).await?;
    for id in &q.role_ids {
        let role: String = sqlx::query_scalar("SELECT name FROM roles WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *c)
            .await?
            .ok_or_else(|| state("Diese Rolle gibt es nicht."))?;
        if !roles.contains(&role) {
            roles.push(role);
        }
    }
    if roles.is_empty() && group_of_access(c, r.target, user).await?.is_none() {
        r.preview.blocked.push(
            "Bitte mindestens eine Rolle beim neuen Newsletter wählen, sonst darf die Person dort nichts.".into(),
        );
        return Ok(());
    }
    let dropped = roles_of(c, r.source, user).await?;
    let managers = verwalter_zahl(c, r.source).await?;
    let names: Vec<&str> = roles.iter().map(String::as_str).collect();
    membership(c, r.target, user, &names).await?;
    membership(c, r.source, user, &[]).await?;
    sqlx::query("DELETE FROM mandant_mitglieder WHERE user_id = ? AND mandant_id = ?")
        .bind(user)
        .bind(r.source)
        .execute(&mut *c)
        .await?;
    if managers > 0 && verwalter_zahl(c, r.source).await? == 0 {
        r.preview.blocked.push(LAST_MANAGER.into());
        return Ok(());
    }
    r.preview.moves.push(format!(
        "{name} mit Anmeldung (Passwort, Passkeys, Geräte): gehört dann zu „{}“ statt zu „{}“.",
        r.preview.target, r.preview.source
    ));
    r.preview.changes.push(format!(
        "Rollen beim neuen Newsletter: {}.",
        roles.join(", ")
    ));
    if !dropped.is_empty() {
        r.preview.changes.push(format!(
            "Die Rollen beim alten Newsletter entfallen: {}.",
            dropped.join(", ")
        ));
        r.preview
            .warnings
            .push("Die früheren Rollen kommen durch Zurückweisen nicht wieder.".into());
        r.notes
            .push(format!("entfallene Rollen: {}", dropped.join(", ")));
    }
    if member > 0 {
        r.preview.existing.push(format!(
            "{name} gehört schon zu „{}“: Nur die alte Zuordnung endet.",
            r.preview.target
        ));
    } else {
        r.preview
            .changes
            .push("Die Person bekommt eine Hinweis-Mail.".into());
    }
    r.touch("member", member);
    r.names.push(name);
    Ok(())
}

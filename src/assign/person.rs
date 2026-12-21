//! Persons and groups.

use super::*;
use crate::benutzer::{mitgliedschaft, verwalter_zahl};

/// Text for every case in which a customer would be left without anyone who manages users.
const LAST_MANAGER: &str = "Danach gäbe es beim alten Newsletter niemanden mehr, der Personen verwalten darf. Geben Sie \
                            dort zuerst jemand anderem dieses Recht.";

/// The customer the person leaves: as asked, otherwise the only one.
pub(super) async fn source(c: &mut MySqlConnection, q: &Request) -> Result<u64, StoreError> {
    let customers: Vec<u64> =
        sqlx::query_scalar("SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ?")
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

async fn groups_of(
    c: &mut MySqlConnection,
    customer: u64,
    user: u64,
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT g.name FROM user_groups g JOIN user_group_members m ON m.group_id = g.id \
         WHERE g.mandant_id = ? AND m.user_id = ? ORDER BY g.name",
    )
    .bind(customer)
    .bind(user)
    .fetch_all(c)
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
        "SELECT COUNT(*) FROM mandant_mitglieder WHERE user_id = ? AND mandant_id = ?",
    )
    .bind(user)
    .bind(r.target)
    .fetch_one(&mut *c)
    .await?;
    let mut groups = groups_of(c, r.target, user).await?;
    for id in &q.group_ids {
        let group: String =
            sqlx::query_scalar("SELECT name FROM user_groups WHERE id = ? AND mandant_id = ?")
                .bind(id)
                .bind(r.target)
                .fetch_optional(&mut *c)
                .await?
                .ok_or_else(|| state("Diese Gruppe gibt es beim Zielkunden nicht."))?;
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    if groups.is_empty() {
        r.preview.blocked.push(
            "Bitte mindestens eine Gruppe beim neuen Newsletter wählen, sonst darf die Person dort nichts.".into(),
        );
        return Ok(());
    }
    let dropped = groups_of(c, r.source, user).await?;
    let managers = verwalter_zahl(c, r.source).await?;
    let names: Vec<&str> = groups.iter().map(String::as_str).collect();
    mitgliedschaft(c, r.target, user, &names).await?;
    mitgliedschaft(c, r.source, user, &[]).await?;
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
        "Gruppen beim neuen Newsletter: {}.",
        groups.join(", ")
    ));
    if !dropped.is_empty() {
        r.preview.changes.push(format!(
            "Die Gruppen beim alten Newsletter entfallen: {}.",
            dropped.join(", ")
        ));
        r.preview
            .warnings
            .push("Die früheren Gruppen kommen durch Zurückweisen nicht wieder.".into());
        r.notes
            .push(format!("entfallene Gruppen: {}", dropped.join(", ")));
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

pub(super) async fn group(
    c: &mut MySqlConnection,
    r: &mut Run,
    q: &Request,
) -> Result<(), StoreError> {
    let managers = verwalter_zahl(c, r.source).await?;
    for &id in &q.ids {
        let (name, all_newsletters): (String, bool) =
            sqlx::query_as("SELECT name, alle_newsletter <> 0 FROM user_groups WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *c)
                .await?;
        let new = free_name(c, "user_groups", "name", r.target, &name, 64).await?;
        let members: Vec<(u64, String)> = sqlx::query_as(
            "SELECT u.id, u.name FROM users u JOIN user_group_members m ON m.user_id = u.id \
             WHERE m.group_id = ? ORDER BY u.name, u.id",
        )
        .bind(id)
        .fetch_all(&mut *c)
        .await?;
        sqlx::query("UPDATE user_groups SET mandant_id = ?, name = ? WHERE id = ?")
            .bind(r.target)
            .bind(&new)
            .bind(id)
            .execute(&mut *c)
            .await?;
        let dropped = sqlx::query("DELETE FROM gruppe_newsletter WHERE group_id = ?")
            .bind(id)
            .execute(&mut *c)
            .await?
            .rows_affected();
        r.preview
            .moves
            .push(format!("Gruppe „{name}“ mit ihren Rechten."));
        if new != name {
            r.preview.existing.push(format!(
                "Eine Gruppe „{name}“ gibt es beim Ziel schon: Die zugewiesene heißt dort „{new}“."
            ));
        }
        if !all_newsletters || dropped > 0 {
            r.preview.changes.push(format!(
                "Die Newsletter-Auswahl der Gruppe „{name}“ entfällt. Bitte beim neuen Newsletter neu wählen."
            ));
            r.preview.warnings.push(
                "Die Newsletter-Auswahl der Gruppe kommt durch Zurückweisen nicht wieder.".into(),
            );
        }
        let list: Vec<&str> = members.iter().map(|m| m.1.as_str()).collect();
        if !members.is_empty() {
            if q.include_members {
                r.preview.changes.push(format!(
                    "{} gehören dann auch zu „{}“.",
                    list.join(", "),
                    r.preview.target
                ));
                for (user, _) in &members {
                    sqlx::query(
                        "INSERT IGNORE INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)",
                    )
                    .bind(r.target)
                    .bind(user)
                    .execute(&mut *c)
                    .await?;
                }
            } else {
                r.preview.changes.push(format!(
                    "{} verlieren diese Gruppe, sofern sie nicht schon zu „{}“ gehören.",
                    list.join(", "),
                    r.preview.target
                ));
                sqlx::query(
                    "DELETE FROM user_group_members WHERE group_id = ? AND user_id NOT IN \
                     (SELECT user_id FROM mandant_mitglieder WHERE mandant_id = ?)",
                )
                .bind(id)
                .bind(r.target)
                .execute(&mut *c)
                .await?;
                r.preview.warnings.push(
                    "Die Mitglieder der Gruppe kommen durch Zurückweisen nicht wieder.".into(),
                );
            }
        }
        for (user, _) in &members {
            r.touch("group_member", format!("{id}:{user}"));
        }
        r.names.push(name);
    }
    if managers > 0 && verwalter_zahl(c, r.source).await? == 0 {
        r.preview.blocked.push(LAST_MANAGER.into());
    }
    Ok(())
}

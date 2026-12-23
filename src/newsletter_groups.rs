//! Newsletter groups (card 3BAF0BDA, step 1): the operator sorts newsletters into groups, one level, a name only.
//! A newsletter is in at most one group. Deleting a group deletes no newsletter.

use crate::benutzer::protokollieren;
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Group {
    pub id: u64,
    pub name: String,
    /// How many newsletters are in it.
    pub newsletters: i64,
    /// Names of the people with a role for the whole group; they lose it when the group is deleted.
    #[sqlx(skip)]
    pub people: Vec<String>,
}

/// All groups by name, with the number of newsletters in each.
pub async fn list(st: &Store) -> Result<Vec<Group>, StoreError> {
    let mut groups: Vec<Group> = sqlx::query_as(
        "SELECT g.id, g.name, COUNT(m.id) AS newsletters FROM newsletter_groups g \
         LEFT JOIN mandanten m ON m.newsletter_group_id = g.id GROUP BY g.id, g.name ORDER BY g.name",
    )
    .fetch_all(st.pool())
    .await?;
    for g in &mut groups {
        g.people = sqlx::query_scalar(
            "SELECT u.name FROM users u WHERE u.id IN \
             (SELECT a.user_id FROM access_grants a WHERE a.newsletter_group_id = ?) ORDER BY u.name, u.id",
        )
        .bind(g.id)
        .fetch_all(st.pool())
        .await?;
    }
    Ok(groups)
}

/// The group of every newsletter that is in one: newsletter id to (group id, group name).
pub async fn of_newsletters(st: &Store) -> Result<HashMap<u64, (u64, String)>, StoreError> {
    let rows: Vec<(u64, u64, String)> = sqlx::query_as(
        "SELECT m.id, g.id, g.name FROM mandanten m JOIN newsletter_groups g ON g.id = m.newsletter_group_id",
    )
    .fetch_all(st.pool())
    .await?;
    Ok(rows.into_iter().map(|(m, g, n)| (m, (g, n))).collect())
}

fn check_name(name: &str) -> Result<String, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(StoreError::State(
            "Bitte einen Namen für die Gruppe (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    Ok(name.to_string())
}

fn taken(e: sqlx::Error) -> StoreError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            StoreError::State("Eine Gruppe mit diesem Namen gibt es schon.".into())
        }
        _ => e.into(),
    }
}

/// The newsletter a group change is logged under: the first one (the log is kept per newsletter).
pub(crate) async fn log_newsletter(st: &Store) -> Result<u64, StoreError> {
    Ok(sqlx::query_scalar("SELECT MIN(id) FROM mandanten")
        .fetch_one(st.pool())
        .await?)
}

pub async fn create(
    st: &Store,
    name: &str,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let name = check_name(name)?;
    let id = sqlx::query("INSERT INTO newsletter_groups (name) VALUES (?)")
        .bind(&name)
        .execute(st.pool())
        .await
        .map_err(taken)?
        .last_insert_id();
    protokollieren(
        st.pool(),
        log_newsletter(st).await?,
        by,
        way,
        "newsletter_group.create",
        ("newsletter_group", Some(id)),
        &name,
        now,
    )
    .await?;
    Ok(id)
}

pub async fn rename(
    st: &Store,
    id: u64,
    name: &str,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = check_name(name)?;
    let done = sqlx::query("UPDATE newsletter_groups SET name = ? WHERE id = ?")
        .bind(&name)
        .bind(id)
        .execute(st.pool())
        .await
        .map_err(taken)?;
    // Renaming to the same name changes no row; the group must still exist.
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM newsletter_groups WHERE id = ?")
        .bind(id)
        .fetch_one(st.pool())
        .await?;
    if exists == 0 && done.rows_affected() == 0 {
        return Err(StoreError::NotFound);
    }
    protokollieren(
        st.pool(),
        log_newsletter(st).await?,
        by,
        way,
        "newsletter_group.rename",
        ("newsletter_group", Some(id)),
        &name,
        now,
    )
    .await?;
    Ok(())
}

/// What moving a newsletter into `group` (or out of its group) changes for people: who gets access to it and who
/// loses it, each as „Name (Roles)“. Who manages all newsletters is never named: nothing changes for them.
#[derive(Debug, serde::Serialize)]
pub struct AccessChange {
    pub gain: Vec<String>,
    pub lose: Vec<String>,
}

pub async fn access_change(
    st: &Store,
    newsletter: u64,
    group: Option<u64>,
) -> Result<AccessChange, StoreError> {
    // Who holds a role for the new group and cannot see the newsletter yet.
    let gain = sqlx::query_scalar(
        "SELECT CAST(CONCAT(u.name, ' (', GROUP_CONCAT(r.name ORDER BY r.name SEPARATOR ', '), ')') AS CHAR) \
         FROM access_grants a JOIN users u ON u.id = a.user_id JOIN roles r ON r.id = a.role_id \
         WHERE a.newsletter_group_id = ? AND u.superadmin = 0 AND u.id NOT IN \
           (SELECT v.user_id FROM newsletter_access v WHERE v.newsletter_id = ?) \
         GROUP BY u.id, u.name ORDER BY u.name, u.id",
    )
    .bind(group)
    .bind(newsletter)
    .fetch_all(st.pool())
    .await?;
    // Who sees it through the present group only and has no role for the new one.
    let lose = sqlx::query_scalar(
        "SELECT CAST(CONCAT(u.name, ' (', GROUP_CONCAT(r.name ORDER BY r.name SEPARATOR ', '), ')') AS CHAR) \
         FROM mandanten m JOIN access_grants a ON a.newsletter_group_id = m.newsletter_group_id \
         JOIN users u ON u.id = a.user_id JOIN roles r ON r.id = a.role_id \
         WHERE m.id = ? AND u.superadmin = 0 AND NOT EXISTS (SELECT 1 FROM access_grants k \
           WHERE k.user_id = u.id AND (k.newsletter_id = m.id OR k.newsletter_group_id = ?)) \
         GROUP BY u.id, u.name ORDER BY u.name, u.id",
    )
    .bind(newsletter)
    .bind(group)
    .fetch_all(st.pool())
    .await?;
    Ok(AccessChange { gain, lose })
}

/// Subscribed addresses of a newsletter and the people with a role for it (directly or through its group).
pub async fn counts(st: &Store, newsletter: u64) -> Result<(i64, i64), StoreError> {
    Ok(sqlx::query_as(
        // nl-frei: `superadmin_gate` (both callers ask only for who manages all newsletters), whole-newsletter numbers
        "SELECT (SELECT COUNT(*) FROM contacts WHERE mandant_id = ? AND status = 'subscribed'), \
           (SELECT COUNT(DISTINCT v.user_id) FROM newsletter_access v JOIN users u ON u.id = v.user_id \
            WHERE v.newsletter_id = ? AND u.superadmin = 0)",
    )
    .bind(newsletter)
    .bind(newsletter)
    .fetch_one(st.pool())
    .await?)
}

/// Names of the newsletters in the group (what a delete would let go of).
pub async fn members(st: &Store, id: u64) -> Result<Vec<String>, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT name FROM mandanten WHERE newsletter_group_id = ? ORDER BY id")
            .bind(id)
            .fetch_all(st.pool())
            .await?,
    )
}

/// Deletes the group; its newsletters stay, without a group. Returns their names.
pub async fn delete(
    st: &Store,
    id: u64,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<Vec<String>, StoreError> {
    let name: String = sqlx::query_scalar("SELECT name FROM newsletter_groups WHERE id = ?")
        .bind(id)
        .fetch_optional(st.pool())
        .await?
        .ok_or(StoreError::NotFound)?;
    let names = members(st, id).await?;
    sqlx::query("DELETE FROM newsletter_groups WHERE id = ?")
        .bind(id)
        .execute(st.pool())
        .await?;
    protokollieren(
        st.pool(),
        log_newsletter(st).await?,
        by,
        way,
        "newsletter_group.delete",
        ("newsletter_group", Some(id)),
        &name,
        now,
    )
    .await?;
    Ok(names)
}

/// Puts a newsletter into a group, or (`None`) takes it out of its group.
pub async fn assign(
    st: &Store,
    newsletter: u64,
    group: Option<u64>,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = match group {
        Some(g) => sqlx::query_scalar("SELECT name FROM newsletter_groups WHERE id = ?")
            .bind(g)
            .fetch_optional(st.pool())
            .await?
            .ok_or(StoreError::NotFound)?,
        None => String::new(),
    };
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mandanten WHERE id = ?")
        .bind(newsletter)
        .fetch_one(st.pool())
        .await?;
    if exists == 0 {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE mandanten SET newsletter_group_id = ? WHERE id = ?")
        .bind(group)
        .bind(newsletter)
        .execute(st.pool())
        .await?;
    protokollieren(
        st.pool(),
        newsletter,
        by,
        way,
        "newsletter_group.assign",
        ("mandant", Some(newsletter)),
        &name,
        now,
    )
    .await?;
    Ok(())
}

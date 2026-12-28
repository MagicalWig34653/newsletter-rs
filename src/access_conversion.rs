//! One-time conversion of the rights groups of the previous version into roles and access grants (card D3818C8E).
//! Per person and newsletter the rights stay exactly the same (tests/access_conversion.rs). The old tables are only
//! read. Runs inside the migration lock, in one transaction.

use crate::permissions::NEWSLETTER_RIGHTS;
use crate::store::{Store, StoreError};
use sqlx::MySqlPool;
use std::collections::BTreeSet;

/// Longest role name (column `roles.name`).
const NAME_MAX: usize = 100;

/// Has the conversion run? `false` also when its table does not exist yet.
pub async fn done(pool: &MySqlPool) -> Result<bool, sqlx::Error> {
    let table: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() \
         AND table_name = 'access_conversion'",
    )
    .fetch_one(pool)
    .await?;
    if table == 0 {
        return Ok(false);
    }
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM access_conversion")
        .fetch_one(pool)
        .await?;
    Ok(n > 0)
}

#[derive(sqlx::FromRow)]
struct OldGroup {
    id: u64,
    newsletter_id: u64,
    newsletter: String,
    name: String,
    description: String,
    /// The group's newsletter rights cover the newsletter's list.
    covers_list: i64,
}

/// Turns every rights group into a role (equal name and rights: one role; same name with other rights: the name
/// with the newsletter added) and every membership into a grant of that role for the group's newsletter.
pub async fn run(st: &Store) -> Result<(), StoreError> {
    if done(st.pool()).await? {
        return Ok(());
    }
    let mut tx = st.pool().begin().await?;
    let groups: Vec<OldGroup> = sqlx::query_as(
        "SELECT g.id, g.mandant_id AS newsletter_id, m.name AS newsletter, g.name, g.description, \
           CAST(g.alle_newsletter <> 0 OR EXISTS (SELECT 1 FROM gruppe_newsletter gn \
             JOIN newsletters n ON n.id = gn.newsletter_id WHERE gn.group_id = g.id AND n.mandant_id = g.mandant_id) \
             AS SIGNED) AS covers_list \
         FROM user_groups g JOIN mandanten m ON m.id = g.mandant_id ORDER BY g.mandant_id, g.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let rights: Vec<(u64, String)> =
        sqlx::query_as("SELECT group_id, `right` FROM user_group_rights")
            .fetch_all(&mut *tx)
            .await?;
    // (role id, rights)
    let mut roles: Vec<(u64, BTreeSet<&str>)> = Vec::new();
    for g in &groups {
        let effective: BTreeSet<&str> = rights
            .iter()
            .filter(|(id, _)| *id == g.id)
            .map(|(_, r)| r.as_str())
            .filter(|r| g.covers_list != 0 || !NEWSLETTER_RIGHTS.contains(r))
            .collect();
        let mut attempt = 1;
        let role = loop {
            let name = role_name(&g.name, &g.newsletter, attempt);
            // The database decides which names are equal, as the unique key does: case, accents, „ß“/„ss“ and
            // trailing spaces do not tell names apart.
            let taken: Option<u64> = sqlx::query_scalar("SELECT id FROM roles WHERE name = ?")
                .bind(&name)
                .fetch_optional(&mut *tx)
                .await?;
            match taken.and_then(|id| roles.iter().find(|(role, _)| *role == id)) {
                Some((id, has)) if *has == effective => break *id,
                Some(_) => attempt += 1,
                None => {
                    let id = sqlx::query("INSERT INTO roles (name, description) VALUES (?, ?)")
                        .bind(&name)
                        // The seeded text names the rights groups of before; „Gruppen“ now means newsletter groups.
                        .bind(
                            g.description
                                .replace("Benutzer, Gruppen,", "Personen, Rollen,"),
                        )
                        .execute(&mut *tx)
                        .await?
                        .last_insert_id();
                    for right in &effective {
                        sqlx::query("INSERT INTO role_rights (role_id, `right`) VALUES (?, ?)")
                            .bind(id)
                            .bind(right)
                            .execute(&mut *tx)
                            .await?;
                    }
                    roles.push((id, effective.clone()));
                    break id;
                }
            }
        };
        // Only who belongs to the newsletter could reach it before.
        sqlx::query(
            "INSERT IGNORE INTO access_grants (user_id, role_id, newsletter_id) \
             SELECT m.user_id, ?, ? FROM user_group_members m JOIN mandant_mitglieder k \
               ON k.user_id = m.user_id AND k.mandant_id = ? WHERE m.group_id = ?",
        )
        .bind(role)
        .bind(g.newsletter_id)
        .bind(g.newsletter_id)
        .bind(g.id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("INSERT INTO access_conversion (id) VALUES (1)")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    tracing::info!(
        "Switch to roles: {} right groups became {} roles",
        groups.len(),
        roles.len()
    );
    Ok(())
}

/// First the group's name, then with the newsletter, then numbered.
fn role_name(group: &str, newsletter: &str, attempt: u32) -> String {
    let suffix = match attempt {
        1 => String::new(),
        2 => format!(" ({newsletter})"),
        n => format!(" ({newsletter} {})", n - 1),
    };
    let keep = NAME_MAX.saturating_sub(suffix.chars().count());
    let mut name: String = group.chars().take(keep).collect();
    name.push_str(&suffix);
    name.chars().take(NAME_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::role_name;

    #[test]
    fn long_names_keep_the_addition_within_the_column() {
        let name = role_name(&"a".repeat(64), &"b".repeat(200), 2);
        assert_eq!(name.chars().count(), 100);
        assert_eq!(role_name("Verwaltung", "Laden", 3), "Verwaltung (Laden 2)");
    }
}

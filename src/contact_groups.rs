//! Groups of addresses (card BD23868F): folders for ordering in the administration, per customer. They never
//! take part in choosing who gets a mail.

use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    /// Members the caller may see.
    pub count: i64,
}

fn check_name(name: &str) -> Result<&str, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(StoreError::State(
            "Bitte einen Namen mit höchstens 100 Zeichen eingeben.".into(),
        ));
    }
    Ok(name)
}

fn duplicate(e: sqlx::Error) -> StoreError {
    match e.as_database_error() {
        Some(d) if d.is_unique_violation() => {
            StoreError::State("Diese Adressgruppe gibt es schon.".into())
        }
        _ => e.into(),
    }
}

impl Store {
    /// Groups of this customer; `scope` is the SQL filter of the caller for `contacts c`.
    pub async fn contact_groups(&self, scope: &str) -> Result<Vec<Group>, StoreError> {
        // nl-frei: `scope` is `Scope::contacts_sql` of the caller
        let q = format!(
            "SELECT g.id, g.name, (SELECT COUNT(*) FROM contact_group_members m JOIN contacts c ON c.id = m.contact_id \
             WHERE m.group_id = g.id AND {scope}) AS count FROM contact_groups g WHERE g.mandant_id = ? ORDER BY g.name"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// The group with this number or name, if it belongs to the customer.
    pub async fn contact_group(&self, wanted: &str) -> Result<(u64, String), StoreError> {
        sqlx::query_as(
            "SELECT id, name FROM contact_groups WHERE mandant_id = ? AND (name = ? OR id = ?) \
             ORDER BY name = ? DESC LIMIT 1",
        )
        .bind(self.mandant())
        .bind(wanted.trim())
        .bind(wanted.trim().parse::<u64>().unwrap_or(0))
        .bind(wanted.trim())
        .fetch_optional(self.pool())
        .await?
        .ok_or(StoreError::NotFound)
    }

    pub async fn create_contact_group(&self, name: &str) -> Result<u64, StoreError> {
        let r = sqlx::query("INSERT INTO contact_groups (mandant_id, name) VALUES (?, ?)")
            .bind(self.mandant())
            .bind(check_name(name)?)
            .execute(self.pool())
            .await
            .map_err(duplicate)?;
        Ok(r.last_insert_id())
    }

    pub async fn rename_contact_group(&self, id: u64, name: &str) -> Result<(), StoreError> {
        self.contact_group(&id.to_string()).await?;
        sqlx::query("UPDATE contact_groups SET name = ? WHERE id = ? AND mandant_id = ?")
            .bind(check_name(name)?)
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await
            .map_err(duplicate)?;
        Ok(())
    }

    /// Deletes the group only, no address.
    pub async fn delete_contact_group(&self, id: u64) -> Result<(), StoreError> {
        let r = sqlx::query("DELETE FROM contact_groups WHERE id = ? AND mandant_id = ?")
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    /// Adds or removes people the caller may see (ids already filtered); returns how many changed.
    pub async fn set_group_members(
        &self,
        group: u64,
        contacts: &[u64],
        active: bool,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        self.contact_group(&group.to_string()).await?;
        let mut changed = 0;
        for contact in contacts {
            let q = if active {
                // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`); customer checked here
                "INSERT IGNORE INTO contact_group_members (group_id, contact_id, added_at) \
                 SELECT ?, id, ? FROM contacts WHERE id = ? AND mandant_id = ?"
            } else {
                // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`); group checked above
                "DELETE m FROM contact_group_members m JOIN contacts c ON c.id = m.contact_id \
                 WHERE m.group_id = ? AND ? IS NOT NULL AND c.id = ? AND c.mandant_id = ?"
            };
            changed += sqlx::query(q)
                .bind(group)
                .bind(millis(now))
                .bind(contact)
                .bind(self.mandant())
                .execute(self.pool())
                .await?
                .rows_affected();
        }
        Ok(changed)
    }
}

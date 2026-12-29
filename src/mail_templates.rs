//! Templates (card 40418E4C): a finished draft saved for later. A template belongs to one newsletter and holds
//! the blocks (or pasted HTML) and the text version, no recipients. A new draft made from it starts with the
//! same content and stays editable.

use crate::permissions::Scope;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, NaiveDateTime, Utc};

const NAME_MAX: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Template {
    pub id: u64,
    pub newsletter_id: u64,
    pub name: String,
    pub subject: Option<String>,
    pub body_text: String,
    pub body_html: Option<String>,
    pub blocks: Option<String>,
    pub text_manual: bool,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

const COLUMNS: &str = "t.id, t.newsletter_id, t.name, t.subject, t.body_text, t.body_html, t.blocks, \
                       t.text_manual, t.created_at, t.updated_at";

fn clean_name(name: &str) -> Result<&str, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.contains(['\r', '\n']) {
        return Err(StoreError::State(format!(
            "Bitte einen Namen für die Vorlage eingeben (höchstens {NAME_MAX} Zeichen)."
        )));
    }
    Ok(name)
}

fn name_taken(e: sqlx::Error) -> StoreError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => StoreError::State(
            "Es gibt schon eine Vorlage mit diesem Namen. Bitte einen anderen Namen wählen.".into(),
        ),
        _ => e.into(),
    }
}

impl Store {
    /// Saves the content of the draft or send `campaign` as a template of its newsletter.
    pub async fn template_from_campaign(
        &self,
        campaign: u64,
        name: &str,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let name = clean_name(name)?;
        let at = millis(now);
        // nl-frei: `versand_gate` and `versand_pruefen` checked the campaign against the scope
        let r = sqlx::query(
            "INSERT INTO mail_templates (mandant_id, newsletter_id, name, subject, body_text, body_html, blocks, \
             text_manual, created_at, updated_at) \
             SELECT k.mandant_id, k.newsletter_id, ?, k.subject, k.body_text, k.body_html, k.blocks, k.text_manual, ?, ? \
             FROM campaigns k WHERE k.id = ? AND k.mandant_id = ?",
        )
        .bind(name)
        .bind(at)
        .bind(at)
        .bind(campaign)
        .bind(self.mandant())
        .execute(self.pool())
        .await
        .map_err(name_taken)?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(r.last_insert_id())
    }

    /// The templates of this customer within the scope, newest change first.
    pub async fn templates(&self, umfang: &Scope) -> Result<Vec<Template>, StoreError> {
        let q = format!(
            "SELECT {COLUMNS} FROM mail_templates t WHERE t.mandant_id = ? AND {} \
             ORDER BY t.updated_at DESC, t.id DESC",
            umfang.campaigns_sql("t")
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn template(&self, id: u64, umfang: &Scope) -> Result<Template, StoreError> {
        let q = format!(
            "SELECT {COLUMNS} FROM mail_templates t WHERE t.id = ? AND t.mandant_id = ? AND {}",
            umfang.campaigns_sql("t")
        );
        sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(id)
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }

    pub async fn template_rename(
        &self,
        id: u64,
        name: &str,
        umfang: &Scope,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let name = clean_name(name)?;
        let t = self.template(id, umfang).await?;
        // nl-frei: `Scope::campaigns_sql` in `Store::template` checked the template
        sqlx::query(
            "UPDATE mail_templates SET name = ?, updated_at = ? WHERE id = ? AND mandant_id = ?",
        )
        .bind(name)
        .bind(millis(now))
        .bind(t.id)
        .bind(self.mandant())
        .execute(self.pool())
        .await
        .map_err(name_taken)?;
        Ok(())
    }

    pub async fn template_delete(&self, id: u64, umfang: &Scope) -> Result<Template, StoreError> {
        let t = self.template(id, umfang).await?;
        // nl-frei: `Scope::campaigns_sql` in `Store::template` checked the template
        sqlx::query("DELETE FROM mail_templates WHERE id = ? AND mandant_id = ?")
            .bind(t.id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        Ok(t)
    }

    /// A new draft with the content of the template, in the template's newsletter. Without a subject the
    /// template's subject, else its name.
    pub async fn draft_from_template(
        &self,
        id: u64,
        subject: Option<&str>,
        umfang: &Scope,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let t = self.template(id, umfang).await?;
        let subject = subject
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(t.subject.as_deref())
            .unwrap_or(&t.name);
        let draft = self
            .create_campaign_fuer(
                subject,
                &t.body_text,
                t.body_html.as_deref(),
                t.newsletter_id,
                now,
            )
            .await?;
        self.set_campaign_blocks(draft, t.blocks.as_deref(), t.text_manual)
            .await?;
        Ok(draft)
    }
}

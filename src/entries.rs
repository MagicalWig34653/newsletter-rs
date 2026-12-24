//! The ways an address came in (card 2C527233): every entry is kept with the form, signup page, import or staff
//! member behind it. A second form for an address that is already signed up stays visible as history. Also the
//! staff note of an address. Only the detail page of a person reads it; nothing here decides about sending.

use crate::store::{Store, StoreError, millis, norm_key};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};

/// Entries of addresses that never became a person are dropped after this many days.
const KEEP_UNLINKED_DAYS: i64 = 40;
/// The same way, label and tag for the same address inside this window count as one entry (a double click).
const SAME_ENTRY_HOURS: i64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryWay {
    /// One of the forms of the customer; `label` is its name.
    Form,
    /// The signup page or the website SDK; `label` is the source given there.
    Signup,
    Import,
    Staff,
}

impl EntryWay {
    fn code(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Signup => "signup",
            Self::Import => "import",
            Self::Staff => "staff",
        }
    }
}

pub struct Entry<'a> {
    pub way: EntryWay,
    pub label: &'a str,
    pub form_id: Option<u64>,
    pub tag_name: Option<&'a str>,
    pub email: &'a str,
    pub at: DateTime<Utc>,
}

/// The note of an address may be this long.
pub const NOTE_MAX_CHARS: usize = 2000;

/// A recorded entry as the detail page shows it.
#[derive(Debug, Clone)]
pub struct EntryLine {
    pub at: NaiveDateTime,
    pub text: String,
}

impl Store {
    /// Keeps one entry. Never fails the entry itself: a problem is logged and the sign-up goes on.
    pub async fn record_entry(&self, e: &Entry<'_>) {
        if let Err(error) = self.try_record_entry(e).await {
            tracing::warn!(%error, "could not store the entry way; the signup goes on");
        }
    }

    async fn try_record_entry(&self, e: &Entry<'_>) -> Result<(), StoreError> {
        // A deleted and blocked address is not stored again, only its check value stays.
        let mut conn = self.pool().acquire().await?;
        if crate::removal::is_blocked(&mut conn, self.mandant(), e.email).await? {
            return Ok(());
        }
        drop(conn);
        let key = norm_key(e.email);
        let label: String = e.label.chars().take(190).collect();
        let tag: Option<String> = e.tag_name.map(|t| t.chars().take(100).collect());
        let again: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contact_entries WHERE mandant_id = ? AND email_norm = ? AND way = ? AND label = ? \
             AND tag_name <=> ? AND entered_at > ?",
        )
        .bind(self.mandant())
        .bind(&key)
        .bind(e.way.code())
        .bind(&label)
        .bind(&tag)
        .bind(millis(e.at - Duration::hours(SAME_ENTRY_HOURS)))
        .fetch_one(self.pool())
        .await?;
        if again > 0 {
            return Ok(());
        }
        sqlx::query(
            "DELETE FROM contact_entries WHERE contact_id IS NULL AND entered_at < ? LIMIT 100",
        )
        .bind(millis(e.at - Duration::days(KEEP_UNLINKED_DAYS)))
        .execute(self.pool())
        .await?;
        // nl-frei: Systemlauf: stores the entry the caller has already checked
        sqlx::query(
            "INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, label, form_id, tag_name, entered_at) \
             VALUES (?, (SELECT id FROM contacts WHERE mandant_id = ? AND email_norm = ?), ?, ?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(self.mandant())
        .bind(&key)
        .bind(&key)
        .bind(e.way.code())
        .bind(&label)
        .bind(e.form_id)
        .bind(&tag)
        .bind(millis(e.at))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Saves the note of an address (empty removes it). The caller has checked the right and the length.
    pub async fn set_note(&self, contact_id: u64, note: &str) -> Result<(), StoreError> {
        let note = note.trim();
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        sqlx::query("UPDATE contacts SET note = ? WHERE id = ? AND mandant_id = ?")
            .bind((!note.is_empty()).then_some(note))
            .bind(contact_id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// The note of an address; empty if there is none.
    pub async fn note_of(&self, contact_id: u64) -> Result<String, StoreError> {
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        let note: Option<String> =
            sqlx::query_scalar("SELECT note FROM contacts WHERE id = ? AND mandant_id = ?")
                .bind(contact_id)
                .bind(self.mandant())
                .fetch_one(self.pool())
                .await?;
        Ok(note.unwrap_or_default())
    }

    /// The entries of a person, oldest first, as sentences for the history.
    pub async fn entries_of(
        &self,
        contact_id: u64,
        email: &str,
    ) -> Result<Vec<EntryLine>, StoreError> {
        type Row = (String, String, Option<String>, NaiveDateTime);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT way, label, tag_name, entered_at FROM contact_entries \
             WHERE mandant_id = ? AND (contact_id = ? OR (contact_id IS NULL AND email_norm = ?)) ORDER BY id",
        )
        .bind(self.mandant())
        .bind(contact_id)
        .bind(norm_key(email))
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(way, label, tag, at)| EntryLine {
                at,
                text: entry_text(&way, &label, tag.as_deref()),
            })
            .collect())
    }
}

/// The sentence for one entry, e.g. „Eingetragen über das Formular „Fußzeile“ · Tag „Kurs““.
pub fn entry_text(way: &str, label: &str, tag: Option<&str>) -> String {
    let base = match (way, label) {
        ("form", l) => format!("Eingetragen über das Formular „{l}“"),
        ("import", _) => "Aus Mailchimp importiert".to_string(),
        ("staff", _) => "Von Hand eingetragen".to_string(),
        (_, "") | (_, "website") => "Eingetragen über die Anmeldeseite".to_string(),
        (_, l) => format!("Eingetragen über die Website ({l})"),
    };
    match tag {
        Some(t) => format!("{base} · Tag „{t}“"),
        None => base,
    }
}

#[cfg(test)]
mod tests {
    use super::entry_text;

    #[test]
    fn sentences_name_the_way() {
        assert_eq!(
            entry_text("form", "Fußzeile", None),
            "Eingetragen über das Formular „Fußzeile“"
        );
        assert_eq!(
            entry_text("form", "Fußzeile", Some("Kurs")),
            "Eingetragen über das Formular „Fußzeile“ · Tag „Kurs“"
        );
        assert_eq!(
            entry_text("signup", "", None),
            "Eingetragen über die Anmeldeseite"
        );
        assert_eq!(
            entry_text("signup", "flyer", None),
            "Eingetragen über die Website (flyer)"
        );
        assert_eq!(entry_text("import", "", None), "Aus Mailchimp importiert");
        assert_eq!(entry_text("staff", "", None), "Von Hand eingetragen");
    }
}

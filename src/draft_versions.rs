//! Earlier versions of a draft (card 7B5355B7, concept 6 "Fassungen"): what a draft looked like before a save
//! changed it, to bring back a lost text or blocks turned into HTML. Kept at most every [`EVERY`], always before
//! somebody else's change, before blocks become HTML, before a pasted mail becomes blocks and before a restore; the
//! last [`KEEP`] per draft.

use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};

/// At most one version in this time while the same person keeps typing.
pub const EVERY: Duration = Duration::minutes(2);
/// Versions kept per draft.
pub const KEEP: i64 = 30;

/// One earlier version in the list.
#[derive(Debug, serde::Serialize)]
pub struct Version {
    pub id: u64,
    pub subject: String,
    /// When this content had been saved and by whom (name), if known.
    pub edited_at: Option<NaiveDateTime>,
    pub edited_by: Option<String>,
    /// "blocks", "html" or "text": what the mail was made of.
    pub kind: &'static str,
    /// Start of the text version, to tell versions apart.
    pub excerpt: String,
}

/// The content of one earlier version, for the preview and the comparison.
#[derive(Debug, serde::Serialize)]
pub struct VersionContent {
    pub subject: String,
    pub text: String,
    pub html: String,
}

/// Why a version is kept now, besides the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// An ordinary save: kept when the last version is older than [`EVERY`], somebody else saved last, or the
    /// mail is made of blocks before and not after the save or the other way round (`has_blocks`: after).
    Save { by: Option<u64>, has_blocks: bool },
    /// The person pressed "Speichern" (or Ctrl/Cmd+S): the stored state is kept, whatever the time. Called after the save.
    Pressed,
    /// Before an earlier version is brought back: always.
    Restore,
    /// Before a pasted mail is replaced by blocks (`draft_convert_blocks`): always.
    Convert,
}

/// Subject, text, HTML, blocks, own text: the content of a draft or a version.
type Content = (String, String, Option<String>, Option<String>, bool);
/// Time kept, text, HTML, blocks and subject of the newest version.
type Newest = (
    NaiveDateTime,
    String,
    Option<String>,
    Option<String>,
    String,
);

/// The words of an HTML mail as a reader sees them: no styles, no tags, entities decoded.
fn visible_words(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::new();
    let mut i = 0;
    while i < html.len() {
        let Some(open) = html[i..].find('<') else {
            out.push_str(&html[i..]);
            break;
        };
        out.push_str(&html[i..i + open]);
        let at = i + open;
        let skipped = ["style", "script", "head", "title"]
            .iter()
            .find(|t| lower[at..].starts_with(&format!("<{t}")))
            .and_then(|t| {
                lower[at..]
                    .find(&format!("</{t}>"))
                    .map(|e| at + e + t.len() + 3)
            });
        i = match skipped {
            Some(end) => end,
            None => html[at..].find('>').map_or(html.len(), |c| at + c + 1),
        };
        out.push(' ');
    }
    out.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

type Row = (
    String,
    String,
    Option<String>,
    Option<String>,
    bool,
    Option<NaiveDateTime>,
    Option<u64>,
);

impl Store {
    /// Keeps the draft's current content as a version when `reason` asks for it. Call before the change is
    /// written. Identical content is not kept twice.
    pub async fn keep_version(
        &self,
        id: u64,
        reason: Reason,
        now: DateTime<Utc>,
    ) -> Result<bool, StoreError> {
        // nl-frei: campaign level: the caller checked the campaign against the scope (`versand_gate`, `versand_pruefen`)
        let row: Option<Row> = sqlx::query_as(
            "SELECT subject, body_text, body_html, blocks, text_manual, edited_at, edited_by FROM campaigns \
             WHERE id = ? AND mandant_id = ? AND status IN ('draft', 'paused')",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        let Some((subject, text, html, blocks, text_manual, edited_at, edited_by)) = row else {
            return Ok(false);
        };
        let last: Option<Newest> = sqlx::query_as(
            "SELECT kept_at, body_text, body_html, blocks, subject FROM campaign_versions \
                 WHERE campaign_id = ? ORDER BY kept_at DESC, id DESC LIMIT 1",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        if last.as_ref().is_some_and(|(_, t, h, b, s)| {
            *t == text && *h == html && *b == blocks && *s == subject
        }) {
            return Ok(false);
        }
        let due = match reason {
            Reason::Pressed | Reason::Restore | Reason::Convert => true,
            Reason::Save { by, has_blocks } => {
                has_blocks != blocks.is_some()
                    || (edited_by.is_some() && edited_by != by)
                    || last
                        .as_ref()
                        .is_none_or(|(at, ..)| millis(now) - *at >= EVERY)
            }
        };
        if !due {
            return Ok(false);
        }
        sqlx::query(
            "INSERT INTO campaign_versions (campaign_id, subject, body_text, body_html, blocks, text_manual, \
             edited_at, edited_by, kept_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(&subject)
        .bind(&text)
        .bind(&html)
        .bind(&blocks)
        .bind(text_manual)
        .bind(edited_at)
        .bind(edited_by)
        .bind(millis(now))
        .execute(self.pool())
        .await?;
        // Only the newest KEEP stay.
        sqlx::query(
            "DELETE FROM campaign_versions WHERE campaign_id = ? AND id NOT IN (SELECT id FROM (SELECT id FROM \
             campaign_versions WHERE campaign_id = ? ORDER BY kept_at DESC, id DESC LIMIT ?) AS newest)",
        )
        .bind(id)
        .bind(id)
        .bind(KEEP)
        .execute(self.pool())
        .await?;
        Ok(true)
    }

    /// Earlier versions of a draft, newest first.
    pub async fn draft_versions(&self, id: u64) -> Result<Vec<Version>, StoreError> {
        type ListRow = (
            u64,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<NaiveDateTime>,
            Option<String>,
        );
        // nl-frei: callers check the draft first (`versand_gate`, `versand_pruefen`); the join keeps the customer
        let rows: Vec<ListRow> = sqlx::query_as(
            "SELECT v.id, v.subject, v.body_text, v.body_html, v.blocks, v.edited_at, u.name \
             FROM campaign_versions v JOIN campaigns c ON c.id = v.campaign_id \
             LEFT JOIN users u ON u.id = v.edited_by \
             WHERE v.campaign_id = ? AND c.mandant_id = ? ORDER BY v.kept_at DESC, v.id DESC",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, subject, text, html, blocks, edited_at, edited_by)| {
                let kind = if blocks.is_some() {
                    "blocks"
                } else if html.as_deref().is_some_and(|h| !h.trim().is_empty()) {
                    "html"
                } else {
                    "text"
                };
                // A pasted HTML mail is told apart by its words, not by the separate plain-text version.
                let shown = match (kind, html.as_deref()) {
                    ("html", Some(h)) => visible_words(h),
                    _ => text,
                };
                let flat = shown.split_whitespace().collect::<Vec<_>>().join(" ");
                let mut excerpt: String = flat.chars().take(120).collect();
                if flat.chars().count() > 120 {
                    excerpt.push('…');
                }
                Version {
                    id,
                    subject,
                    edited_at,
                    edited_by,
                    kind,
                    excerpt,
                }
            })
            .collect())
    }

    /// What one earlier version holds; `NotFound` for a version of another draft.
    pub async fn draft_version(&self, id: u64, version: u64) -> Result<VersionContent, StoreError> {
        // nl-frei: callers check the draft first (`versand_gate`, `versand_pruefen`); the join keeps the customer
        let row: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT v.subject, v.body_text, v.body_html FROM campaign_versions v \
             JOIN campaigns c ON c.id = v.campaign_id WHERE v.id = ? AND v.campaign_id = ? AND c.mandant_id = ?",
        )
        .bind(version)
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        let (subject, text, html) = row.ok_or(StoreError::NotFound)?;
        Ok(VersionContent {
            subject,
            text,
            html: html.unwrap_or_default(),
        })
    }

    /// Brings an earlier version back as the draft's content; what is there now becomes a version itself, so this
    /// can be undone the same way. `NotFound` for a version of another draft.
    pub async fn restore_version(
        &self,
        id: u64,
        version: u64,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        // nl-frei: callers check the draft first (`versand_gate`, `versand_pruefen`); the join keeps the customer
        let row: Option<Content> = sqlx::query_as(
            "SELECT v.subject, v.body_text, v.body_html, v.blocks, v.text_manual FROM campaign_versions v \
             JOIN campaigns c ON c.id = v.campaign_id WHERE v.id = ? AND v.campaign_id = ? AND c.mandant_id = ?",
        )
        .bind(version)
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        let (subject, text, html, blocks, text_manual) = row.ok_or(StoreError::NotFound)?;
        self.keep_version(id, Reason::Restore, now).await?;
        self.update_campaign(id, &subject, &text, html.as_deref())
            .await?;
        self.set_campaign_blocks(id, blocks.as_deref(), text_manual)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::testdb;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Duration::minutes(minute)
    }

    async fn save(st: &Store, id: u64, text: &str, by: u64, minute: i64) {
        st.keep_version(
            id,
            Reason::Save {
                by: Some(by),
                has_blocks: false,
            },
            at(minute),
        )
        .await
        .unwrap();
        st.update_campaign(id, "Betreff", text, None).await.unwrap();
        st.mark_edited(id, Some(by), at(minute)).await.unwrap();
    }

    async fn person(st: &Store, name: &str) -> u64 {
        sqlx::query("INSERT INTO users (email, name, created_at) VALUES (?, ?, NOW())")
            .bind(format!("{name}@example.test"))
            .bind(name)
            .execute(st.pool())
            .await
            .unwrap()
            .last_insert_id()
    }

    #[test]
    fn words_of_an_html_mail() {
        let html = "<html><head><style>p{color:red}</style><title>x</title></head><body><p>Erster <b>Wortlaut</b> &amp; mehr</p></body></html>";
        let words = visible_words(html);
        assert_eq!(
            words.split_whitespace().collect::<Vec<_>>().join(" "),
            "Erster Wortlaut & mehr"
        );
    }

    #[tokio::test]
    async fn pressing_save_keeps_the_earlier_state_at_once() {
        let st = testdb::fresh().await;
        let anna = person(&st, "Anna").await;
        let id = st
            .create_campaign("Betreff", "erste Fassung", None, at(0))
            .await
            .unwrap();
        save(&st, id, "zweite", anna, 1).await;
        assert_eq!(st.draft_versions(id).await.unwrap().len(), 1);
        // 1 minute later an ordinary save keeps nothing; the button keeps the state before it all the same.
        let ordinary = Reason::Save {
            by: Some(anna),
            has_blocks: false,
        };
        assert!(!st.keep_version(id, ordinary, at(2)).await.unwrap());
        assert!(st.keep_version(id, Reason::Pressed, at(2)).await.unwrap());
        let texts: Vec<String> = st
            .draft_versions(id)
            .await
            .unwrap()
            .into_iter()
            .map(|v| v.excerpt)
            .collect();
        assert_eq!(texts, ["zweite", "erste Fassung"]);
    }

    #[tokio::test]
    async fn versions_follow_time_person_and_conversion() {
        let st = testdb::fresh().await;
        let anna = person(&st, "Anna").await;
        let ben = person(&st, "Ben").await;
        let id = st
            .create_campaign("Betreff", "erste Fassung", None, at(0))
            .await
            .unwrap();
        // The first save keeps what was there; typing on within 2 minutes keeps nothing more.
        save(&st, id, "zweite", anna, 1).await;
        save(&st, id, "dritte", anna, 2).await;
        assert_eq!(st.draft_versions(id).await.unwrap().len(), 1);
        // After 2 minutes, or when somebody else saves, the content before is kept.
        save(&st, id, "vierte", anna, 5).await;
        save(&st, id, "fünfte", ben, 6).await;
        let v = st.draft_versions(id).await.unwrap();
        let texts: Vec<&str> = v.iter().map(|v| v.excerpt.as_str()).collect();
        assert_eq!(texts, ["vierte", "dritte", "erste Fassung"]);
        assert_eq!(v[0].edited_by.as_deref(), Some("Anna"));
        assert_eq!(v[0].kind, "text");

        // Blocks turned into HTML: the blocks are kept at once.
        st.set_campaign_blocks(id, Some("[{\"type\":\"divider\"}]"), false)
            .await
            .unwrap();
        let kept = st
            .keep_version(
                id,
                Reason::Save {
                    by: Some(ben),
                    has_blocks: false,
                },
                at(6),
            )
            .await
            .unwrap();
        assert!(kept);
        assert_eq!(st.draft_versions(id).await.unwrap()[0].kind, "blocks");

        // Bringing back an earlier version keeps the current one, so it can be undone.
        let first = v.last().unwrap().id;
        st.restore_version(id, first, at(7)).await.unwrap();
        let c = st.campaign(id).await.unwrap();
        assert_eq!(c.body_text, "erste Fassung");
        assert_eq!(st.campaign_blocks(id).await.unwrap().0, None);
        // The blocks version was the newest; restoring kept nothing new because it is the same content.
        assert_eq!(st.draft_versions(id).await.unwrap()[0].kind, "blocks");
        // A version of another draft is not found.
        let other = st
            .create_campaign("Anderer", "x", None, at(0))
            .await
            .unwrap();
        assert!(matches!(
            st.restore_version(other, first, at(8)).await,
            Err(StoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn pasted_mail_is_kept_when_it_becomes_blocks() {
        let st = testdb::fresh().await;
        let anna = person(&st, "Anna").await;
        let id = st
            .create_campaign("Betreff", "Text", Some("<p>Alt</p>"), at(0))
            .await
            .unwrap();
        // Anna pastes a mail: the old content is kept, the pasted one is not yet a version.
        st.keep_version(
            id,
            Reason::Save {
                by: Some(anna),
                has_blocks: false,
            },
            at(0),
        )
        .await
        .unwrap();
        st.update_campaign(id, "Betreff", "Text", Some("<p>Eingefügt</p>"))
            .await
            .unwrap();
        st.mark_edited(id, Some(anna), at(0)).await.unwrap();
        // Within 2 minutes the same person takes the blocks: the pasted mail is kept all the same.
        let kept = st
            .keep_version(
                id,
                Reason::Save {
                    by: Some(anna),
                    has_blocks: true,
                },
                at(1),
            )
            .await
            .unwrap();
        assert!(kept);
        assert_eq!(st.draft_versions(id).await.unwrap()[0].kind, "html");
    }

    #[tokio::test]
    async fn only_the_newest_thirty_stay() {
        let st = testdb::fresh().await;
        let anna = person(&st, "Anna").await;
        let id = st
            .create_campaign("Betreff", "0", None, at(0))
            .await
            .unwrap();
        for i in 1..=40 {
            save(&st, id, &i.to_string(), anna, i * 3).await;
        }
        let v = st.draft_versions(id).await.unwrap();
        assert_eq!(v.len(), 30);
        assert_eq!(v[0].excerpt, "39");
        assert_eq!(v[29].excerpt, "10");
    }
}

//! The draft on its real page (card 656D40E8, part 2): a link with a random token that works for an hour. The page asks
//! for the fields with the token from its address and gets the draft; without it, with another or an old one, it gets
//! what is published. Nothing about the website changes, and the fields of a draft send nothing.

use super::{Error, Row, Templates, published, values_of};
use crate::form_html::{self, Part};
use crate::store::{Store, StoreError};
use crate::ways::{FieldSource, Integration, Way};
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use serde::Serialize;

/// In the address of the page; the script on the website reads it.
pub const PARAMETER: &str = "nl-preview";
const VALID: chrono::Duration = chrono::Duration::hours(1);
/// Links of one newsletter that work at the same time.
const MAX_LINKS: i64 = 50;

#[derive(Debug, Serialize)]
pub struct Link {
    pub url: String,
    pub expires_at: NaiveDateTime,
}

/// What a page opened with a link shows.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Preview {
    Draft {
        until: String,
    },
    /// Published or dropped since.
    NoDraft,
    /// The draft has mistakes: shown as little as it could be published.
    Invalid,
    /// The link belongs to another form.
    Other,
    /// Over, or never a link.
    Expired,
}

/// The code on the website asks for the fields; older codes cannot show a draft.
pub(super) fn embedded(way: &Way) -> bool {
    way.integration == Integration::Domain
        && way.field_source == FieldSource::System
        && way.embed_seen_at.is_some()
}

impl Templates<'_> {
    /// A link to `page` that shows the draft: of the form's own HTML, or of the newsletter's template in the form
    /// `shown`. Without `page` the one from last time.
    #[allow(clippy::too_many_arguments)]
    pub async fn preview_link(
        &self,
        form: Option<u64>,
        shown: Option<u64>,
        page: Option<&str>,
        local: bool,
        user: Option<u64>,
        now: DateTime<Utc>,
    ) -> Result<Link, Error> {
        let way = match form.or(shown) {
            Some(id) => self.way(id).await?,
            None => {
                return Err(Error::State(
                    "Bitte wählen Sie ein Formular, in dem Sie den Entwurf sehen möchten.".into(),
                ));
            }
        };
        if form.is_none() && way.own_template {
            return Err(Error::State(format!(
                "„{}“ hat eine eigene Vorlage und zeigt diesen Entwurf nicht. Bitte wählen Sie ein anderes Formular.",
                way.name
            )));
        }
        if !embedded(&way) {
            return Err(Error::State(format!(
                "„{}“ geht erst mit dem neuen Code. Fügen Sie ihn einmal auf Ihrer Seite ein und öffnen Sie die Seite, \
                 oder wählen Sie ein anderes Formular.",
                way.name
            )));
        }
        let draft = self
            .row(self.store.pool(), form, false)
            .await?
            .and_then(|r| r.draft_html);
        let Some(draft) = draft else {
            return Err(Error::State(
                "Es gibt keinen Entwurf. Ihre Seite zeigt schon die veröffentlichte Fassung."
                    .into(),
            ));
        };
        if !form_html::check(&draft, &values_of(&way))
            .problems
            .is_empty()
        {
            return Err(Error::State(
                "Der Entwurf hat noch Fehler. Beheben Sie sie zuerst, dann lässt er sich auf Ihrer Seite ansehen."
                    .into(),
            ));
        }
        let page = match page.map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => p.to_string(),
            None => match &way.preview_page {
                Some(p) => p.clone(),
                None => self.look().await?.map(|l| l.page_url).unwrap_or_default(),
            },
        };
        let hosts = crate::signup_guard::switches(self.store, self.store.mandant())
            .await?
            .form_hosts;
        let rules = crate::form_look::Rules {
            hosts: &hosts,
            local,
            resolver: None,
        };
        let page =
            without_token(crate::form_look::page_address(&page, &rules).map_err(Error::Input)?);
        let token = crate::links::new_token();
        let expires_at = crate::store::millis(now + VALID);
        self.store_link(&way, form, user, &token, expires_at, now)
            .await?;
        sqlx::query("UPDATE optin_ways SET preview_page = ? WHERE id = ?")
            .bind(page.as_str())
            .bind(way.id)
            .execute(self.store.pool())
            .await?;
        let mut url = page;
        url.query_pairs_mut().append_pair(PARAMETER, &token);
        Ok(Link {
            url: url.into(),
            expires_at,
        })
    }

    async fn store_link(
        &self,
        way: &Way,
        form: Option<u64>,
        user: Option<u64>,
        token: &str,
        expires_at: NaiveDateTime,
        now: DateTime<Utc>,
    ) -> Result<(), Error> {
        let pool = self.store.pool();
        sqlx::query("DELETE FROM form_preview_links WHERE expires_at <= ?")
            .bind(crate::store::millis(now))
            .execute(pool)
            .await?;
        let open: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM form_preview_links WHERE mandant_id = ?")
                .bind(self.store.mandant())
                .fetch_one(pool)
                .await?;
        if open >= MAX_LINKS {
            return Err(Error::State(
                "Es gelten schon sehr viele Vorschau-Links. Nutzen Sie einen davon oder warten Sie eine Stunde."
                    .into(),
            ));
        }
        sqlx::query(
            "INSERT INTO form_preview_links (token_hash, mandant_id, form_id, user_id, expires_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(crate::util::sha256_hex(token.as_bytes()))
        .bind(self.store.mandant())
        .bind(form.map(|_| way.id))
        .bind(user)
        .bind(expires_at)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// The draft for the holder of a link, or why there is none.
    async fn linked_draft(
        &self,
        way: &Way,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<(Preview, Vec<Part>), StoreError> {
        let nothing = |why| Ok((why, Vec::new()));
        let link: Option<(u64, Option<u64>, NaiveDateTime)> = sqlx::query_as(
            "SELECT mandant_id, form_id, expires_at FROM form_preview_links \
             WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(crate::util::sha256_hex(token.as_bytes()))
        .bind(crate::store::millis(now))
        .fetch_optional(self.store.pool())
        .await?;
        let Some((newsletter, form, expires_at)) = link else {
            return nothing(Preview::Expired);
        };
        let reaches = newsletter == self.store.mandant()
            && match form {
                Some(id) => id == way.id,
                None => !way.own_template,
            };
        if !reaches {
            return nothing(Preview::Other);
        }
        let row: Option<Row> = self.row(self.store.pool(), form, false).await?;
        let Some(draft) = row.and_then(|r| r.draft_html) else {
            return nothing(Preview::NoDraft);
        };
        let checked = form_html::check(&draft, &values_of(way));
        if !checked.problems.is_empty() {
            return nothing(Preview::Invalid);
        }
        let until = expires_at
            .and_utc()
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        Ok((
            Preview::Draft { until },
            // No bot check: these fields send nothing.
            form_html::with_check(checked.parts, None),
        ))
    }
}

/// The fields for a page that was opened with a link; everything but a draft comes with what is published.
pub async fn linked(
    store: &Store,
    public_url: &str,
    way: &Way,
    token: &str,
    now: DateTime<Utc>,
) -> Result<(Vec<Part>, Preview), StoreError> {
    match (Templates { store }).linked_draft(way, token, now).await? {
        (Preview::Draft { until }, parts) => Ok((parts, Preview::Draft { until })),
        (why, _) => Ok((published(store, public_url, way).await?, why)),
    }
}

/// An address copied from an earlier preview brings its old token along.
fn without_token(mut page: url::Url) -> url::Url {
    let kept: Vec<(String, String)> = page
        .query_pairs()
        .filter(|(k, _)| k != PARAMETER)
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if page.query().is_some() {
        page.set_query(None);
        if !kept.is_empty() {
            page.query_pairs_mut().extend_pairs(kept);
        }
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_token_leaves_the_address_and_nothing_else_does() {
        for (given, kept) in [
            ("https://a.example.test/x", "https://a.example.test/x"),
            (
                "https://a.example.test/x?nl-preview=1",
                "https://a.example.test/x",
            ),
            (
                "https://a.example.test/?p=2&nl-preview=1&q=a%20b",
                "https://a.example.test/?p=2&q=a+b",
            ),
        ] {
            assert_eq!(without_token(given.parse().unwrap()).as_str(), kept);
        }
    }
}

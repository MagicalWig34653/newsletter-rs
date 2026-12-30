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
/// Links of one person for a newsletter that work at the same time; a further one ends the oldest.
const MAX_LINKS: i64 = 10;

/// What a link is made of besides the draft.
pub struct Wanted<'a> {
    /// For the newsletter's template: the form to see it in.
    pub shown: Option<u64>,
    /// Without it the one from last time.
    pub page: Option<&'a str>,
    /// `http` and any port, for development.
    pub local: bool,
    pub user: Option<u64>,
    /// Offer the page to everybody next time. Only for people who may change the forms.
    pub remember: bool,
}

#[derive(Debug, Serialize)]
pub struct Link {
    pub url: String,
    pub expires_at: NaiveDateTime,
    /// Form and page for the audit log, without the token.
    #[serde(skip)]
    pub about: String,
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
    /// A link to a page that shows the draft: of the form's own HTML, or of the newsletter's template.
    pub async fn preview_link(
        &self,
        form: Option<u64>,
        wanted: Wanted<'_>,
        now: DateTime<Utc>,
    ) -> Result<Link, Error> {
        let way = match form.or(wanted.shown) {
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
        let page = match wanted.page.map(str::trim).filter(|p| !p.is_empty()) {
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
            local: wanted.local,
            resolver: None,
        };
        let page =
            without_token(crate::form_look::page_address(&page, &rules).map_err(Error::Input)?);
        if wanted.remember {
            sqlx::query("UPDATE optin_ways SET preview_page = ? WHERE id = ?")
                .bind(page.as_str())
                .bind(way.id)
                .execute(self.store.pool())
                .await?;
        }
        let token = crate::links::new_token();
        let expires_at = crate::store::millis(now + VALID);
        self.store_link(form, wanted.user, &token, expires_at, now)
            .await?;
        let about = format!(
            "{}, {}{}",
            way.name,
            page.host_str().unwrap_or_default(),
            page.path()
        );
        let mut url = page;
        url.query_pairs_mut().append_pair(PARAMETER, &token);
        Ok(Link {
            url: url.into(),
            expires_at,
            about,
        })
    }

    async fn store_link(
        &self,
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
        sqlx::query(
            "INSERT INTO form_preview_links (token_hash, mandant_id, form_id, user_id, expires_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(crate::util::sha256_hex(token.as_bytes()))
        .bind(self.store.mandant())
        .bind(form)
        .bind(user)
        .bind(expires_at)
        .execute(pool)
        .await?;
        // Important: after the insert, so that of several requests at once the last one counts them all.
        let over: Vec<u64> = sqlx::query_scalar(
            "SELECT id FROM form_preview_links WHERE mandant_id = ? AND user_id <=> ? \
             ORDER BY id DESC LIMIT 1000 OFFSET ?",
        )
        .bind(self.store.mandant())
        .bind(user)
        .bind(MAX_LINKS)
        .fetch_all(pool)
        .await?;
        for id in over {
            sqlx::query("DELETE FROM form_preview_links WHERE id = ?")
                .bind(id)
                .execute(pool)
                .await?;
        }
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
        let link: Option<(u64, Option<u64>, Option<u64>, NaiveDateTime)> = sqlx::query_as(
            "SELECT mandant_id, form_id, user_id, expires_at FROM form_preview_links \
             WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(crate::util::sha256_hex(token.as_bytes()))
        .bind(crate::store::millis(now))
        .fetch_optional(self.store.pool())
        .await?;
        let Some((newsletter, form, user, expires_at)) = link else {
            return nothing(Preview::Expired);
        };
        // A link ends with the access of the person who made it.
        if let Some(user) = user
            && !crate::permissions::access(self.store, user)
                .await?
                .allows("kontakte.lesen", newsletter)
        {
            return nothing(Preview::Expired);
        }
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

/// An address copied from an earlier preview brings its old token along. The rest of it stays letter for letter.
fn without_token(mut page: url::Url) -> url::Url {
    let Some(query) = page.query() else {
        return page;
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            url::form_urlencoded::parse(pair.as_bytes()).all(|(key, _)| key != PARAMETER)
        })
        .collect();
    let kept = kept.join("&");
    page.set_query((!kept.is_empty()).then_some(&kept));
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
                "https://a.example.test/?/newsletter",
                "https://a.example.test/?/newsletter",
            ),
            (
                "https://a.example.test/?q=%E4&nl%2Dpreview=1",
                "https://a.example.test/?q=%E4",
            ),
            (
                "https://a.example.test/?p=2&nl-preview=1&q=a%20b",
                "https://a.example.test/?p=2&q=a%20b",
            ),
        ] {
            assert_eq!(without_token(given.parse().unwrap()).as_str(), kept);
        }
    }
}

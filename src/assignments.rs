//! Assigning tags to addresses, with a confirmation mail or without (card BD23868F, concept "address tags and
//! groups"). The newsletter tag is not a second list: it is the subscription itself (`contacts.status`, mirrored
//! into `abos`). A tag without confirmation gets an entry marked `ohne_bestaetigung`, so sends, unsubscribe link
//! and proof work exactly as for an entry the person made. Nothing here lifts an unsubscribe.

use crate::german_time::german_time;
use crate::permissions::Scope;
use crate::store::{Store, StoreError, confirm_ttl, millis, norm_key};
use crate::tags::Tag;
use chrono::{DateTime, NaiveDateTime, Utc};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Tags are never confirmed by mail; only the newsletter is (user-facing text).
pub const TAG_WITHOUT_MAIL: &str = "Ein Tag braucht keine Bestätigungs-Mail. Er gilt sofort; nur die Anmeldung zum Newsletter wird per Mail bestätigt.";

/// What is assigned or removed: a plain tag or the newsletter itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tag(u64),
    Newsletter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Email,
    None,
}

/// Why the newsletter tag goes away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Set by mistake: can be set again.
    Wrong,
    /// The person does not want it any more: an unsubscribe.
    Unwanted,
}

/// Who acts, for the audit log.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub user: Option<u64>,
    /// `verwaltung` or `assistent`.
    pub channel: &'static str,
}

/// Why an address is left out, in the order of the counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skip {
    HasTag,
    Waiting,
    Unsubscribed,
    NotUnsubscribed,
    Undeliverable,
    Unconfirmed,
    RecentlyMailed,
}

#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
pub struct Skipped {
    pub has_tag: u64,
    pub waiting: u64,
    pub unsubscribed: u64,
    pub not_unsubscribed: u64,
    pub undeliverable: u64,
    pub unconfirmed: u64,
    pub recently_mailed: u64,
}

impl Skipped {
    fn count(&mut self, skip: Skip) {
        *match skip {
            Skip::HasTag => &mut self.has_tag,
            Skip::Waiting => &mut self.waiting,
            Skip::Unsubscribed => &mut self.unsubscribed,
            Skip::NotUnsubscribed => &mut self.not_unsubscribed,
            Skip::Undeliverable => &mut self.undeliverable,
            Skip::Unconfirmed => &mut self.unconfirmed,
            Skip::RecentlyMailed => &mut self.recently_mailed,
        } += 1;
    }

    /// German summary for people, e.g. `2 haben sich selbst abgemeldet`.
    pub fn text(&self) -> String {
        let one_or = |n: u64, one: &str, many: &str| {
            (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
        };
        [
            one_or(self.has_tag, "hat den Tag schon", "haben den Tag schon"),
            one_or(
                self.waiting,
                "wartet auf die Bestätigung",
                "warten auf die Bestätigung",
            ),
            one_or(
                self.unsubscribed,
                "hat sich abgemeldet",
                "haben sich abgemeldet",
            ),
            one_or(
                self.not_unsubscribed,
                "hat sich nicht abgemeldet",
                "haben sich nicht abgemeldet",
            ),
            one_or(self.undeliverable, "ist unzustellbar", "sind unzustellbar"),
            one_or(
                self.unconfirmed,
                "hat die eigene Adresse noch nie bestätigt",
                "haben die eigene Adresse noch nie bestätigt",
            ),
            one_or(
                self.recently_mailed,
                "bekam gerade erst eine Mail",
                "bekamen gerade erst eine Mail",
            ),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

/// Result of a preview or of an assignment.
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct Outcome {
    pub name: String,
    pub matched: u64,
    pub eligible: u64,
    pub assigned: u64,
    pub queued: u64,
    pub skipped: Skipped,
}

#[derive(sqlx::FromRow)]
struct Person {
    id: u64,
    email: String,
    status: String,
    confirmed_at: Option<NaiveDateTime>,
    ohne_bestaetigung: bool,
    confirm_token: Option<String>,
    confirm_expires_at: Option<NaiveDateTime>,
    request_email: Option<String>,
}

impl Person {
    /// An open request to subscribe (not an address change).
    fn waiting(&self, now: DateTime<Utc>) -> bool {
        self.status != "subscribed"
            && self.request_email.is_none()
            && self.confirm_token.is_some()
            && self.confirm_expires_at.is_some_and(|e| e >= millis(now))
    }
}

/// The list entry of a newsletter a person left.
#[derive(sqlx::FromRow)]
struct Left {
    id: u64,
    newsletter_id: u64,
    confirm_token: Option<String>,
    confirm_expires_at: Option<NaiveDateTime>,
    unsubscribed_at: Option<NaiveDateTime>,
}

impl Left {
    /// A request to subscribe again is already open (not an address change).
    fn waiting(&self, p: &Person, now: DateTime<Utc>) -> bool {
        p.request_email.is_none()
            && self.confirm_token.is_some()
            && self.confirm_expires_at.is_some_and(|e| e >= millis(now))
    }
}

/// Subscribes the list entry at once; the person mirrors it.
async fn subscribe_again(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    p: &Person,
    left: &Left,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    crate::abos::keep_proof(tx, left.id).await?;
    // nl-frei: the newsletter was chosen within the caller's scope
    sqlx::query(
        // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
        "UPDATE abos SET status = 'subscribed', ohne_bestaetigung = IF(confirmed_at IS NULL, 1, ohne_bestaetigung), \
         source = IF(confirmed_at IS NULL, ?, source), signup_at = COALESCE(signup_at, ?), unsubscribed_at = NULL, \
         confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, request_ip = NULL, \
         request_source = NULL, request_consent_version = NULL, \
         unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
    )
    .bind(SOURCE_UNCONFIRMED)
    .bind(millis(now))
    .bind(crate::links::new_token())
    .bind(left.id)
    .execute(&mut **tx)
    .await?;
    crate::abos::person_spiegeln(tx, p.id).await?;
    Ok(())
}

// nl-frei: every caller passes ids already filtered by its scope (`Scope::contacts_sql`)
const PERSON: &str = "SELECT id, email, status, confirmed_at, ohne_bestaetigung, confirm_token, \
     confirm_expires_at, request_email FROM contacts WHERE id = ? AND mandant_id = ? FOR UPDATE";

impl Store {
    /// The newsletter as a tag target. Until stage D there is exactly one per customer whose state the person
    /// carries; with more, its tag is not offered.
    pub async fn newsletter_target(&self) -> Result<Option<(u64, String)>, StoreError> {
        let all: Vec<(u64, String)> =
            sqlx::query_as("SELECT id, name FROM newsletters WHERE mandant_id = ?")
                .bind(self.mandant())
                .fetch_all(self.pool())
                .await?;
        Ok(match all.as_slice() {
            // „Newsletter 1“ is the internal default name; with one newsletter nobody gets to see it.
            [(id, name)] if name == "Newsletter 1" => Some((*id, "Newsletter".into())),
            [one] => Some(one.clone()),
            _ => None,
        })
    }

    async fn target_name(&self, target: Target) -> Result<(String, Option<Tag>), StoreError> {
        match target {
            Target::Tag(id) => {
                let tag = self.tag(id).await?;
                Ok((tag.name.clone(), Some(tag)))
            }
            Target::Newsletter => {
                let (_, name) = self
                    .newsletter_target()
                    .await?
                    .ok_or(StoreError::NotFound)?;
                Ok((name, None))
            }
        }
    }

    /// Assigns the target to these people (already filtered by the caller's scope). With `dry_run` only the
    /// numbers, nothing is written.
    #[allow(clippy::too_many_arguments)]
    pub async fn assign(
        &self,
        target: Target,
        confirmation: Confirmation,
        contacts: &[u64],
        actor: Actor,
        dry_run: bool,
        now: DateTime<Utc>,
    ) -> Result<Outcome, StoreError> {
        let (name, tag) = self.target_name(target).await?;
        // A tag never asks for a confirmation: only the newsletter itself is confirmed by mail.
        let confirmation = if tag.is_some() {
            Confirmation::None
        } else {
            confirmation
        };
        let mut outcome = Outcome {
            name: name.clone(),
            ..Outcome::default()
        };
        let mut ids = contacts.to_vec();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let mut tx = self.pool().begin().await?;
            // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`), same customer checked here
            let person: Option<Person> = sqlx::query_as(PERSON)
                .bind(id)
                .bind(self.mandant())
                .fetch_optional(&mut *tx)
                .await?;
            let Some(person) = person else { continue };
            outcome.matched += 1;
            if let Some(skip) = self
                .skip(&mut tx, &person, tag.as_ref(), confirmation, now)
                .await?
            {
                outcome.skipped.count(skip);
                continue;
            }
            outcome.eligible += 1;
            if dry_run {
                continue;
            }
            match (confirmation, tag.as_ref()) {
                (Confirmation::None, tag) => {
                    self.assign_now(&mut tx, &person, tag, actor, now).await?;
                    outcome.assigned += 1;
                }
                (Confirmation::Email, _) => {
                    self.request_newsletter(&mut tx, &person, actor, now)
                        .await?;
                    outcome.queued += 1;
                }
            }
            let (action, how) = match confirmation {
                Confirmation::None => (
                    "kontakt.tag_ohne_bestaetigung",
                    "ohne Bestätigung zugeordnet",
                ),
                Confirmation::Email => (
                    "kontakt.tag_bestaetigung_angefordert",
                    "Bestätigungs-Mail angefordert",
                ),
            };
            let kind = if tag.is_none() { "Newsletter" } else { "Tag" };
            crate::benutzer::protokollieren(
                &mut *tx,
                self.mandant(),
                actor.user,
                actor.channel,
                action,
                ("contact", Some(person.id)),
                // Never the address: the entry names the recipient by number.
                &format!("{how}: {kind} „{name}“"),
                now,
            )
            .await?;
            tx.commit().await?;
        }
        Ok(outcome)
    }

    /// Subscribes people who unsubscribed again, at the newsletter they left (the latest one within `scope`). With a
    /// confirmation mail only the click subscribes (a mail is queued, nothing else changes); without one the person
    /// is subscribed at once and the entry says so. Undeliverable addresses and anybody who did not unsubscribe are
    /// left out; deleted addresses are not in the list at all.
    pub async fn resubscribe(
        &self,
        confirmation: Confirmation,
        contacts: &[u64],
        scope: &Scope,
        actor: Actor,
        dry_run: bool,
        now: DateTime<Utc>,
    ) -> Result<Outcome, StoreError> {
        let own: String = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = ?")
            .bind(self.mandant())
            .fetch_one(self.pool())
            .await?;
        let mut outcome = Outcome {
            name: own.clone(),
            ..Outcome::default()
        };
        let mut ids = contacts.to_vec();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let mut tx = self.pool().begin().await?;
            // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`), same customer checked here
            let person: Option<Person> = sqlx::query_as(PERSON)
                .bind(id)
                .bind(self.mandant())
                .fetch_optional(&mut *tx)
                .await?;
            let Some(person) = person else { continue };
            outcome.matched += 1;
            if person.status == "cleaned" {
                outcome.skipped.count(Skip::Undeliverable);
                continue;
            }
            crate::newsletter::abo_abgleichen(&mut tx, person.id).await?;
            // nl-frei: the newsletters outside the caller's scope are dropped right below
            let left: Vec<Left> = sqlx::query_as(
                // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
                "SELECT id, newsletter_id, confirm_token, confirm_expires_at, unsubscribed_at FROM abos \
                 WHERE contact_id = ? AND status = 'unsubscribed' ORDER BY unsubscribed_at DESC, id FOR UPDATE",
            )
            .bind(person.id)
            .fetch_all(&mut *tx)
            .await?;
            let Some(left) = left.into_iter().find(|l| scope.includes(l.newsletter_id)) else {
                outcome.skipped.count(Skip::NotUnsubscribed);
                continue;
            };
            let skip = if confirmation == Confirmation::None {
                (!confirmed(&mut tx, &person).await?).then_some(Skip::Unconfirmed)
            } else if left.waiting(&person, now) {
                Some(Skip::Waiting)
            } else if self
                .bestaetigung_gesperrt(person.id, left.newsletter_id, now)
                .await?
            {
                Some(Skip::RecentlyMailed)
            } else {
                None
            };
            if let Some(skip) = skip {
                outcome.skipped.count(skip);
                continue;
            }
            outcome.eligible += 1;
            if dry_run {
                continue;
            }
            let list = self.newsletter(left.newsletter_id).await?;
            // „Newsletter 1“ is the internal default name; people know the name of the newsletter.
            let name = if list.name == "Newsletter 1" {
                own.clone()
            } else {
                list.name.clone()
            };
            let (action, how) = match confirmation {
                Confirmation::None => {
                    subscribe_again(&mut tx, &person, &left, now).await?;
                    outcome.assigned += 1;
                    (
                        "kontakt.wieder_anmelden_ohne_bestaetigung",
                        "ohne Bestätigung wieder angemeldet",
                    )
                }
                Confirmation::Email => {
                    self.request_again(&mut tx, &person, &left, list.standard == 1, actor, now)
                        .await?;
                    outcome.queued += 1;
                    (
                        "kontakt.wieder_anmelden_bestaetigung",
                        "Bestätigungs-Mail zum Wiederanmelden angefordert",
                    )
                }
            };
            crate::benutzer::protokollieren(
                &mut *tx,
                self.mandant(),
                actor.user,
                actor.channel,
                action,
                ("contact", Some(person.id)),
                &format!(
                    "{how}: Newsletter „{name}“{}",
                    left.unsubscribed_at
                        .map(|d| format!(
                            " (abgemeldet seit {})",
                            german_time(d.and_utc()).format("%d.%m.%Y")
                        ))
                        .unwrap_or_default()
                ),
                now,
            )
            .await?;
            tx.commit().await?;
        }
        Ok(outcome)
    }

    /// Opens the request to subscribe again at the newsletter the person left and queues its confirmation mail.
    async fn request_again(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        p: &Person,
        left: &Left,
        standard: bool,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let token = crate::links::new_token();
        let version: Option<String> =
            sqlx::query_scalar("SELECT einwilligung_version FROM newsletters WHERE id = ?")
                .bind(left.newsletter_id)
                .fetch_one(&mut **tx)
                .await?;
        let version = version.unwrap_or_else(|| crate::newsletter::STANDARD_EINWILLIGUNG.into());
        let expires = millis(now + confirm_ttl());
        // nl-frei: the newsletter was chosen within the caller's scope
        for (query, id) in [
            (
                // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
                "UPDATE abos SET request_source = ?, request_consent_version = ?, request_at = ?, request_ip = NULL, \
                 request_consent_wording = NULL, confirm_token = ?, confirm_expires_at = ?, unsubscribe_token = COALESCE(unsubscribe_token, ?) \
                 WHERE id = ?",
                left.id,
            ),
            (
                // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
                "UPDATE contacts SET request_source = ?, request_consent_version = ?, request_at = ?, \
                 request_ip = NULL, request_email = NULL, confirm_token = ?, confirm_expires_at = ?, \
                 unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
                p.id,
            ),
        ] {
            sqlx::query(query)
                .bind(actor.channel)
                .bind(&version)
                .bind(millis(now))
                .bind(&token)
                .bind(expires)
                .bind(crate::links::new_token())
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
        sqlx::query("INSERT INTO notify_log (contact_id, kind, sent_at) VALUES (?, ?, ?)")
            .bind(p.id)
            .bind(crate::abos::mail_art(left.newsletter_id, standard))
            .bind(millis(now))
            .execute(&mut **tx)
            .await?;
        enqueue(tx, self.mandant(), p.id, 0, &token, now).await
    }

    async fn skip(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        p: &Person,
        tag: Option<&Tag>,
        confirmation: Confirmation,
        now: DateTime<Utc>,
    ) -> Result<Option<Skip>, StoreError> {
        if p.status == "cleaned" {
            return Ok(Some(Skip::Undeliverable));
        }
        // A tag never lifts an unsubscribe: whoever left gets nothing from the administration, on neither way.
        if p.status == "unsubscribed" && tag.is_some() {
            return Ok(Some(Skip::Unsubscribed));
        }
        match tag {
            None => {
                match p.status.as_str() {
                    "subscribed" => return Ok(Some(Skip::HasTag)),
                    "unsubscribed" => return Ok(Some(Skip::Unsubscribed)),
                    _ => {}
                }
                if p.waiting(now) {
                    return Ok(Some(Skip::Waiting));
                }
            }
            Some(tag) => {
                let (has, revoked, valid, open): (i64, i64, i64, i64) = sqlx::query_as(
                    "SELECT \
                       (SELECT COUNT(*) FROM contact_tags WHERE contact_id = ? AND tag_id = ?), \
                       (SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND (contact_id = ? OR email_norm = ?) \
                         AND widerrufen_at IS NOT NULL), \
                       (SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND (contact_id = ? OR email_norm = ?) \
                         AND widerrufen_at IS NULL AND (confirmed_at IS NOT NULL OR ohne_bestaetigung = 1)), \
                       (SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND offen = 1 \
                         AND expires_at >= ?)",
                )
                .bind(p.id)
                .bind(tag.id)
                .bind(tag.id)
                .bind(p.id)
                .bind(norm_key(&p.email))
                .bind(tag.id)
                .bind(p.id)
                .bind(norm_key(&p.email))
                .bind(tag.id)
                .bind(norm_key(&p.email))
                .bind(millis(now))
                .fetch_one(&mut **tx)
                .await?;
                if has > 0 {
                    return Ok(Some(Skip::HasTag));
                }
                if revoked > 0 && valid == 0 {
                    return Ok(Some(Skip::Unsubscribed));
                }
                if open > 0 {
                    return Ok(Some(Skip::Waiting));
                }
            }
        }
        match confirmation {
            Confirmation::None if !confirmed(tx, p).await? => Ok(Some(Skip::Unconfirmed)),
            Confirmation::Email if tag.is_none() && self.confirm_blocked(p.id, now).await? => {
                Ok(Some(Skip::RecentlyMailed))
            }
            _ => Ok(None),
        }
    }

    /// Whether the signup confirmation for the one newsletter went out recently.
    async fn confirm_blocked(&self, contact: u64, now: DateTime<Utc>) -> Result<bool, StoreError> {
        match self.newsletter_target().await? {
            Some((id, _)) => self.bestaetigung_gesperrt(contact, id, now).await,
            None => Ok(false),
        }
    }

    async fn assign_now(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        p: &Person,
        tag: Option<&Tag>,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let at = millis(now);
        let Some(tag) = tag else {
            // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
            sqlx::query(
                "UPDATE contacts SET status = 'subscribed', ohne_bestaetigung = IF(confirmed_at IS NULL, 1, ohne_bestaetigung), \
                 source = IF(confirmed_at IS NULL, ?, source), \
                 signup_at = COALESCE(signup_at, ?), unsubscribed_at = NULL, \
                 confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, request_ip = NULL, \
                 request_source = NULL, request_consent_version = NULL, \
                 unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
            )
            .bind(SOURCE_UNCONFIRMED)
            .bind(at)
            .bind(crate::links::new_token())
            .bind(p.id)
            .execute(&mut **tx)
            .await?;
            crate::newsletter::abo_abgleichen(tx, p.id).await?;
            return Ok(());
        };
        sqlx::query(
            "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, ?, ?)",
        )
        .bind(p.id)
        .bind(tag.id)
        .bind(at)
        .bind(ORIGIN_UNCONFIRMED)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, token, einwilligung_version, \
             quelle, signup_at, expires_at, contact_id, ohne_bestaetigung) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(self.mandant())
        .bind(tag.id)
        .bind(&tag.name)
        .bind(&p.email)
        .bind(crate::links::new_token())
        .bind(STAFF_VERSION)
        .bind(actor.channel)
        .bind(at)
        .bind(at)
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Opens a request to subscribe for a person in the list and queues its confirmation mail.
    async fn request_newsletter(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        p: &Person,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let token = crate::links::new_token();
        let version = crate::newsletter::einwilligung_version(self).await?;
        // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
        sqlx::query(
            // nl-frei: the caller filtered the ids by its scope (`Scope::contacts_sql`)
            "UPDATE contacts SET request_source = ?, request_consent_version = ?, request_at = ?, \
             request_ip = NULL, request_email = NULL, confirm_token = ?, confirm_expires_at = ?, \
             unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
        )
        .bind(actor.channel)
        .bind(version)
        .bind(millis(now))
        .bind(&token)
        .bind(millis(now + confirm_ttl()))
        .bind(crate::links::new_token())
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO notify_log (contact_id, kind, sent_at) VALUES (?, 'bestaetigen', ?)",
        )
        .bind(p.id)
        .bind(millis(now))
        .execute(&mut **tx)
        .await?;
        crate::newsletter::abo_abgleichen(tx, p.id).await?;
        enqueue(tx, self.mandant(), p.id, 0, &token, now).await
    }

    /// Removes a tag from a person the caller may change, and logs it. `reason` and `all` (end every other tag
    /// too) count for the newsletter tag only. Returns the name of what was removed.
    pub async fn unassign(
        &self,
        target: Target,
        reason: Reason,
        all: bool,
        contact_id: u64,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<String, StoreError> {
        let (name, _) = self.target_name(target).await?;
        let details = match target {
            Target::Tag(id) => {
                self.remove_tag(contact_id, id).await?;
                name.clone()
            }
            Target::Newsletter if reason == Reason::Wrong => {
                self.remove_newsletter_mistake(contact_id).await?;
                format!("Newsletter „{name}“, falsch zugeordnet")
            }
            Target::Newsletter => {
                // nl-frei: the caller checked the contact (`kontakt_gate` / scope)
                let status: Option<String> = sqlx::query_scalar(
                    "SELECT status FROM contacts WHERE id = ? AND mandant_id = ?",
                )
                .bind(contact_id)
                .bind(self.mandant())
                .fetch_optional(self.pool())
                .await?;
                match status.as_deref() {
                    None => return Err(StoreError::NotFound),
                    Some("ohne") => {
                        return Err(StoreError::State(
                            "Diese Adresse hat den Newsletter nicht.".into(),
                        ));
                    }
                    Some(_) => {}
                }
                self.abmelden_im_umfang(contact_id, &crate::permissions::Scope::All, now)
                    .await?;
                if all {
                    self.withdraw_all_tags(contact_id, now).await?;
                }
                let also = if all { ", auch alle anderen Tags" } else { "" };
                format!("Newsletter „{name}“, die Person möchte das nicht mehr{also}")
            }
        };
        crate::benutzer::protokollieren(
            self.pool(),
            self.mandant(),
            actor.user,
            actor.channel,
            "kontakt.tag_entfernen",
            ("contact", Some(contact_id)),
            &details,
            now,
        )
        .await?;
        Ok(name)
    }

    /// Of these people, those of this customer within `scope` (the SQL filter of the caller for `contacts c`).
    pub async fn contacts_in_scope(
        &self,
        ids: &[u64],
        scope: &str,
    ) -> Result<Vec<u64>, StoreError> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let list = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        // nl-frei: `scope` is `Scope::contacts_sql` of the caller
        let q = format!(
            "SELECT c.id FROM contacts c WHERE c.mandant_id = ? AND c.id IN ({list}) AND {scope}"
        );
        Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// Removes a plain tag by hand: the proof of an entry stays, an open request ends.
    async fn remove_tag(&self, contact_id: u64, tag_id: u64) -> Result<(), StoreError> {
        self.tag(tag_id).await?;
        // nl-frei: the caller checked the contact (`kontakt_gate` / scope)
        let email: String =
            sqlx::query_scalar("SELECT email FROM contacts WHERE id = ? AND mandant_id = ?")
                .bind(contact_id)
                .bind(self.mandant())
                .fetch_optional(self.pool())
                .await?
                .ok_or(StoreError::NotFound)?;
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM contact_tags WHERE contact_id = ? AND tag_id = ?")
            .bind(contact_id)
            .bind(tag_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND offen = 1",
        )
        .bind(tag_id)
        .bind(norm_key(&email))
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM confirmation_queue WHERE contact_id = ? AND tag_id = ?")
            .bind(contact_id)
            .bind(tag_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Removes the newsletter tag as set by mistake: no subscription any more, can be set again, and an open
    /// confirmation link stops working.
    async fn remove_newsletter_mistake(&self, contact_id: u64) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        // nl-frei: the caller checked the contact (`kontakt_gate` / scope)
        let changed = sqlx::query(
            "UPDATE contacts SET status = 'ohne', confirm_token = NULL, confirm_expires_at = NULL, \
             request_at = NULL, request_ip = NULL, request_source = NULL, request_consent_version = NULL \
             WHERE id = ? AND mandant_id = ? AND (status IN ('pending', 'subscribed') \
             OR (status = 'ohne' AND confirm_token IS NOT NULL))",
        )
        .bind(contact_id)
        .bind(self.mandant())
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(StoreError::State(
                "Diese Adresse hat den Newsletter nicht.".into(),
            ));
        }
        sqlx::query("DELETE FROM confirmation_queue WHERE contact_id = ? AND tag_id = 0")
            .bind(contact_id)
            .execute(&mut *tx)
            .await?;
        crate::newsletter::abo_abgleichen(&mut tx, contact_id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The person wants no mail at all: ends every tag too, as their own withdrawal (nothing sets them again).
    async fn withdraw_all_tags(
        &self,
        contact_id: u64,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        // nl-frei: the caller checked the contact (`kontakt_gate` / scope)
        let email: String =
            sqlx::query_scalar("SELECT email FROM contacts WHERE id = ? AND mandant_id = ?")
                .bind(contact_id)
                .bind(self.mandant())
                .fetch_optional(self.pool())
                .await?
                .ok_or(StoreError::NotFound)?;
        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "UPDATE tag_anmeldungen SET widerrufen_at = ?, offen = NULL WHERE mandant_id = ? \
             AND (contact_id = ? OR email_norm = ?) AND widerrufen_at IS NULL",
        )
        .bind(millis(now))
        .bind(self.mandant())
        .bind(contact_id)
        .bind(norm_key(&email))
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM contact_tags WHERE contact_id = ?")
            .bind(contact_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM confirmation_queue WHERE contact_id = ?")
            .bind(contact_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Tag marks of several people for the list and the detail page: the newsletter first, then tags, each with
    /// `state` `active`, `waiting` or (newsletter only) `unsubscribed`.
    pub async fn tag_marks(
        &self,
        people: &[u64],
        now: DateTime<Utc>,
    ) -> Result<HashMap<u64, Vec<Value>>, StoreError> {
        let mut marks: HashMap<u64, Vec<Value>> = HashMap::new();
        if people.is_empty() {
            return Ok(marks);
        }
        // Numbers only, the customer stays a parameter.
        let ids = people
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        if let Some((_, name)) = self.newsletter_target().await? {
            // nl-frei: the ids come from a query filtered by scope (`Scope::contacts_sql`)
            let q = format!(
                "SELECT id, email, status, confirmed_at, ohne_bestaetigung, confirm_token, confirm_expires_at, \
                 request_email FROM contacts WHERE mandant_id = ? AND id IN ({ids})"
            );
            let rows: Vec<Person> = sqlx::query_as(sqlx::AssertSqlSafe(q))
                .bind(self.mandant())
                .fetch_all(self.pool())
                .await?;
            for p in rows {
                let state = match p.status.as_str() {
                    "subscribed" => "active",
                    // A mail asking to subscribe again is on its way: show that instead of the old state.
                    "unsubscribed" if p.waiting(now) => "waiting",
                    "unsubscribed" => "unsubscribed",
                    "cleaned" => continue,
                    _ if p.waiting(now) => "waiting",
                    _ => continue,
                };
                marks.entry(p.id).or_default().push(json!({
                    "id": null, "newsletter": true, "name": name, "state": state,
                    "without_confirmation": state == "active" && p.ohne_bestaetigung,
                }));
            }
        }
        for (person, tags) in self.tags_von(people).await? {
            let out = marks.entry(person).or_default();
            out.extend(tags.into_iter().map(|t| {
                json!({"id": t["id"], "newsletter": false, "name": t["name"], "state": "active"})
            }));
        }
        // nl-frei: only the ids of a list already filtered by scope (`Scope::contacts_sql`)
        let q = format!(
            "SELECT c.id, t.id, t.name FROM contacts c \
             JOIN tag_anmeldungen a ON a.mandant_id = c.mandant_id AND a.email_norm = c.email_norm AND a.offen = 1 \
             JOIN tags t ON t.id = a.tag_id \
             WHERE c.mandant_id = ? AND c.id IN ({ids}) AND a.expires_at >= ? \
             AND NOT EXISTS (SELECT 1 FROM contact_tags ct WHERE ct.contact_id = c.id AND ct.tag_id = t.id) \
             ORDER BY t.name"
        );
        // nl-frei: the ids come from a query filtered by scope (`Scope::contacts_sql`)
        let waiting: Vec<(u64, u64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .bind(millis(now))
            .fetch_all(self.pool())
            .await?;
        for (person, id, name) in waiting {
            marks
                .entry(person)
                .or_default()
                .push(json!({"id": id, "newsletter": false, "name": name, "state": "waiting"}));
        }
        Ok(marks)
    }
}

/// `source` of an address or entry assigned by staff without a confirmation.
pub const SOURCE_UNCONFIRMED: &str = "staff_unconfirmed";
/// Origin of a tag at an address assigned without confirmation.
pub const ORIGIN_UNCONFIRMED: &str = "unconfirmed";
/// Consent version of entries staff made.
pub(crate) const STAFF_VERSION: &str = "staff";

/// Whether the person ever confirmed something themselves.
async fn confirmed(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    p: &Person,
) -> Result<bool, StoreError> {
    if p.confirmed_at.is_some() || (p.status == "subscribed" && !p.ohne_bestaetigung) {
        return Ok(true);
    }
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tag_anmeldungen WHERE contact_id = ? AND confirmed_at IS NOT NULL",
    )
    .bind(p.id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(n > 0)
}

async fn enqueue(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    customer: u64,
    contact: u64,
    tag: u64,
    token: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "REPLACE INTO confirmation_queue (mandant_id, contact_id, tag_id, token, next_attempt_at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(customer)
    .bind(contact)
    .bind(tag)
    .bind(token)
    .bind(millis(now))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

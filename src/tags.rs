//! Tags and prospect list (concept `docs/konzept-interessentenliste.md`): attributes on addresses and the
//! preregistration with its own double opt-in. A preregistration only sets a tag, never a newsletter subscription.

use crate::abos::ConfirmedBy;
use crate::permissions::Scope;
use crate::store::{Store, StoreError, confirm_ttl, millis, norm_key};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Open, expired requests are kept this long.
const AUFHEBEN_TAGE: i64 = 30;

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize)]
pub struct Tag {
    pub id: u64,
    pub kennung: String,
    pub name: String,
    /// Not stored with the tag: a form without confirmation mail turns it off for its own entry.
    #[serde(skip)]
    pub confirmation_mail: bool,
    #[sqlx(default)]
    pub anzahl: i64,
}

/// A field of the input does not fit: field name and German sentence.
pub type Feldfehler = (&'static str, &'static str);

/// Checked details of a tag.
#[derive(Debug, Clone)]
pub struct TagEingabe {
    pub name: String,
}

/// The confirmation mail of a tag is edited on the page "Mails an Leser" (`signup_mails`), not with the tag.
pub fn eingabe(name: &str) -> Result<TagEingabe, Feldfehler> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err((
            "name",
            "Bitte einen Namen mit höchstens 100 Zeichen eingeben.",
        ));
    }
    Ok(TagEingabe { name: name.into() })
}

/// Self-chosen identifier: lowercase letters, digits, hyphens.
pub fn kennung_pruefen(k: &str) -> Result<(), Feldfehler> {
    if k.len() <= 40
        && !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        Ok(())
    } else {
        Err((
            "kennung",
            "Die Kennung besteht aus Kleinbuchstaben, Ziffern und Bindestrichen (höchstens 40).",
        ))
    }
}

/// What an entry from a public form comes to (`Store::public_entry`).
#[derive(Debug)]
pub enum Entry {
    /// Not a confirmed subscriber yet: the entry waits for the one newsletter confirmation, which the caller
    /// requests as for any signup. A tag never has a confirmation of its own.
    Newsletter,
    /// A confirmed subscriber: the tag is set. `mail`: the info mail may go out (once in 24 hours).
    Known {
        contact: Box<crate::store::Contact>,
        new_tag: bool,
        mail: bool,
    },
    /// No mail: blocked, or the last mail was sent just now.
    Nothing,
}

/// A preregistration as the caller sends it.
#[derive(Debug, Clone)]
pub struct Vormerkung {
    pub email: String,
    pub version: String,
    pub text: Option<String>,
    pub quelle: String,
    pub ip: String,
    pub now: DateTime<Utc>,
}

// The old columns `mail_betreff` and `mail_text` stay for the way back to an older version; migration 0042 copied
// them into `signup_mails`.
const SPALTEN: &str = "t.id, t.kennung, t.name, TRUE AS confirmation_mail";

fn doppelt(e: sqlx::Error) -> StoreError {
    match e.as_database_error() {
        Some(d) if d.is_unique_violation() => {
            StoreError::State(if d.message().contains("tags_kennung") {
                "Diese Kennung gibt es schon.".into()
            } else {
                "Diesen Tag gibt es schon.".into()
            })
        }
        _ => e.into(),
    }
}

impl Store {
    /// The customer's tags with the number of people in scope.
    pub async fn tags(&self, umfang: &Scope) -> Result<Vec<Tag>, StoreError> {
        // nl-frei: the number is filtered with `Scope::contacts_sql`
        let q = format!(
            "SELECT {SPALTEN}, (SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
             WHERE ct.tag_id = t.id AND {}) AS anzahl FROM tags t WHERE t.mandant_id = ? ORDER BY t.name",
            umfang.contacts_sql("c")
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// The tag with this number if it belongs to the customer.
    pub async fn tag(&self, id: u64) -> Result<Tag, StoreError> {
        let q = format!("SELECT {SPALTEN} FROM tags t WHERE t.id = ? AND t.mandant_id = ?");
        sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(id)
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }

    /// The tag with this identifier, otherwise with this name.
    pub async fn tag_finden(&self, wunsch: &str) -> Result<Tag, StoreError> {
        let q = format!(
            "SELECT {SPALTEN} FROM tags t WHERE t.mandant_id = ? AND (t.kennung = ? OR t.name = ?) \
             ORDER BY t.kennung = ? DESC LIMIT 1"
        );
        let w = wunsch.trim();
        sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .bind(w)
            .bind(w)
            .bind(w)
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }

    /// Creates a tag; without `kennung` it is derived from the name.
    pub async fn tag_anlegen(
        &self,
        e: &TagEingabe,
        kennung: Option<&str>,
    ) -> Result<u64, StoreError> {
        let k = match kennung {
            Some(k) => k.to_string(),
            None => {
                let basis = crate::customer::key_from(&e.name, "tag");
                let mut k = basis.clone();
                let mut n = 1;
                loop {
                    let da: i64 = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM tags WHERE mandant_id = ? AND kennung = ?",
                    )
                    .bind(self.mandant())
                    .bind(&k)
                    .fetch_one(self.pool())
                    .await?;
                    if da == 0 {
                        break k;
                    }
                    n += 1;
                    k = format!("{basis}-{n}");
                }
            }
        };
        let r = sqlx::query("INSERT INTO tags (mandant_id, kennung, name) VALUES (?, ?, ?)")
            .bind(self.mandant())
            .bind(&k)
            .bind(&e.name)
            .execute(self.pool())
            .await
            .map_err(doppelt)?;
        Ok(r.last_insert_id())
    }

    /// Changes the name; the identifier stays, so that the website keeps working.
    pub async fn tag_aendern(&self, id: u64, e: &TagEingabe) -> Result<(), StoreError> {
        self.tag(id).await?;
        sqlx::query("UPDATE tags SET name = ? WHERE id = ? AND mandant_id = ?")
            .bind(&e.name)
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await
            .map_err(doppelt)?;
        Ok(())
    }

    /// Deletes the tag including assignments; the consent log stays (with the name).
    pub async fn tag_loeschen(&self, id: u64) -> Result<(), StoreError> {
        let r = sqlx::query("DELETE FROM tags WHERE id = ? AND mandant_id = ?")
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    /// The tags of several people: `{id, name, seit, herkunft}` per person, by name.
    pub async fn tags_von(&self, personen: &[u64]) -> Result<HashMap<u64, Vec<Value>>, StoreError> {
        let mut je: HashMap<u64, Vec<Value>> = HashMap::new();
        if personen.is_empty() {
            return Ok(je);
        }
        let ids: Vec<String> = personen.iter().map(u64::to_string).collect();
        // The numbers are numeric, the customer is passed as a parameter.
        let q = format!(
            "SELECT ct.contact_id, t.id, t.name, ct.seit, ct.herkunft FROM contact_tags ct \
             JOIN tags t ON t.id = ct.tag_id WHERE t.mandant_id = ? AND ct.contact_id IN ({}) ORDER BY t.name",
            ids.join(",")
        );
        let z: Vec<(u64, u64, String, NaiveDateTime, String)> =
            sqlx::query_as(sqlx::AssertSqlSafe(q))
                .bind(self.mandant())
                .fetch_all(self.pool())
                .await?;
        for (person, id, name, seit, herkunft) in z {
            je.entry(person)
                .or_default()
                .push(json!({"id": id, "name": name, "seit": seit, "herkunft": herkunft}));
        }
        Ok(je)
    }

    /// The consent log of a person, including still open requests for their address.
    pub async fn vormerkungen(
        &self,
        contact_id: u64,
        email: &str,
    ) -> Result<Vec<Value>, StoreError> {
        type Zeile = (
            bool,
            String,
            NaiveDateTime,
            Option<NaiveDateTime>,
            Option<NaiveDateTime>,
            String,
            String,
            Option<String>,
        );
        let z: Vec<Zeile> = sqlx::query_as(
            "SELECT ohne_bestaetigung, tag_name, signup_at, confirmed_at, widerrufen_at, quelle, einwilligung_version, einwilligung_text \
             FROM tag_anmeldungen WHERE mandant_id = ? AND (contact_id = ? OR (contact_id IS NULL AND email_norm = ?)) \
             ORDER BY id",
        )
        .bind(self.mandant())
        .bind(contact_id)
        .bind(norm_key(email))
        .fetch_all(self.pool())
        .await?;
        Ok(z.into_iter()
            .map(|(ohne, tag_name, signup_at, confirmed_at, widerrufen_at, quelle, version, text)| {
                json!({"ohne_bestaetigung": ohne, "tag_name": tag_name, "signup_at": signup_at, "confirmed_at": confirmed_at,
                       "widerrufen_at": widerrufen_at, "quelle": quelle, "einwilligung_version": version,
                       "einwilligung_text": text})
            })
            .collect())
    }

    /// The entry from a public form. A confirmed subscriber needs no confirmation: the tag is set at once and the
    /// caller sends the info mail (at most one per person in 24 hours). Everybody else signs up for the newsletter
    /// (one confirmation mail, sent by the caller) and the tag follows with the same click; a tag never asks for a
    /// confirmation of its own. Whoever took this tag back does not get it again from a form.
    pub async fn public_entry(&self, tag: &Tag, v: &Vormerkung) -> Result<Entry, StoreError> {
        let contact = match self.contact_by_email(&v.email).await {
            Ok(c) if c.status == "subscribed" => c,
            Ok(_) | Err(StoreError::NotFound) => {
                if crate::removal::is_blocked(
                    &mut *self.pool().acquire().await?,
                    self.mandant(),
                    &v.email,
                )
                .await?
                {
                    return Ok(Entry::Nothing);
                }
                let waiting = self.keep_request(tag, v).await?;
                return Ok(if waiting {
                    Entry::Newsletter
                } else {
                    Entry::Nothing
                });
            }
            Err(e) => return Err(e),
        };
        if crate::removal::is_blocked(&mut *self.pool().acquire().await?, self.mandant(), &v.email)
            .await?
        {
            return Ok(Entry::Nothing);
        }
        let had_tag: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contact_tags WHERE contact_id = ? AND tag_id = ?",
        )
        .bind(contact.id)
        .bind(tag.id)
        .fetch_one(self.pool())
        .await?;
        let taken_back: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND widerrufen_at IS NOT NULL",
        )
        .bind(tag.id)
        .bind(norm_key(&v.email))
        .fetch_one(self.pool())
        .await?;
        // Whoever took the tag back (or whom the tag was taken from) only gets it again from the administration:
        // anybody could type the address into a form, and a click is not asked for any more.
        if had_tag == 0 && taken_back > 0 {
            return Ok(Entry::Nothing);
        }
        // Sets the tag when it is missing and writes the proof of this entry when there is none yet.
        self.vormerken_sofort(tag, v).await?;
        let mut tx = self.pool().begin().await?;
        let mail = crate::store::notify_daily(&mut tx, contact.id, "already", v.now).await?;
        tx.commit().await?;
        Ok(Entry::Known {
            contact: Box::new(contact),
            new_tag: had_tag == 0,
            mail,
        })
    }

    /// Keeps an entry for a tag. Returns `true` when it waits as an open request: the click on the newsletter
    /// confirmation of the address sets the tag and turns the request into the proof. Returns `false` when
    /// nothing waits: the tag is set at once (the tag needs no confirmation), a subscriber has the tag with proof,
    /// or it was blocked. No mail is sent from here: a tag never has a confirmation of its own.
    pub async fn keep_request(&self, tag: &Tag, v: &Vormerkung) -> Result<bool, StoreError> {
        let key = norm_key(&v.email);
        let now = millis(v.now);
        sqlx::query("DELETE FROM tag_anmeldungen WHERE offen = 1 AND expires_at < ? LIMIT 100")
            .bind(millis(v.now - Duration::days(AUFHEBEN_TAGE)))
            .execute(self.pool())
            .await?;
        // nl-frei: Öffentlicher Weg: an entry of the person, not a view of the administration
        let proven: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN contact_tags ct ON ct.contact_id = c.id AND ct.tag_id = ? \
             JOIN tag_anmeldungen a ON a.contact_id = c.id AND a.tag_id = ct.tag_id \
             WHERE c.mandant_id = ? AND c.email_norm = ? AND a.widerrufen_at IS NULL \
             AND (a.confirmed_at IS NOT NULL OR (a.ohne_bestaetigung = 1 AND ? = 0))",
        )
        .bind(tag.id)
        .bind(self.mandant())
        .bind(&key)
        .bind(tag.confirmation_mail)
        .fetch_one(self.pool())
        .await?;
        // Whoever left the newsletter or never confirmed comes back only through its confirmation mail; neither an
        // earlier proof nor a form without mail stands in for it.
        // nl-frei: Öffentlicher Weg: an entry of the person, not a view of the administration
        let status: Option<String> = sqlx::query_scalar(
            "SELECT status FROM contacts WHERE mandant_id = ? AND email_norm = ?",
        )
        .bind(self.mandant())
        .bind(&key)
        .fetch_optional(self.pool())
        .await?;
        let returning = matches!(status.as_deref(), Some("unsubscribed" | "pending"));
        // An earlier proof for the tag only settles the entry of a subscriber: somebody who holds the tag without
        // the newsletter signs up for it again (card C4B59ABC).
        if proven > 0 && status.as_deref() == Some("subscribed") {
            return Ok(false);
        }
        // Whoever left this tag only returns through the newsletter confirmation, never by a form alone.
        let withdrawn: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? \
             AND widerrufen_at IS NOT NULL",
        )
        .bind(tag.id)
        .bind(&key)
        .fetch_one(self.pool())
        .await?;
        if withdrawn == 0 && !tag.confirmation_mail && !returning {
            self.vormerken_sofort(tag, v).await?;
            return Ok(false);
        }
        let token = crate::links::new_token();
        let exp = millis(v.now + confirm_ttl());
        let open: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND offen = 1",
        )
        .bind(tag.id)
        .bind(&key)
        .fetch_optional(self.pool())
        .await?;
        if let Some(id) = open {
            sqlx::query(
                "UPDATE tag_anmeldungen SET token = ?, email = ?, einwilligung_version = ?, einwilligung_text = ?, \
                 quelle = ?, signup_at = ?, signup_ip = ?, expires_at = ? WHERE id = ?",
            )
            .bind(&token)
            .bind(&v.email)
            .bind(&v.version)
            .bind(&v.text)
            .bind(&v.quelle)
            .bind(now)
            .bind(&v.ip)
            .bind(exp)
            .bind(id)
            .execute(self.pool())
            .await?;
            return Ok(true);
        }
        let r = sqlx::query(
            "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, offen, token, einwilligung_version, \
             einwilligung_text, quelle, signup_at, signup_ip, expires_at) VALUES (?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(tag.id)
        .bind(&tag.name)
        .bind(&v.email)
        .bind(&token)
        .bind(&v.version)
        .bind(&v.text)
        .bind(&v.quelle)
        .bind(now)
        .bind(&v.ip)
        .bind(exp)
        .execute(self.pool())
        .await;
        match r {
            // A parallel request created the same open entry: it waits all the same.
            Err(e)
                if e.as_database_error()
                    .is_some_and(|d| d.is_unique_violation()) =>
            {
                Ok(true)
            }
            Err(e) => Err(e.into()),
            Ok(_) => Ok(true),
        }
    }

    /// Sets the tag without a confirmation mail and writes the proof. The locked row of the person lines up concurrent
    /// requests.
    async fn vormerken_sofort(&self, tag: &Tag, v: &Vormerkung) -> Result<(), StoreError> {
        let key = norm_key(&v.email);
        let now = millis(v.now);
        let mut tx = self.pool().begin().await?;
        let new = NewPerson {
            customer: self.mandant(),
            email: &v.email,
            source: &v.quelle,
            signup_at: now,
            signup_ip: Some(&v.ip),
        };
        let person = add_person_with_tag(&mut tx, new, tag.id, now, None).await?;
        let schon: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND contact_id = ? AND widerrufen_at IS NULL \
             AND (confirmed_at IS NOT NULL OR ohne_bestaetigung = 1) FOR UPDATE",
        )
        .bind(tag.id)
        .bind(person)
        .fetch_one(&mut *tx)
        .await?;
        if schon == 0 {
            // An open request for this address becomes the proof (its link stays valid and changes nothing).
            let offen: Option<u64> = sqlx::query_scalar(
                "SELECT id FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND offen = 1 FOR UPDATE",
            )
            .bind(tag.id)
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await?;
            let q = if offen.is_some() {
                "UPDATE tag_anmeldungen SET mandant_id = ?, tag_id = ?, tag_name = ?, email = ?, token = COALESCE(token, ?), \
                 einwilligung_version = ?, einwilligung_text = ?, quelle = ?, signup_at = ?, signup_ip = ?, \
                 expires_at = ?, contact_id = ?, offen = NULL, ohne_bestaetigung = 1 WHERE id = ?"
            } else {
                "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, token, einwilligung_version, \
                 einwilligung_text, quelle, signup_at, signup_ip, expires_at, contact_id, ohne_bestaetigung) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)"
            };
            let mut q = sqlx::query(q)
                .bind(self.mandant())
                .bind(tag.id)
                .bind(&tag.name)
                .bind(&v.email)
                .bind(crate::links::new_token())
                .bind(&v.version)
                .bind(&v.text)
                .bind(&v.quelle)
                .bind(now)
                .bind(&v.ip)
                .bind(now)
                .bind(person);
            if let Some(id) = offen {
                q = q.bind(id);
            }
            q.execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Whether the request behind this confirm link already counts.
    pub async fn preregistration_confirmed(&self, token: &str) -> Result<bool, StoreError> {
        let a: Option<Anfrage> = sqlx::query_as(sqlx::AssertSqlSafe(ANFRAGE.to_string()))
            .bind(token)
            .fetch_optional(self.pool())
            .await?;
        Ok(a.is_some_and(|a| {
            a.widerrufen_at.is_none()
                && a.tag_id.is_some()
                && (a.confirmed_at.is_some() || a.ohne_bestaetigung)
        }))
    }

    /// Whether the confirm link is valid; changes nothing.
    /// Returns the name of the tag for the page behind the link.
    pub async fn vormerkung_pruefen(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<String, StoreError> {
        let z: Option<Anfrage> = sqlx::query_as(sqlx::AssertSqlSafe(ANFRAGE.to_string()))
            .bind(token)
            .fetch_optional(self.pool())
            .await?;
        z.ok_or(StoreError::NotFound)?.gueltig(now)?;
        self.tag_zum_link(token).await
    }

    /// Today's name of the tag; if deleted, the one from back then.
    async fn tag_zum_link(&self, token: &str) -> Result<String, StoreError> {
        sqlx::query_scalar(
            "SELECT COALESCE(t.name, a.tag_name) FROM tag_anmeldungen a \
             LEFT JOIN tags t ON t.id = a.tag_id WHERE a.token = ?",
        )
        .bind(token)
        .fetch_optional(self.pool())
        .await?
        .ok_or(StoreError::NotFound)
    }

    /// Confirms a preregistration: creates the person with status `ohne` if needed and sets the tag. For a known person
    /// no field changes. A second call is a success again.
    pub async fn vormerkung_bestaetigen(
        &self,
        token: &str,
        now: DateTime<Utc>,
        ip: &str,
        by: ConfirmedBy,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        let a: Anfrage = sqlx::query_as(sqlx::AssertSqlSafe(format!("{ANFRAGE} FOR UPDATE")))
            .bind(token)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;
        let Some(tag) = a.gueltig(now)? else {
            return Ok(()); // already confirmed
        };
        confirm_request(&mut tx, &a, tag, now, ip, by).await?;
        // The same click confirms what else waited for this mailbox.
        confirm_open_requests(&mut tx, a.mandant_id, &a.email, now, ip, by).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Whether the unsubscribe link is known (it does not expire); names the tags it removes.
    pub async fn austragen_pruefen(&self, link: &str) -> Result<String, StoreError> {
        let (token, campaign) = split_link(link);
        let Some(campaign) = campaign else {
            return self.tag_zum_link(token).await;
        };
        let a: Anfrage = sqlx::query_as(sqlx::AssertSqlSafe(ANFRAGE.to_string()))
            .bind(token)
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)?;
        let names: Vec<String> = mail_tags(&mut *self.pool().acquire().await?, &a, campaign)
            .await?
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        match names.split_last() {
            None => self.tag_zum_link(token).await,
            Some((last, [])) => Ok(last.clone()),
            Some((last, first)) => Ok(format!("{} und {last}", first.join(", "))),
        }
    }

    /// Withdraws the preregistration: removes the tag and records the withdrawal. Newsletter status, contact and log
    /// stay. Repeated calls do not change the time. A link from a mail to several tags (`token.campaign`) removes the
    /// tags of that mail the person entered themselves.
    pub async fn austragen(&self, link: &str, now: DateTime<Utc>) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        leave_tags(&mut tx, link, now).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Whether the person behind this link still has a newsletter it could end, too.
    pub async fn tag_link_subscribed(&self, link: &str) -> Result<bool, StoreError> {
        let mut c = self.pool().acquire().await?;
        let Some((contact, newsletter)) = person_of_link(&mut c, link).await? else {
            return Ok(false);
        };
        // nl-frei: Öffentlicher Weg: the person's own link
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM abos WHERE contact_id = ? AND status = 'subscribed' \
             AND newsletter_id = COALESCE(?, newsletter_id)",
        )
        .bind(contact)
        .bind(newsletter)
        .fetch_one(&mut *c)
        .await?;
        Ok(n > 0)
    }
}

/// The person behind the link of a tag mail and the newsletter that mail belonged to (`None`: a link from before the
/// campaign was named). `None` for an unknown link, or an entry that never became a person.
pub(crate) async fn person_of_link(
    connection: &mut sqlx::MySqlConnection,
    link: &str,
) -> Result<Option<(u64, Option<u64>)>, StoreError> {
    let (token, campaign) = split_link(link);
    // nl-frei: Öffentlicher Weg: the person's own link; the newsletter only selects among their own subscriptions
    Ok(sqlx::query_as(
        "SELECT c.id, (SELECT k.newsletter_id FROM campaigns k JOIN abos a ON a.newsletter_id = k.newsletter_id \
           AND a.contact_id = c.id WHERE k.id = ?) \
         FROM tag_anmeldungen e JOIN contacts c ON c.id = COALESCE(e.contact_id, \
           (SELECT x.id FROM contacts x WHERE x.mandant_id = e.mandant_id AND x.email_norm = e.email_norm)) \
         WHERE e.token = ?",
    )
    .bind(campaign)
    .bind(token)
    .fetch_optional(connection)
    .await?)
}

/// The work of [`Store::austragen`] inside the caller's transaction.
pub(crate) async fn leave_tags(
    tx: &mut sqlx::MySqlConnection,
    link: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (token, campaign) = split_link(link);
    let a: Anfrage = sqlx::query_as(sqlx::AssertSqlSafe(format!("{ANFRAGE} FOR UPDATE")))
        .bind(token)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
    // The link's own entry is withdrawn even if its tag was deleted meanwhile.
    // nl-frei: Öffentlicher Weg (fixed marker of tests/rechte.rs): unsubscribe, not a view of the administration
    sqlx::query(
            "UPDATE tag_anmeldungen SET widerrufen_at = ?, offen = NULL WHERE id = ? AND widerrufen_at IS NULL",
        )
        .bind(millis(now))
        .bind(a.id)
        .execute(&mut *tx)
        .await?;
    let mut tags: Vec<u64> = a.tag_id.into_iter().collect();
    if let Some(campaign) = campaign {
        let more = mail_tags(&mut *tx, &a, campaign).await?;
        tags.extend(more.into_iter().map(|(tag, _)| tag));
    }
    for tag in tags {
        // nl-frei: Öffentlicher Weg: withdrawal, not a view of the administration
        sqlx::query(
            "DELETE ct FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
                 WHERE ct.tag_id = ? AND c.mandant_id = ? AND (c.id = ? OR c.email_norm = ?)",
        )
        .bind(tag)
        .bind(a.mandant_id)
        .bind(a.contact_id)
        .bind(norm_key(&a.email))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
                "UPDATE tag_anmeldungen SET widerrufen_at = ?, offen = NULL WHERE widerrufen_at IS NULL AND \
                 tag_id = ? AND (contact_id = ? OR email_norm = ?)",
            )
            .bind(millis(now))
            .bind(tag)
            .bind(a.contact_id)
            .bind(norm_key(&a.email))
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

/// The person behind a preregistration, as far as it is needed to create the contact.
struct NewPerson<'a> {
    customer: u64,
    email: &'a str,
    source: &'a str,
    signup_at: NaiveDateTime,
    signup_ip: Option<&'a str>,
}

/// Creates the person with status `ohne` if unknown (a known person keeps every field), locks the row until the
/// transaction ends, sets the tag and mirrors the subscription. Returns the contact id.
async fn add_person_with_tag(
    connection: &mut sqlx::MySqlConnection,
    person: NewPerson<'_>,
    tag_id: u64,
    since: NaiveDateTime,
    confirmed: Option<(NaiveDateTime, &str)>,
) -> Result<u64, sqlx::Error> {
    // nl-frei: Öffentlicher Weg: preregistration, not a view of the administration
    sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, signup_at, signup_ip) \
         VALUES (?, ?, 'ohne', ?, ?, ?) ON DUPLICATE KEY UPDATE id = id",
    )
    .bind(person.customer)
    .bind(person.email)
    .bind(person.source)
    .bind(person.signup_at)
    .bind(person.signup_ip)
    .execute(&mut *connection)
    .await?;
    // nl-frei: Öffentlicher Weg: preregistration, not a view of the administration
    let id: u64 = sqlx::query_scalar(
        "SELECT id FROM contacts WHERE mandant_id = ? AND email_norm = ? FOR UPDATE",
    )
    .bind(person.customer)
    .bind(norm_key(person.email))
    .fetch_one(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, ?, 'formular') \
         ON DUPLICATE KEY UPDATE herkunft = 'formular'",
    )
    .bind(id)
    .bind(tag_id)
    .bind(since)
    .execute(&mut *connection)
    .await?;
    // A tag signup is a signup for the newsletter: whoever was only noted becomes a subscriber, with the entry as
    // proof. Subscribers stay as they are; people who left, were cleaned or wait for their own confirmation are not
    // signed up again by it.
    let (confirmed_at, confirm_ip) = confirmed.unzip();
    // nl-frei: Öffentlicher Weg: preregistration, not a view of the administration
    let subscribed = sqlx::query(
        "UPDATE contacts SET status = 'subscribed', ohne_bestaetigung = ?, confirmed_at = ?, confirm_ip = ?, \
         unsubscribed_at = NULL, signup_at = COALESCE(signup_at, ?), \
         unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ? AND status = 'ohne'",
    )
    .bind(confirmed.is_none())
    .bind(confirmed_at)
    .bind(confirm_ip)
    .bind(since)
    .bind(crate::links::new_token())
    .bind(id)
    .execute(&mut *connection)
    .await?
    .rows_affected();
    if subscribed > 0 {
        // With several lists the signup counts for the standard list.
        // nl-frei: Öffentlicher Weg: preregistration, not a view of the administration
        let standard: Option<u64> = sqlx::query_scalar(
            "SELECT n.id FROM newsletters n JOIN contacts c ON c.mandant_id = n.mandant_id \
             WHERE c.id = ? AND n.standard = 1",
        )
        .bind(id)
        .fetch_optional(&mut *connection)
        .await?;
        if let Some(list) = standard {
            crate::newsletter::abo_anlegen(connection, id, list).await?;
        }
    } else {
        crate::newsletter::abo_abgleichen(connection, id).await?;
    }
    Ok(id)
}

/// The tags through which a mail reaches its reader, by name: exactly what the unsubscribe page names and what the
/// click removes. These are the tags they entered themselves and, for a subscriber, every other tag of the mail they
/// have. Without a subscription a tag without an entry never causes a mail, so it stays.
async fn mail_tags(
    connection: &mut sqlx::MySqlConnection,
    a: &Anfrage,
    campaign: u64,
) -> Result<Vec<(u64, String)>, StoreError> {
    // The tags of the campaign, also after it moved to another customer of the same link group.
    // nl-frei: Öffentlicher Weg (fixed marker of tests/rechte.rs): tags of exactly this mail, same link group only
    const OF_MAIL: &str = "SELECT COALESCE(m.new_tag_id, s.tag_id) FROM campaign_tags s \
         JOIN campaigns k ON k.id = s.campaign_id LEFT JOIN moved_tags m ON m.old_tag_id = s.tag_id \
         JOIN mandanten km ON km.id = k.mandant_id JOIN mandanten am ON am.id = ? \
         WHERE k.id = ? AND s.bucket <> 'none' AND COALESCE(km.link_group, km.id) = COALESCE(am.link_group, am.id) \
         UNION SELECT s.tag_id FROM campaign_tags s JOIN campaigns k ON k.id = s.campaign_id \
         WHERE k.id = ? AND s.bucket <> 'none' AND k.mandant_id = ?";
    // nl-frei: Öffentlicher Weg (fixed marker of tests/rechte.rs): the person's own entries and tags for this mail only
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.tag_id, COALESCE(t.name, e.tag_name) AS name FROM tag_anmeldungen e \
         LEFT JOIN tags t ON t.id = e.tag_id \
         WHERE (e.contact_id = ? OR e.email_norm = ?) \
         AND (e.confirmed_at IS NOT NULL OR e.ohne_bestaetigung = 1) AND e.tag_id IN ({OF_MAIL}) \
         UNION SELECT t.id, t.name FROM contacts c JOIN contact_tags ct ON ct.contact_id = c.id \
         JOIN tags t ON t.id = ct.tag_id \
         WHERE c.mandant_id = ? AND (c.id = ? OR c.email_norm = ?) AND c.status = 'subscribed' \
         AND ct.tag_id IN ({OF_MAIL}) ORDER BY name"
    )))
    .bind(a.contact_id)
    .bind(norm_key(&a.email))
    .bind(a.mandant_id)
    .bind(campaign)
    .bind(campaign)
    .bind(a.mandant_id)
    .bind(a.mandant_id)
    .bind(a.contact_id)
    .bind(norm_key(&a.email))
    .bind(a.mandant_id)
    .bind(campaign)
    .bind(campaign)
    .bind(a.mandant_id)
    .fetch_all(connection)
    .await?)
}

/// Unsubscribe link of a tag mail: the entry's token, plus `.campaign` for a mail to several tags.
pub(crate) fn split_link(link: &str) -> (&str, Option<u64>) {
    match link.split_once('.') {
        Some((token, campaign)) => (token, campaign.parse().ok()),
        None => (link, None),
    }
}

/// Confirms one open request: the person gets the tag, the record gets its proof.
async fn confirm_request(
    tx: &mut sqlx::MySqlConnection,
    a: &Anfrage,
    tag: u64,
    now: DateTime<Utc>,
    ip: &str,
    by: ConfirmedBy,
) -> Result<(), sqlx::Error> {
    let new = NewPerson {
        customer: a.mandant_id,
        email: &a.email,
        source: &a.quelle,
        signup_at: a.signup_at,
        signup_ip: a.signup_ip.as_deref(),
    };
    let person = add_person_with_tag(tx, new, tag, millis(now), Some((millis(now), ip))).await?;
    // nl-frei: Öffentlicher Weg: entry of the person just confirmed
    sqlx::query(
        "UPDATE contact_entries SET contact_id = ? WHERE mandant_id = ? AND email_norm = ? AND contact_id IS NULL",
    )
    .bind(person)
    .bind(a.mandant_id)
    .bind(norm_key(&a.email))
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE tag_anmeldungen SET confirmed_at = ?, confirm_ip = ?, confirm_method = ?, contact_id = ?, offen = NULL WHERE id = ?",
    )
    .bind(millis(now))
    .bind(ip)
    .bind(by.key())
    .bind(person)
    .bind(a.id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// One confirmation per mailbox (card 2C527233): a click on the newsletter link or on any tag link confirms every
/// still valid tag request of the address, which were stored without a mail of their own.
pub(crate) async fn confirm_open_requests(
    tx: &mut sqlx::MySqlConnection,
    mandant: u64,
    email: &str,
    now: DateTime<Utc>,
    ip: &str,
    by: ConfirmedBy,
) -> Result<(), sqlx::Error> {
    let open: Vec<Anfrage> = sqlx::query_as(
        "SELECT id, mandant_id, tag_id, contact_id, email, quelle, signup_at, signup_ip, expires_at, \
         confirmed_at, widerrufen_at, ohne_bestaetigung FROM tag_anmeldungen \
         WHERE mandant_id = ? AND email_norm = ? AND offen = 1 FOR UPDATE",
    )
    .bind(mandant)
    .bind(norm_key(email))
    .fetch_all(&mut *tx)
    .await?;
    for a in open {
        if let Ok(Some(tag)) = a.gueltig(now) {
            confirm_request(tx, &a, tag, now, ip, by).await?;
        }
    }
    Ok(())
}

const ANFRAGE: &str = "SELECT id, mandant_id, tag_id, contact_id, email, quelle, signup_at, signup_ip, expires_at, \
     confirmed_at, widerrufen_at, ohne_bestaetigung FROM tag_anmeldungen WHERE token = ?";

#[derive(sqlx::FromRow)]
struct Anfrage {
    id: u64,
    mandant_id: u64,
    tag_id: Option<u64>,
    contact_id: Option<u64>,
    email: String,
    quelle: String,
    signup_at: NaiveDateTime,
    signup_ip: Option<String>,
    expires_at: NaiveDateTime,
    confirmed_at: Option<NaiveDateTime>,
    widerrufen_at: Option<NaiveDateTime>,
    ohne_bestaetigung: bool,
}

impl Anfrage {
    /// The tag to set; `None` if already confirmed. Withdrawn or tag deleted: `NotFound`.
    fn gueltig(&self, now: DateTime<Utc>) -> Result<Option<u64>, StoreError> {
        let tag = self.tag_id.filter(|_| self.widerrufen_at.is_none());
        let tag = tag.ok_or(StoreError::NotFound)?;
        if self.confirmed_at.is_some() || self.ohne_bestaetigung {
            return Ok(None);
        }
        if millis(now) > self.expires_at {
            return Err(StoreError::Expired);
        }
        Ok(Some(tag))
    }
}

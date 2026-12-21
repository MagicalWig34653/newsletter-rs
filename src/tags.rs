//! Tags und Interessentenliste (Konzept `docs/konzept-interessentenliste.md`): Merkmale an Adressen und die
//! Vormerkung mit eigenem Double-Opt-in. Eine Vormerkung setzt nur einen Tag, nie ein Newsletter-Abo.

use crate::rechte::Umfang;
use crate::store::{Store, StoreError, confirm_ttl, millis, norm_key, notify_gap};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Offene, abgelaufene Anfragen werden so lange aufgehoben.
const AUFHEBEN_TAGE: i64 = 30;

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize)]
pub struct Tag {
    pub id: u64,
    pub kennung: String,
    pub name: String,
    /// Aus: Eine Vormerkung über das Formular gilt sofort.
    pub bestaetigungsmail: bool,
    #[sqlx(default)]
    pub anzahl: i64,
}

/// Ein Feld der Eingabe passt nicht: Feldname und deutscher Satz.
pub type Feldfehler = (&'static str, &'static str);

/// Geprüfte Angaben eines Tags.
#[derive(Debug, Clone)]
pub struct TagEingabe {
    pub name: String,
    /// `None`: bleibt, wie es ist (neu: an).
    pub bestaetigungsmail: Option<bool>,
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
    Ok(TagEingabe {
        name: name.into(),
        bestaetigungsmail: None,
    })
}

/// Selbst gewählte Kennung: Kleinbuchstaben, Ziffern, Bindestriche.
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
    /// A confirmation mail goes out with this token.
    Confirm(String),
    /// A confirmed subscriber: the tag is set. `mail`: the info mail may go out (once in 24 hours).
    Known {
        contact: Box<crate::store::Contact>,
        new_tag: bool,
        mail: bool,
    },
    /// No mail: blocked, or the last mail was sent just now.
    Nothing,
}

/// Eine Vormerkung, wie der Aufrufer sie schickt.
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
const SPALTEN: &str = "t.id, t.kennung, t.name, t.bestaetigungsmail";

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
    /// Die Tags des Kunden mit der Zahl der Personen im Umfang.
    pub async fn tags(&self, umfang: &Umfang) -> Result<Vec<Tag>, StoreError> {
        // nl-frei: die Zahl ist mit `Umfang::kontakte` gefiltert
        let q = format!(
            "SELECT {SPALTEN}, (SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
             WHERE ct.tag_id = t.id AND {}) AS anzahl FROM tags t WHERE t.mandant_id = ? ORDER BY t.name",
            umfang.kontakte("c")
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// Der Tag mit dieser Nummer, wenn er dem Kunden gehört.
    pub async fn tag(&self, id: u64) -> Result<Tag, StoreError> {
        let q = format!("SELECT {SPALTEN} FROM tags t WHERE t.id = ? AND t.mandant_id = ?");
        sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(id)
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }

    /// Der Tag mit dieser Kennung, sonst mit diesem Namen.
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

    /// Legt einen Tag an; ohne `kennung` entsteht sie aus dem Namen.
    pub async fn tag_anlegen(
        &self,
        e: &TagEingabe,
        kennung: Option<&str>,
    ) -> Result<u64, StoreError> {
        let k = match kennung {
            Some(k) => k.to_string(),
            None => {
                let basis = crate::mandanten::kennung_aus(&e.name, "tag");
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
        let r = sqlx::query(
            "INSERT INTO tags (mandant_id, kennung, name, bestaetigungsmail) VALUES (?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(&k)
        .bind(&e.name)
        .bind(e.bestaetigungsmail.unwrap_or(true))
        .execute(self.pool())
        .await
        .map_err(doppelt)?;
        Ok(r.last_insert_id())
    }

    /// Ändert den Namen; die Kennung bleibt, damit die Website weiter funktioniert.
    pub async fn tag_aendern(&self, id: u64, e: &TagEingabe) -> Result<(), StoreError> {
        self.tag(id).await?;
        sqlx::query(
            "UPDATE tags SET name = ?, bestaetigungsmail = COALESCE(?, bestaetigungsmail) \
             WHERE id = ? AND mandant_id = ?",
        )
        .bind(&e.name)
        .bind(e.bestaetigungsmail)
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await
        .map_err(doppelt)?;
        Ok(())
    }

    /// Löscht den Tag samt Zuordnungen; das Einwilligungsprotokoll bleibt (mit dem Namen).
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

    /// Die Tags mehrerer Personen: `{id, name, seit, herkunft}` je Person, nach Namen.
    pub async fn tags_von(&self, personen: &[u64]) -> Result<HashMap<u64, Vec<Value>>, StoreError> {
        let mut je: HashMap<u64, Vec<Value>> = HashMap::new();
        if personen.is_empty() {
            return Ok(je);
        }
        let ids: Vec<String> = personen.iter().map(u64::to_string).collect();
        // Die Nummern sind Zahlen, der Kunde steht als Parameter dabei.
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

    /// Das Einwilligungsprotokoll einer Person, auch noch offene Anfragen zu ihrer Adresse.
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

    /// The entry from a public form. A confirmed subscriber needs no new confirmation: the tag is set at once and
    /// the caller sends the info mail (at most one per person in 24 hours). Everybody else is asked to confirm, as
    /// with `vormerken`; whoever took this tag back, left or was never confirmed only returns by click.
    pub async fn public_entry(&self, tag: &Tag, v: &Vormerkung) -> Result<Entry, StoreError> {
        let confirm = |token: Option<String>| token.map_or(Entry::Nothing, Entry::Confirm);
        let contact = match self.contact_by_email(&v.email).await {
            Ok(c) if c.status == "subscribed" => c,
            Ok(_) | Err(StoreError::NotFound) => return Ok(confirm(self.vormerken(tag, v).await?)),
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
        if had_tag == 0 && taken_back > 0 {
            return Ok(confirm(self.vormerken(tag, v).await?));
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

    /// Hält eine Vormerkung als offene Anfrage fest. Liefert das Token für die Bestätigungs-Mail, oder `None`,
    /// wenn keine Mail rausgeht: Die Adresse hat den Tag schon nachweislich, die letzte Mail ist eben erst
    /// verschickt, oder der Tag braucht keine Bestätigung (dann gilt der Eintrag sofort). Ein Newsletter-Abo
    /// entsteht nie.
    pub async fn vormerken(&self, tag: &Tag, v: &Vormerkung) -> Result<Option<String>, StoreError> {
        let key = norm_key(&v.email);
        let now = millis(v.now);
        // A deleted and blocked address: nothing is kept and no mail goes out.
        if crate::removal::is_blocked(&mut *self.pool().acquire().await?, self.mandant(), &v.email)
            .await?
        {
            return Ok(None);
        }
        sqlx::query("DELETE FROM tag_anmeldungen WHERE offen = 1 AND expires_at < ? LIMIT 100")
            .bind(millis(v.now - Duration::days(AUFHEBEN_TAGE)))
            .execute(self.pool())
            .await?;
        // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
        let nachgewiesen: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN contact_tags ct ON ct.contact_id = c.id AND ct.tag_id = ? \
             JOIN tag_anmeldungen a ON a.contact_id = c.id AND a.tag_id = ct.tag_id \
             WHERE c.mandant_id = ? AND c.email_norm = ? AND a.widerrufen_at IS NULL \
             AND (a.confirmed_at IS NOT NULL OR (a.ohne_bestaetigung = 1 AND ? = 0))",
        )
        .bind(tag.id)
        .bind(self.mandant())
        .bind(&key)
        .bind(tag.bestaetigungsmail)
        .fetch_one(self.pool())
        .await?;
        if nachgewiesen > 0 {
            return Ok(None);
        }
        // Wer sich ausgetragen hat, kommt nur per Klick zurück.
        let ausgetragen: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? \
             AND widerrufen_at IS NOT NULL",
        )
        .bind(tag.id)
        .bind(&key)
        .fetch_one(self.pool())
        .await?;
        // One confirmation per newsletter (card 2C527233): an address that has confirmed here already gets the
        // tag from a further form without a second mail.
        // Staff who ask for a confirmation by mail get that mail whatever the address confirmed before.
        let asked_by_staff = v.version == crate::assignments::STAFF_VERSION;
        if ausgetragen == 0
            && (!tag.bestaetigungsmail || (!asked_by_staff && self.confirmed_here(&key).await?))
        {
            self.vormerken_sofort(tag, v).await?;
            return Ok(None);
        }
        let token = crate::links::new_token();
        let exp = millis(v.now + confirm_ttl());
        let offen: Option<(u64, NaiveDateTime)> = sqlx::query_as(
            "SELECT id, signup_at FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? AND offen = 1",
        )
        .bind(tag.id)
        .bind(&key)
        .fetch_optional(self.pool())
        .await?;
        if let Some((id, zuletzt)) = offen {
            // Die Bedingung im UPDATE entscheidet bei gleichzeitigen Anfragen: nur eine schickt die Mail.
            let r = sqlx::query(
                "UPDATE tag_anmeldungen SET token = ?, email = ?, einwilligung_version = ?, einwilligung_text = ?, \
                 quelle = ?, signup_at = ?, signup_ip = ?, expires_at = ? WHERE id = ? AND signup_at = ? AND signup_at <= ?",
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
            .bind(zuletzt)
            .bind(millis(v.now - notify_gap()))
            .execute(self.pool())
            .await?;
            return Ok((r.rows_affected() == 1).then_some(token));
        }
        // A confirmation mail for this address is already out (another tag or the newsletter): this request
        // waits for the same click and sends no mail of its own.
        let silent = !asked_by_staff && self.confirmation_out(&key, v.now).await?;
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
            Ok(_) => Ok((!silent).then_some(token)),
            // Gleichzeitig angelegt: die andere Anfrage schickt die Mail.
            Err(e)
                if e.as_database_error()
                    .is_some_and(|d| d.is_unique_violation()) =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Whether the address has confirmed something in this customer: the newsletter or a tag.
    async fn confirmed_here(&self, key: &str) -> Result<bool, StoreError> {
        // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
        let n: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM contacts WHERE mandant_id = ? AND email_norm = ? AND status = 'subscribed') \
                  + (SELECT COUNT(*) FROM tag_anmeldungen WHERE mandant_id = ? AND email_norm = ? \
                     AND confirmed_at IS NOT NULL AND widerrufen_at IS NULL)",
        )
        .bind(self.mandant())
        .bind(key)
        .bind(self.mandant())
        .bind(key)
        .fetch_one(self.pool())
        .await?;
        Ok(n > 0)
    }

    /// Whether a confirmation link for this address is out and still valid (a tag request or the newsletter).
    async fn confirmation_out(&self, key: &str, now: DateTime<Utc>) -> Result<bool, StoreError> {
        // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
        let n: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM tag_anmeldungen WHERE mandant_id = ? AND email_norm = ? AND offen = 1 \
                     AND expires_at > ?) \
                  + (SELECT COUNT(*) FROM contacts WHERE mandant_id = ? AND email_norm = ? AND status = 'pending' \
                     AND confirm_expires_at > ?)",
        )
        .bind(self.mandant())
        .bind(key)
        .bind(millis(now))
        .bind(self.mandant())
        .bind(key)
        .bind(millis(now))
        .fetch_one(self.pool())
        .await?;
        Ok(n > 0)
    }

    /// Setzt den Tag ohne Bestätigungs-Mail und schreibt den Nachweis. Die gesperrte Zeile der Person reiht
    /// gleichzeitige Anfragen hintereinander.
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
            // Eine offene Anfrage zu dieser Adresse wird zum Nachweis (ihr Link bleibt gültig und ändert nichts).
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

    /// Ob der Bestätigen-Link gilt; ändert nichts.
    /// Liefert den Namen des Tags für die Seite hinter dem Link.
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

    /// Heutiger Name des Tags; ist er gelöscht, der von damals.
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

    /// Bestätigt eine Vormerkung: legt die Person bei Bedarf mit Status `ohne` an und setzt den Tag. Bei einer
    /// bekannten Person ändert sich kein Feld. Ein zweiter Aufruf ist wieder ein Erfolg.
    pub async fn vormerkung_bestaetigen(
        &self,
        token: &str,
        now: DateTime<Utc>,
        ip: &str,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        let a: Anfrage = sqlx::query_as(sqlx::AssertSqlSafe(format!("{ANFRAGE} FOR UPDATE")))
            .bind(token)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;
        let Some(tag) = a.gueltig(now)? else {
            return Ok(()); // schon bestätigt
        };
        confirm_request(&mut tx, &a, tag, now, ip).await?;
        // The same click confirms what else waited for this mailbox.
        confirm_open_requests(&mut tx, a.mandant_id, &a.email, now, ip).await?;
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

    /// Nimmt die Vormerkung zurück: entfernt den Tag und vermerkt den Widerruf. Newsletter-Status, Kontakt und
    /// Protokoll bleiben. Mehrfacher Aufruf ändert den Zeitpunkt nicht. A link from a mail to several tags
    /// (`token.campaign`) removes the tags of that mail the person entered themselves.
    pub async fn austragen(&self, link: &str, now: DateTime<Utc>) -> Result<(), StoreError> {
        let (token, campaign) = split_link(link);
        let mut tx = self.pool().begin().await?;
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
            let more = mail_tags(&mut tx, &a, campaign).await?;
            tags.extend(more.into_iter().map(|(tag, _)| tag));
        }
        for tag in tags {
            // nl-frei: Öffentlicher Weg: Austragen, keine Sicht der Verwaltung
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
        tx.commit().await?;
        Ok(())
    }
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
    // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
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
    // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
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
    // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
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
        // nl-frei: Öffentlicher Weg: Vormerkung, keine Sicht der Verwaltung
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
) -> Result<(), sqlx::Error> {
    let new = NewPerson {
        customer: a.mandant_id,
        email: &a.email,
        source: &a.quelle,
        signup_at: a.signup_at,
        signup_ip: a.signup_ip.as_deref(),
    };
    let person = add_person_with_tag(tx, new, tag, millis(now), Some((millis(now), ip))).await?;
    // nl-frei: Öffentlicher Weg: Eintrag der eben bestätigten Person
    sqlx::query(
        "UPDATE contact_entries SET contact_id = ? WHERE mandant_id = ? AND email_norm = ? AND contact_id IS NULL",
    )
    .bind(person)
    .bind(a.mandant_id)
    .bind(norm_key(&a.email))
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE tag_anmeldungen SET confirmed_at = ?, confirm_ip = ?, contact_id = ?, offen = NULL WHERE id = ?",
    )
    .bind(millis(now))
    .bind(ip)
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
            confirm_request(tx, &a, tag, now, ip).await?;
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
    /// Der zu setzende Tag; `None`, wenn schon bestätigt. Zurückgenommen oder Tag gelöscht: `NotFound`.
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

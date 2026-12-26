//! Öffentliche Wege je Newsletter (Konzept Mehrfach-Newsletter, Stufe C): Anmeldung, Bestätigung und Abmeldung
//! arbeiten auf `abos`; `contacts` spiegelt in derselben Transaktion den Stand der Person (`person_spiegeln`).
//! Bei Kunden mit nur einem Newsletter ist der Spiegel eins zu eins (`newsletter::pruefen`).
use crate::config::Texts;
use crate::customer::Customer;
use crate::mailserver::Mailserver;
use crate::newsletter::{STANDARD_EINWILLIGUNG, abo_abgleichen};
use crate::permissions::Scope;
use crate::store::{
    Contact, SignupInput, Store, StoreError, adresse_notieren, confirm_ttl, contact_by_id, millis,
    norm_key, notify, notify_gesperrt,
};
use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::MySqlConnection;

/// What adding a recipient by hand (administration, assistant) would do, decided before anything is written.
pub enum AddPlan {
    /// The person is known only to another newsletter: nothing is touched and the answer names no ID.
    Elsewhere,
    Proceed {
        /// Status at the chosen newsletter; `None` for a new address.
        status: Option<String>,
        /// Why no confirmation mail will go out.
        no_mail: Option<NoMail>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoMail {
    Subscribed,
    Cooldown,
}

impl NoMail {
    /// Value of `grund` in the answer of the administration.
    pub fn code(self) -> &'static str {
        match self {
            NoMail::Subscribed => "angemeldet",
            NoMail::Cooldown => "sperrfrist",
        }
    }

    /// Detail of the audit log entry.
    pub fn log_detail(self) -> &'static str {
        match self {
            NoMail::Subscribed => {
                "erneut hinzugefügt, keine Mail verschickt: die Adresse ist schon bestätigt"
            }
            NoMail::Cooldown => {
                "erneut hinzugefügt, keine Mail verschickt: zwischen zwei Versuchen liegen mindestens 15 Minuten, \
                 je Adresse höchstens 5 Versuche in 24 Stunden"
            }
        }
    }
}

/// A recipient added by hand.
pub struct Added {
    pub id: u64,
    /// The address as stored.
    pub email: String,
    /// Token of the confirmation mail to send; `None` if none may go out.
    pub token: Option<String>,
}

/// Ein Newsletter, wie ihn die öffentlichen Seiten und die Mails kennen.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Newsletter {
    pub id: u64,
    pub kennung: String,
    pub name: String,
    pub beschreibung: Option<String>,
    /// Öffentlich und nicht archiviert.
    pub oeffentlich: u64,
    pub standard: u64,
    /// Zahl der Newsletter seines Kunden.
    pub anzahl: u64,
    thema: Option<String>,
    einwilligung_version: Option<String>,
    absender_name: Option<String>,
    antwort_an: Option<String>,
}

macro_rules! select_newsletter {
    ($rest:literal) => {
        concat!(
            "SELECT n.id, n.kennung, n.name, n.beschreibung, ",
            "CAST(n.oeffentlich = 1 AND n.archiviert_am IS NULL AS UNSIGNED) AS oeffentlich, ",
            "CAST(COALESCE(n.standard, 0) AS UNSIGNED) AS standard, ",
            "CAST((SELECT COUNT(*) FROM newsletters x WHERE x.mandant_id = n.mandant_id) AS UNSIGNED) AS anzahl, ",
            "n.thema, n.einwilligung_version, n.absender_name, n.antwort_an ",
            "FROM newsletters n ",
            $rest
        )
    };
}

impl Newsletter {
    /// Name, wie er in Mails und auf den Seiten steht: nur wenn der Kunde mehrere Newsletter hat. Bei einem
    /// bleibt alles wie vor der Trennung („Newsletter 1“ ist ein interner Vorgabename).
    pub fn liste(&self) -> Option<&str> {
        (self.anzahl > 1).then_some(self.name.as_str())
    }

    /// Der Mailserver mit Absendername und Antwort-an dieses Newsletters, wo er eigene hat.
    pub fn absender(&self, ms: &Mailserver) -> Mailserver {
        let mut ms = ms.clone();
        if let Some(n) = self.absender_name.as_deref().filter(|n| !n.is_empty()) {
            ms.absender_name = n.to_string();
        }
        if let Some(a) = self.antwort_an.as_deref().filter(|a| !a.is_empty()) {
            ms.antwort_an = a.to_string();
        }
        ms
    }

    /// Its topic: the own one, otherwise the customer's. With a single newsletter the customer's applies (the
    /// copy of stage B goes stale as soon as someone changes the customer's details).
    pub fn texte(&self, kunde: &Customer) -> Texts {
        let mut t = kunde.texts();
        if self.anzahl > 1
            && let Some(e) = &self.thema
        {
            t.topic.clone_from(e);
        }
        t
    }

    /// Version des Einwilligungstextes für den Nachweis.
    pub fn einwilligung(&self) -> String {
        self.einwilligung_version
            .clone()
            .unwrap_or_else(|| STANDARD_EINWILLIGUNG.into())
    }
}

/// Ergebnis einer Abmeldung.
#[derive(Debug)]
pub struct Abmeldung {
    /// Die Person; `unsubscribe_token` ist der benutzte Link.
    pub contact: Contact,
    /// Newsletter des Links; `None` bei Personen ohne Abo.
    pub newsletter: Option<u64>,
    /// Namen der Newsletter, bei denen die Person angemeldet bleibt.
    pub weitere: Vec<String>,
}

/// What `Store::signup_abos` did.
#[derive(Debug)]
pub struct SignupOutcome {
    /// The stored address of the contact.
    pub email: String,
    /// Per newsletter whose confirmation mail may go out, its token.
    pub tokens: Vec<(u64, String)>,
    /// Chosen newsletters the person is subscribed to already (nothing changed), with the unsubscribe token.
    pub already: Vec<(u64, Option<String>)>,
}

impl Store {
    /// Alle Newsletter des Kunden, der Standard zuerst.
    pub async fn newsletter_liste(&self) -> Result<Vec<Newsletter>, StoreError> {
        Ok(sqlx::query_as(select_newsletter!(
            "WHERE n.mandant_id = ? ORDER BY n.standard IS NULL, n.id"
        ))
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?)
    }

    /// Ein Newsletter nach Nummer. Ohne Kundenfilter: Die Nummer stammt aus einem Abo oder Versand.
    pub async fn newsletter(&self, id: u64) -> Result<Newsletter, StoreError> {
        sqlx::query_as(select_newsletter!("WHERE n.id = ?"))
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }

    /// Der Newsletter eines Versands.
    pub async fn newsletter_von_versand(&self, versand: u64) -> Result<Newsletter, StoreError> {
        // nl-frei: Systemlauf: nur der Newsletter zu einem schon gewählten Versand, keine Person
        // Ohne Newsletter (vom vorigen Abbild während eines Updates angelegt): der Standard.
        sqlx::query_as(select_newsletter!(
            "JOIN campaigns k ON k.mandant_id = n.mandant_id AND (n.id = k.newsletter_id \
             OR (k.newsletter_id IS NULL AND n.standard = 1)) WHERE k.id = ?"
        ))
        .bind(versand)
        .fetch_optional(self.pool())
        .await?
        .ok_or(StoreError::NotFound)
    }

    /// Meldet eine Adresse bei den gewählten Newslettern (Nummer, Einwilligungsversion) an. Liefert die
    /// gespeicherte Adresse und je Newsletter, für den eine Bestätigungs-Mail rausgehen darf, sein Token.
    /// Wo die Person schon angemeldet ist, ändert sich nichts; bei einem bekannten Abo bleiben Status und
    /// Einwilligungsnachweis bis zur Bestätigung unverändert, die neue Anmeldung ist nur eine offene Anfrage
    /// (sonst könnte jeder, der die Adresse kennt, eine Abmeldung aufheben).
    ///
    /// `immediate` (confirmation mail switched off): subscribed at once, recorded as `ohne_bestaetigung` and
    /// without a token. Whoever unsubscribed or bounced still only comes back by clicking the mailed link.
    /// `wording` is the sentence next to the tick box, where the form sends its own.
    pub async fn signup_abos(
        &self,
        input: &SignupInput,
        wahl: &[(u64, String)],
        immediate: bool,
        wording: Option<&str>,
    ) -> Result<SignupOutcome, StoreError> {
        let now = millis(input.now);
        let exp = millis(input.now + confirm_ttl());
        let mut tx = self.pool().begin().await?;
        // A deleted and blocked address: no entry and no mail, and the answer looks like any other.
        if crate::removal::is_blocked(&mut tx, self.mandant(), &input.email).await? {
            return Ok(SignupOutcome {
                email: input.email.clone(),
                tokens: vec![],
                already: vec![],
            });
        }
        // nl-frei: Öffentlicher Weg: Anmeldung, keine Sicht der Verwaltung
        let found: Option<(u64, String, String)> = sqlx::query_as(
            "SELECT id, email, status FROM contacts WHERE mandant_id = ? AND email_norm = ? FOR UPDATE",
        )
        .bind(self.mandant())
        .bind(norm_key(&input.email))
        .fetch_optional(&mut *tx)
        .await?;
        let mut left = false;
        let (id, stored) = match found {
            Some((id, stored, status)) => {
                left = status == crate::store::STATUS_UNSUBSCRIBED
                    || status == crate::store::STATUS_CLEANED;
                abo_abgleichen(&mut tx, id).await?;
                (id, stored)
            }
            None => {
                // nl-frei: Öffentlicher Weg: Anmeldung, keine Sicht der Verwaltung
                let r = sqlx::query(
                    "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) \
                     VALUES (?, ?, 'pending', ?, ?)",
                )
                .bind(self.mandant())
                .bind(&input.email)
                .bind(&input.source)
                .bind(crate::links::new_token())
                .execute(&mut *tx)
                .await?;
                (r.last_insert_id(), input.email.clone())
            }
        };
        let mut tokens = vec![];
        let mut already = vec![];
        for (newsletter, consent) in wahl {
            let standard: Option<u8> = sqlx::query_scalar(
                "SELECT standard FROM newsletters WHERE id = ? AND mandant_id = ?",
            )
            .bind(newsletter)
            .bind(self.mandant())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;
            // nl-frei: Öffentlicher Weg: Anmeldung, keine Sicht der Verwaltung
            let abo: Option<(String, Option<String>)> = sqlx::query_as(
                "SELECT status, unsubscribe_token FROM abos WHERE contact_id = ? AND newsletter_id = ? FOR UPDATE",
            )
            .bind(id)
            .bind(newsletter)
            .fetch_optional(&mut *tx)
            .await?;
            let (status, leave) = abo.unzip();
            if status.as_deref() == Some(crate::store::STATUS_SUBSCRIBED) {
                already.push((*newsletter, leave.flatten()));
                continue;
            }
            let at_once =
                immediate && !left && status.as_deref() != Some(crate::store::STATUS_UNSUBSCRIBED);
            // Grenze je Empfänger und Newsletter: keine Mail und keine Änderung; der Link der letzten Mail gilt weiter.
            if !at_once
                && !notify(
                    &mut tx,
                    id,
                    &mail_art(*newsletter, standard.is_some()),
                    input.now,
                )
                .await?
            {
                continue;
            }
            // Der Standard-Newsletter übernimmt den Abmelde-Link der Person (schon verschickte Mails gelten weiter).
            let mut abmelden = crate::links::new_token();
            if standard.is_some() {
                // nl-frei: Öffentlicher Weg: Anmeldung, keine Sicht der Verwaltung
                let eigener: Option<String> = sqlx::query_scalar(
                    "SELECT c.unsubscribe_token FROM contacts c WHERE c.id = ? AND NOT EXISTS \
                       (SELECT 1 FROM abos a WHERE a.unsubscribe_token = c.unsubscribe_token)",
                )
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .flatten();
                abmelden = eigener.unwrap_or(abmelden);
            }
            if at_once {
                if let Some(abo) = abo_id(&mut tx, id, *newsletter).await? {
                    keep_proof(&mut tx, abo).await?;
                }
                // nl-frei: Öffentlicher Weg: Anmeldung ohne Bestätigungs-Mail, keine Sicht der Verwaltung
                sqlx::query(
                    "INSERT INTO abos (contact_id, newsletter_id, status, ohne_bestaetigung, source, \
                       consent_text_version, signup_at, signup_ip, unsubscribe_token, consent_wording) \
                     VALUES (?, ?, 'subscribed', 1, ?, ?, ?, ?, ?, ?) \
                     ON DUPLICATE KEY UPDATE status = 'subscribed', ohne_bestaetigung = 1, source = VALUES(source), \
                       consent_text_version = VALUES(consent_text_version), signup_at = VALUES(signup_at), \
                       signup_ip = VALUES(signup_ip), confirmed_at = NULL, confirm_ip = NULL, confirm_token = NULL, \
                       confirm_expires_at = NULL, request_source = NULL, request_consent_version = NULL, \
                       consent_wording = VALUES(consent_wording), request_consent_wording = NULL, \
                       request_at = NULL, request_ip = NULL, \
                       unsubscribe_token = COALESCE(unsubscribe_token, VALUES(unsubscribe_token))",
                )
                .bind(id)
                .bind(newsletter)
                .bind(&input.source)
                .bind(consent)
                .bind(now)
                .bind(&input.ip)
                .bind(&abmelden)
                .bind(wording)
                .execute(&mut *tx)
                .await?;
                continue;
            }
            let token = crate::links::new_token();
            // nl-frei: Öffentlicher Weg: Anmeldung, keine Sicht der Verwaltung
            sqlx::query(
                "INSERT INTO abos (contact_id, newsletter_id, status, source, consent_text_version, signup_at, \
                   signup_ip, request_source, request_consent_version, request_at, request_ip, confirm_token, \
                   confirm_expires_at, unsubscribe_token, consent_wording, request_consent_wording) \
                 VALUES (?, ?, 'pending', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
                 ON DUPLICATE KEY UPDATE request_source = VALUES(request_source), \
                   request_consent_version = VALUES(request_consent_version), request_at = VALUES(request_at), \
                   request_ip = VALUES(request_ip), request_consent_wording = VALUES(request_consent_wording), \
                   confirm_token = VALUES(confirm_token), \
                   confirm_expires_at = VALUES(confirm_expires_at), \
                   unsubscribe_token = COALESCE(unsubscribe_token, VALUES(unsubscribe_token))",
            )
            .bind(id)
            .bind(newsletter)
            .bind(&input.source)
            .bind(consent)
            .bind(now)
            .bind(&input.ip)
            .bind(&input.source)
            .bind(consent)
            .bind(now)
            .bind(&input.ip)
            .bind(&token)
            .bind(exp)
            .bind(&abmelden)
            .bind(wording)
            .bind(wording)
            .execute(&mut *tx)
            .await?;
            tokens.push((*newsletter, token));
        }
        person_spiegeln(&mut tx, id).await?;
        tx.commit().await?;
        Ok(SignupOutcome {
            email: stored,
            tokens,
            already,
        })
    }

    /// Read-only first half of adding a recipient by hand. `email` is normalized.
    pub async fn plan_add_recipient(
        &self,
        newsletter: &Newsletter,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<AddPlan, StoreError> {
        let existing = match self.contact_by_email(email).await {
            // With several newsletters the state at this one counts.
            Ok(c) if newsletter.liste().is_some() => {
                let status = self.abo_status(c.id, newsletter.id).await?;
                Some((c.id, status.unwrap_or(c.status)))
            }
            Ok(c) => Some((c.id, c.status)),
            Err(StoreError::NotFound) => None,
            Err(e) => return Err(e),
        };
        let Some((id, status)) = existing else {
            return Ok(AddPlan::Proceed {
                status: None,
                no_mail: None,
            });
        };
        let mut c = self.pool().acquire().await?;
        if crate::newsletter::hat_mehrere(&mut c, self.mandant()).await? {
            let filter = Scope::Only([newsletter.id].into()).contacts_sql("c");
            // nl-frei: das ist der Filter selbst (`Scope::contacts_sql`)
            let q = format!("SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND {filter}");
            let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
                .bind(id)
                .fetch_one(&mut *c)
                .await?;
            if n == 0 {
                return Ok(AddPlan::Elsewhere);
            }
        }
        drop(c);
        let no_mail = if status == crate::store::STATUS_SUBSCRIBED {
            Some(NoMail::Subscribed)
        } else if self.bestaetigung_gesperrt(id, newsletter.id, now).await? {
            Some(NoMail::Cooldown)
        } else {
            None
        };
        Ok(AddPlan::Proceed {
            status: Some(status),
            no_mail,
        })
    }

    /// Second half: the normal signup (never active at once, the click confirms), recorded as added by staff.
    pub async fn add_recipient(
        &self,
        newsletter: &Newsletter,
        email: &str,
        ip: String,
        new: bool,
        now: DateTime<Utc>,
    ) -> Result<Added, StoreError> {
        let input = SignupInput {
            email: email.to_string(),
            source: "mitarbeiter".into(),
            consent_version: newsletter.einwilligung(),
            ip,
            now,
        };
        let SignupOutcome {
            email: stored,
            mut tokens,
            ..
        } = self
            .signup_abos(
                &input,
                &[(newsletter.id, input.consent_version.clone())],
                false,
                None,
            )
            .await?;
        let id = self.contact_by_email(email).await?.id;
        // A new person gets the subscription at the chosen newsletter (with only one, `signup` has it already).
        if new {
            let mut c = self.pool().acquire().await?;
            crate::newsletter::abo_anlegen(&mut c, id, newsletter.id).await?;
        }
        self.record_entry(&crate::entries::Entry {
            way: crate::entries::EntryWay::Staff,
            label: "",
            form_id: None,
            tag_name: None,
            email,
            at: now,
        })
        .await;
        Ok(Added {
            id,
            email: stored,
            token: tokens.pop().map(|(_, t)| t),
        })
    }

    /// Ob für diesen Newsletter gerade keine Bestätigungs-Mail an die Person mehr rausgeht (Grenze je Empfänger).
    /// Ändert nichts; für die Rückfrage vor der Mail.
    pub async fn bestaetigung_gesperrt(
        &self,
        contact: u64,
        newsletter: u64,
        now: DateTime<Utc>,
    ) -> Result<bool, StoreError> {
        let n = self.newsletter(newsletter).await?;
        notify_gesperrt(
            self.pool(),
            contact,
            &mail_art(newsletter, n.standard == 1),
            now,
        )
        .await
    }

    /// Status der Person bei einem Newsletter, `None` ohne Abo.
    pub async fn abo_status(
        &self,
        contact: u64,
        newsletter: u64,
    ) -> Result<Option<String>, StoreError> {
        // nl-frei: Aufrufer hat den Newsletter über `target_newsletter` im Umfang gewählt
        Ok(
            sqlx::query_scalar(
                "SELECT status FROM abos WHERE contact_id = ? AND newsletter_id = ?",
            )
            .bind(contact)
            .bind(newsletter)
            .fetch_optional(self.pool())
            .await?,
        )
    }

    /// Prüft ein Bestätigungs-Token, ohne etwas zu ändern, und liefert den Newsletter des Links (`None` beim
    /// Wechsel der Adresse).
    pub async fn bestaetigung(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<u64>, StoreError> {
        let mut tx = self.pool().begin().await?;
        let (_, abo) = bestaetigungs_ziel(&mut tx, token, now).await?;
        tx.commit().await?;
        Ok(abo.map(|a| a.1))
    }

    /// Bestätigt genau das Abo des Links (oder den Wechsel der Adresse). Liefert die Person mit dem Abmelde-Link
    /// dieses Abos und dessen Newsletter.
    pub async fn confirm_abo(
        &self,
        token: &str,
        now: DateTime<Utc>,
        ip: &str,
    ) -> Result<(Contact, Option<u64>), StoreError> {
        let mut tx = self.pool().begin().await?;
        let (id, abo) = bestaetigungs_ziel(&mut tx, token, now).await?;
        let Some((abo, newsletter)) = abo else {
            // Adresswechsel: nur die Adresse ändert sich, Anmeldung und Einwilligung bleiben stehen.
            // nl-frei: Öffentlicher Weg: Bestätigung, keine Sicht der Verwaltung
            let (alt, neu): (String, String) =
                sqlx::query_as("SELECT email, request_email FROM contacts WHERE id = ?")
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await?;
            // Deleted and blocked since the change was asked for: the link no longer brings it in.
            if crate::removal::is_blocked(&mut tx, self.mandant(), &neu).await? {
                return Err(StoreError::NotFound);
            }
            adresse_notieren(&mut tx, id, &alt, &neu, Some(ip), now).await?;
            // nl-frei: Öffentlicher Weg: Bestätigung, keine Sicht der Verwaltung
            sqlx::query(
                "UPDATE contacts SET email = ?, request_email = NULL, confirm_token = NULL, \
                 confirm_expires_at = NULL WHERE id = ?",
            )
            .bind(&neu)
            .bind(id)
            .execute(&mut *tx)
            .await
            // Die neue Adresse hat inzwischen ein anderer Eintrag: Der Link gilt dann nicht mehr.
            .map_err(|e| match e.as_database_error() {
                Some(d) if d.is_unique_violation() => StoreError::NotFound,
                _ => e.into(),
            })?;
            abo_abgleichen(&mut tx, id).await?;
            let c = contact_by_id(&mut *tx, id).await?;
            tx.commit().await?;
            return Ok((c, None));
        };
        // Erst jetzt (Postfach nachgewiesen) wird die offene Anmeldung zum Nachweis.
        // nl-frei: Öffentlicher Weg: Bestätigung, keine Sicht der Verwaltung
        keep_proof(&mut tx, abo).await?;
        // nl-frei: Öffentlicher Weg: the person's own confirmation link
        sqlx::query(
            "UPDATE abos SET status = 'subscribed', ohne_bestaetigung = 0, source = COALESCE(request_source, source), \
             consent_text_version = COALESCE(request_consent_version, consent_text_version), \
             consent_wording = IF(request_at IS NULL, consent_wording, request_consent_wording), \
             request_consent_wording = NULL, \
             signup_at = COALESCE(request_at, signup_at), signup_ip = COALESCE(request_ip, signup_ip), \
             confirmed_at = ?, confirm_ip = ?, unsubscribed_at = NULL, confirm_token = NULL, \
             confirm_expires_at = NULL, request_source = NULL, request_consent_version = NULL, \
             request_at = NULL, request_ip = NULL WHERE id = ?",
        )
        .bind(millis(now))
        .bind(ip)
        .bind(abo)
        .execute(&mut *tx)
        .await?;
        person_spiegeln(&mut tx, id).await?;
        let mut c = contact_by_id(&mut *tx, id).await?;
        c.unsubscribe_token = abo_token(&mut tx, abo).await?;
        // One click for the mailbox: tag requests that waited for this mail are confirmed with it.
        crate::tags::confirm_open_requests(&mut tx, c.mandant_id, &c.email, now, ip).await?;
        tx.commit().await?;
        Ok((c, Some(newsletter)))
    }

    /// Prüft ein Abmelde-Token, ohne etwas zu ändern, und liefert den Newsletter des Links.
    pub async fn abmeldung(&self, token: &str) -> Result<Option<u64>, StoreError> {
        let mut tx = self.pool().begin().await?;
        let (_, abo) = abmelde_ziel(&mut tx, token).await?;
        tx.commit().await?;
        Ok(abo.map(|a| a.1))
    }

    /// Meldet vom Newsletter des Links ab, mit `alle` von allen Newslettern dieser Person.
    pub async fn abmelden(
        &self,
        token: &str,
        now: DateTime<Utc>,
        alle: bool,
    ) -> Result<Abmeldung, StoreError> {
        let mut tx = self.pool().begin().await?;
        let (id, abo) = abmelde_ziel(&mut tx, token).await?;
        // Eine bereinigte Person, die sich abmeldet, ist danach abgemeldet.
        // nl-frei: Öffentlicher Weg: Abmeldung, keine Sicht der Verwaltung
        sqlx::query(
            "UPDATE contacts SET status = 'unsubscribed' WHERE id = ? AND status = 'cleaned'",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        match abo {
            Some((abo, _)) => {
                let nur = if alle { None } else { Some(abo) };
                unsubscribe_abos(&mut tx, id, nur, now).await?;
                // Ohne verbleibendes Abo ist auch ein offener Wechsel der Adresse hinfällig.
                // nl-frei: Öffentlicher Weg: Abmeldung, keine Sicht der Verwaltung
                sqlx::query(
                    "UPDATE contacts SET request_email = NULL, confirm_token = NULL, confirm_expires_at = NULL \
                     WHERE id = ? AND NOT EXISTS \
                       (SELECT 1 FROM abos a WHERE a.contact_id = contacts.id AND a.status = 'subscribed')",
                )
                .bind(id)
                .execute(&mut *tx)
                .await?;
                person_spiegeln(&mut tx, id).await?;
            }
            None => unsubscribe_contact(&mut tx, id, now).await?,
        }
        let mut contact = contact_by_id(&mut *tx, id).await?;
        contact.unsubscribe_token = Some(token.to_string());
        // nl-frei: Öffentlicher Weg: Abmeldung, die Person sieht ihre eigenen Abos
        let weitere = sqlx::query_scalar(
            "SELECT n.name FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
             WHERE a.contact_id = ? AND a.status = 'subscribed' ORDER BY n.standard IS NULL, n.id",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Abmeldung {
            contact,
            newsletter: abo.map(|a| a.1),
            weitere,
        })
    }

    /// Abmelden durch Mitarbeiter: nur die Abos der Newsletter im Umfang. Wer alle darf, meldet die Person
    /// ganz ab (auch ohne Abo). Der Aufrufer hat die Person gegen den Umfang geprüft.
    pub async fn abmelden_im_umfang(
        &self,
        contact: u64,
        umfang: &Scope,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await?;
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        let status: String = sqlx::query_scalar(
            "SELECT status FROM contacts WHERE id = ? AND mandant_id = ? FOR UPDATE",
        )
        .bind(contact)
        .bind(self.mandant())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
        if status == crate::store::STATUS_CLEANED {
            return Err(StoreError::State(
                "Dieser Empfänger ist dauerhaft ausgeschlossen und bekommt ohnehin keine Mails."
                    .into(),
            ));
        }
        if status == crate::store::STATUS_OHNE {
            return Err(StoreError::State(
                "Diese Adresse ist nur vorgemerkt und bekommt keinen Newsletter.".into(),
            ));
        }
        abo_abgleichen(&mut tx, contact).await?;
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        let abos: Vec<(u64, u64)> =
            sqlx::query_as(
                "SELECT id, newsletter_id FROM abos WHERE contact_id = ? AND status <> 'ohne' FOR UPDATE",
            )
                .bind(contact)
                .fetch_all(&mut *tx)
                .await?;
        let mut alle = true;
        for (abo, newsletter) in &abos {
            if !umfang.includes(*newsletter) {
                alle = false;
                continue;
            }
            unsubscribe_abos(&mut tx, contact, Some(*abo), now).await?;
        }
        if alle {
            unsubscribe_contact(&mut tx, contact, now).await?;
        }
        person_spiegeln(&mut tx, contact).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Angemeldete Abos einer Person als (Name des Newsletters, Abmelde-Token), für die Mail mit neuen Links.
    pub async fn abmelde_links(&self, contact: u64) -> Result<Vec<(String, String)>, StoreError> {
        // nl-frei: Öffentlicher Weg: die Mail geht an die Person selbst
        Ok(sqlx::query_as(
            "SELECT n.name, a.unsubscribe_token FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
             WHERE a.contact_id = ? AND a.status = 'subscribed' AND a.unsubscribe_token IS NOT NULL \
             ORDER BY n.standard IS NULL, n.id",
        )
        .bind(contact)
        .fetch_all(self.pool())
        .await?)
    }
}

/// Kurzformen für die Tests (Standard-Newsletter, ohne Angaben zum Newsletter). Das Programm selbst nutzt die
/// ausführlichen Wege oben.
#[cfg(any(test, feature = "testhilfen"))]
impl Store {
    /// Meldet eine Adresse beim Standard-Newsletter an. Liefert das neue Bestätigungs-Token oder `None`, wenn
    /// die Adresse dort bereits angemeldet ist oder gerade erst eine Mail bekommen hat.
    pub async fn signup(
        &self,
        input: &SignupInput,
    ) -> Result<Option<(String, String)>, StoreError> {
        let standard: u64 =
            sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ? AND standard = 1")
                .bind(self.mandant())
                .fetch_one(self.pool())
                .await?;
        let SignupOutcome {
            email, mut tokens, ..
        } = self
            .signup_abos(
                input,
                &[(standard, input.consent_version.clone())],
                false,
                None,
            )
            .await?;
        Ok(tokens.pop().map(|(_, token)| (token, email)))
    }

    /// Bestätigt die Anmeldung und hält die IP-Adresse des Aufrufers fest.
    pub async fn confirm(
        &self,
        token: &str,
        now: DateTime<Utc>,
        ip: &str,
    ) -> Result<Contact, StoreError> {
        Ok(self.confirm_abo(token, now, ip).await?.0)
    }

    /// Meldet vom Newsletter des Links ab; mehrfacher Aufruf ändert den Zeitpunkt der Abmeldung nicht.
    pub async fn unsubscribe(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<Contact, StoreError> {
        Ok(self.abmelden(token, now, false).await?.contact)
    }
}

/// The only place that unsubscribes subscriptions: all of the person, or `only` this one. Keeps the first time of
/// unsubscribing and drops open requests; pre-registered-only entries keep their state.
async fn unsubscribe_abos(
    conn: &mut MySqlConnection,
    contact: u64,
    only: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    // nl-frei: callers resolve the contact by its own token or check it with `kontakt_gate`
    sqlx::query(
        "UPDATE abos SET unsubscribed_at = CASE WHEN status = 'unsubscribed' THEN unsubscribed_at ELSE ? END, \
         status = 'unsubscribed', confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, \
         request_ip = NULL, request_source = NULL, request_consent_version = NULL \
         WHERE contact_id = ? AND id = COALESCE(?, id) AND status <> 'ohne'",
    )
    .bind(millis(now))
    .bind(contact)
    .bind(only)
    .execute(conn)
    .await?;
    Ok(())
}

/// The only place that unsubscribes the person's own entry (no subscription, or all of them): keeps the first time of
/// unsubscribing and drops open requests, including a pending address change.
async fn unsubscribe_contact(
    conn: &mut MySqlConnection,
    contact: u64,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    // nl-frei: callers resolve the contact by its own token or check it with `kontakt_gate`
    sqlx::query(
        "UPDATE contacts SET unsubscribed_at = CASE WHEN status = 'unsubscribed' THEN unsubscribed_at ELSE ? END, \
         status = 'unsubscribed', confirm_token = NULL, confirm_expires_at = NULL, request_at = NULL, \
         request_email = NULL, request_ip = NULL, request_source = NULL, request_consent_version = NULL \
         WHERE id = ?",
    )
    .bind(millis(now))
    .bind(contact)
    .execute(conn)
    .await?;
    Ok(())
}

/// Art im `notify_log`: je Newsletter eine eigene Grenze; der Standard behält den bisherigen Namen.
/// One subscription of a person, as it is now (`current`) or as it was before a later confirmation.
#[derive(Debug, sqlx::FromRow)]
pub struct SubscriptionRecord {
    pub newsletter_id: u64,
    pub newsletter: String,
    pub status: String,
    pub signed_up_at: Option<NaiveDateTime>,
    pub confirmed_at: Option<NaiveDateTime>,
    pub confirm_ip: Option<String>,
    pub unsubscribed_at: Option<NaiveDateTime>,
    /// The sentence next to the tick box, where the form sent one.
    pub consent_wording: Option<String>,
    pub current: i64,
}

impl Store {
    /// Current and earlier subscriptions of a person in the newsletters of `scope`, standard newsletter first.
    /// The caller has checked the person against the scope.
    pub async fn subscription_records(
        &self,
        contact: u64,
        scope: &Scope,
    ) -> Result<Vec<SubscriptionRecord>, StoreError> {
        // nl-frei: the caller passed `kontakt_gate`; the rows are cut to its scope below
        let rows: Vec<SubscriptionRecord> = sqlx::query_as(
            "SELECT r.newsletter_id, n.name AS newsletter, r.status, r.signed_up_at, r.confirmed_at, r.confirm_ip, \
                    r.unsubscribed_at, r.consent_wording, r.current \
             FROM (SELECT contact_id, newsletter_id, status, signup_at AS signed_up_at, confirmed_at, confirm_ip, \
                          unsubscribed_at, consent_wording, 1 AS current FROM abos WHERE contact_id = ? \
                   UNION ALL \
                   SELECT contact_id, newsletter_id, 'earlier', signup_at, confirmed_at, confirm_ip, unsubscribed_at, \
                          consent_wording, 0 FROM consent_history WHERE contact_id = ?) r \
             JOIN newsletters n ON n.id = r.newsletter_id AND n.mandant_id = ? \
             ORDER BY n.standard IS NULL, n.id, r.current DESC",
        )
        .bind(contact)
        .bind(contact)
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .filter(|r| scope.includes(r.newsletter_id))
            .collect())
    }
}

async fn abo_id(
    conn: &mut MySqlConnection,
    contact: u64,
    newsletter: u64,
) -> Result<Option<u64>, sqlx::Error> {
    // nl-frei: Öffentlicher Weg: signup, no view of the administration
    sqlx::query_scalar("SELECT id FROM abos WHERE contact_id = ? AND newsletter_id = ?")
        .bind(contact)
        .bind(newsletter)
        .fetch_optional(conn)
        .await
}

/// Keeps a confirmed or left subscription as it is, before a new confirmation replaces its proof.
pub(crate) async fn keep_proof(conn: &mut MySqlConnection, abo: u64) -> Result<(), sqlx::Error> {
    // nl-frei: Öffentlicher Weg, or staff who passed `kontakt_gate`
    sqlx::query(
        "INSERT INTO consent_history (contact_id, newsletter_id, source, consent_text_version, consent_wording, \
           signup_at, signup_ip, confirmed_at, confirm_ip, unsubscribed_at) \
         SELECT contact_id, newsletter_id, source, consent_text_version, consent_wording, signup_at, signup_ip, \
           confirmed_at, confirm_ip, unsubscribed_at FROM abos \
         WHERE id = ? AND (confirmed_at IS NOT NULL OR unsubscribed_at IS NOT NULL)",
    )
    .bind(abo)
    .execute(conn)
    .await?;
    Ok(())
}

pub(crate) fn mail_art(newsletter: u64, standard: bool) -> String {
    if standard {
        "bestaetigen".into()
    } else {
        format!("best:{newsletter}")
    }
}

async fn abo_token(conn: &mut MySqlConnection, abo: u64) -> Result<Option<String>, sqlx::Error> {
    // nl-frei: Öffentlicher Weg: Bestätigung, keine Sicht der Verwaltung
    sqlx::query_scalar("SELECT unsubscribe_token FROM abos WHERE id = ?")
        .bind(abo)
        .fetch_one(conn)
        .await
}

/// Sperrt die Zeile der Person; alle öffentlichen Wege sperren zuerst sie, dann die Abos.
async fn sperren(conn: &mut MySqlConnection, contact: u64) -> Result<(), sqlx::Error> {
    // nl-frei: Öffentlicher Weg: Zeilensperre
    sqlx::query("SELECT id FROM contacts WHERE id = ? FOR UPDATE")
        .bind(contact)
        .execute(conn)
        .await?;
    Ok(())
}

/// Person und (Abo, Newsletter) zu einem gültigen Bestätigungs-Link, gesperrt. Ohne Abo: Wechsel der Adresse.
async fn bestaetigungs_ziel(
    conn: &mut MySqlConnection,
    token: &str,
    now: DateTime<Utc>,
) -> Result<(u64, Option<(u64, u64)>), StoreError> {
    if token.is_empty() {
        return Err(StoreError::NotFound);
    }
    let gueltig = |exp: Option<NaiveDateTime>| match exp {
        Some(e) if millis(now) <= e => Ok(()),
        _ => Err(StoreError::Expired),
    };
    // A confirm link of an entry that was merged confirms the remaining entry's open signup, if it has one.
    // nl-frei: Öffentlicher Weg: Bestätigungs-Link prüfen, keine Sicht der Verwaltung
    let remaining: Option<String> = sqlx::query_scalar(
        "SELECT a.confirm_token FROM former_link_tokens f JOIN abos a ON a.contact_id = f.contact_id \
         WHERE f.token = ? AND f.kind = 'confirm' AND a.confirm_token IS NOT NULL LIMIT 1",
    )
    .bind(token)
    .fetch_optional(&mut *conn)
    .await?;
    let token = remaining.as_deref().unwrap_or(token);
    // nl-frei: Öffentlicher Weg: Bestätigungs-Link prüfen, keine Sicht der Verwaltung
    let person: Option<(u64, u64, Option<NaiveDateTime>)> = sqlx::query_as(
        "SELECT id, CAST(request_email IS NOT NULL AS UNSIGNED), confirm_expires_at FROM contacts \
         WHERE confirm_token = ? AND (status <> 'subscribed' OR request_email IS NOT NULL)",
    )
    .bind(token)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((id, 1, exp)) = person {
        sperren(conn, id).await?;
        gueltig(exp)?;
        return Ok((id, None));
    }
    // nl-frei: Öffentlicher Weg: Bestätigungs-Link prüfen, keine Sicht der Verwaltung
    let mut contact: Option<u64> =
        sqlx::query_scalar("SELECT contact_id FROM abos WHERE confirm_token = ?")
            .bind(token)
            .fetch_optional(&mut *conn)
            .await?;
    if contact.is_none() {
        // Eine Anmeldung ohne Abo (vom vorigen Abbild während eines Updates angelegt): erst nachziehen.
        contact = person.map(|p| p.0);
    }
    let id = contact.ok_or(StoreError::NotFound)?;
    sperren(conn, id).await?;
    abo_abgleichen(conn, id).await?;
    // nl-frei: Öffentlicher Weg: Bestätigungs-Link prüfen, keine Sicht der Verwaltung
    let (abo, newsletter, exp): (u64, u64, Option<NaiveDateTime>) = sqlx::query_as(
        "SELECT id, newsletter_id, confirm_expires_at FROM abos \
         WHERE confirm_token = ? AND contact_id = ? AND status <> 'subscribed' FOR UPDATE",
    )
    .bind(token)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StoreError::NotFound)?;
    gueltig(exp)?;
    Ok((id, Some((abo, newsletter))))
}

/// Person und (Abo, Newsletter) zu einem Abmelde-Link, gesperrt. Ohne Abo (Import bei mehreren Newslettern):
/// der Link gilt für die Person.
async fn abmelde_ziel(
    conn: &mut MySqlConnection,
    token: &str,
) -> Result<(u64, Option<(u64, u64)>), StoreError> {
    if token.is_empty() {
        return Err(StoreError::NotFound);
    }
    // nl-frei: Öffentlicher Weg: Abmelde-Link prüfen, keine Sicht der Verwaltung
    let mut id: Option<u64> =
        sqlx::query_scalar("SELECT contact_id FROM abos WHERE unsubscribe_token = ?")
            .bind(token)
            .fetch_optional(&mut *conn)
            .await?;
    if id.is_none() {
        // nl-frei: Öffentlicher Weg: Abmelde-Link prüfen, keine Sicht der Verwaltung
        id = sqlx::query_scalar("SELECT id FROM contacts WHERE unsubscribe_token = ?")
            .bind(token)
            .fetch_optional(&mut *conn)
            .await?;
    }
    if id.is_none() {
        // The entry was merged into another one: its links act on that one.
        // nl-frei: Öffentlicher Weg: Abmelde-Link prüfen, keine Sicht der Verwaltung
        id = sqlx::query_scalar(
            "SELECT contact_id FROM former_link_tokens WHERE token = ? AND kind = 'unsubscribe'",
        )
        .bind(token)
        .fetch_optional(&mut *conn)
        .await?;
    }
    let id = id.ok_or(StoreError::NotFound)?;
    sperren(conn, id).await?;
    abo_abgleichen(conn, id).await?;
    // nl-frei: Öffentlicher Weg: Abmelde-Link prüfen, keine Sicht der Verwaltung
    let abo = sqlx::query_as(
        "SELECT id, newsletter_id FROM abos WHERE unsubscribe_token = ? AND contact_id = ? FOR UPDATE",
    )
    .bind(token)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok((id, abo))
}

/// Schreibt den Stand der Person nach `contacts`: angemeldet, sobald ein Abo angemeldet ist; sonst bleibt
/// „bereinigt“; sonst abgemeldet vor wartend vor „ohne“ (nur vorgemerkt). Nachweis und Zeiten kommen vom maßgeblichen Abo (bei einem
/// Newsletter ist das eine genaue Kopie). Ohne Abo ändert sich nichts.
pub async fn person_spiegeln(conn: &mut MySqlConnection, contact: u64) -> Result<(), sqlx::Error> {
    // nl-frei: Systemlauf: Spiegel der Person nach einer Änderung an ihren Abos
    let abo: Option<u64> = sqlx::query_scalar(
        "SELECT a.id FROM abos a JOIN newsletters n ON n.id = a.newsletter_id WHERE a.contact_id = ? \
         ORDER BY FIELD(a.status, 'subscribed', 'unsubscribed', 'pending', 'ohne'), n.standard IS NULL, \
           a.unsubscribed_at DESC, a.id LIMIT 1",
    )
    .bind(contact)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(abo) = abo else {
        return Ok(());
    };
    // nl-frei: Systemlauf: Spiegel der Person nach einer Änderung an ihren Abos
    sqlx::query(
        "UPDATE contacts c JOIN abos a ON a.id = ? SET \
           c.status = IF(c.status = 'cleaned' AND a.status <> 'subscribed', 'cleaned', a.status), \
           c.ohne_bestaetigung = a.ohne_bestaetigung, \
           c.source = a.source, c.consent_text_version = a.consent_text_version, c.signup_at = a.signup_at, \
           c.signup_ip = a.signup_ip, c.confirmed_at = a.confirmed_at, c.confirm_ip = a.confirm_ip, \
           c.unsubscribed_at = a.unsubscribed_at, c.request_at = a.request_at, c.request_ip = a.request_ip, \
           c.request_source = a.request_source, c.request_consent_version = a.request_consent_version, \
           c.confirm_token = IF(c.request_email IS NULL, a.confirm_token, c.confirm_token), \
           c.confirm_expires_at = IF(c.request_email IS NULL, a.confirm_expires_at, c.confirm_expires_at), \
           c.unsubscribe_token = COALESCE(c.unsubscribe_token, a.unsubscribe_token) \
         WHERE c.id = ?",
    )
    .bind(abo)
    .bind(contact)
    .execute(conn)
    .await?;
    Ok(())
}

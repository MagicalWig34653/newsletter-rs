//! Tools for the mails and pages to readers (cards DD603CB1, 336C5489): the same steps as the page "Mails an Leser", through
//! `signup_mails::service`. Each needs the chat right and `newsletter.verwalten`; test mails go only to the
//! customer's test addresses.

use super::{Ergebnis, Server, text, zeit_de};
use crate::permissions::Scope;
use crate::signup_mails::Kind;
use crate::signup_mails::service::{self, Ctx, Input};
use crate::store::Store;
use serde_json::{Value, json};

impl Server {
    async fn signup_newsletters(&self, u: &Scope) -> Result<Vec<u64>, String> {
        Ok(crate::permissions::newsletters_in_scope(&self.store, u)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, _, _)| id)
            .collect())
    }

    /// Which mail: `kind`, and for the texts of a newsletter `newsletter` (or the only/standard one). Tags have none;
    /// the texts of the whole installation belong to no newsletter and only a superadmin reads or changes them.
    async fn signup_target(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Result<Target, String> {
        if !a["tag"].is_null() {
            return Err(
                "Tags haben keine eigenen Anmelde-Mails; es gibt sie nur je Newsletter (newsletter, kind)."
                    .into(),
            );
        }
        let kind = Kind::parse(a["kind"].as_str().unwrap_or("confirm")).ok_or_else(|| {
            format!(
                "kind ist eines von: {}.",
                Kind::ALL.map(Kind::key).join(", ")
            )
        })?;
        if kind.is_installation() {
            self.only_superadmin(user).await?;
            return self.installation_target(kind).await;
        }
        Ok(Target {
            newsletter: self.newsletter_waehlen(u, a).await?,
            newsletters: self.signup_newsletters(u).await?,
            store: self.store.clone(),
            public_url: self.settings.public_url.clone(),
            installation: false,
            kind,
        })
    }

    async fn installation_target(&self, kind: Kind) -> Result<Target, String> {
        let store = self.store.fuer(crate::mailserver::MANDANT);
        let first = service::first_newsletter(&store)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Diese Mail gibt es nicht.")?;
        Ok(Target {
            newsletter: first,
            newsletters: vec![first],
            store,
            public_url: self.settings.public_url.clone(),
            installation: true,
            kind,
        })
    }

    pub(super) async fn signup_mails(&self, a: &Value, u: &Scope, user: Option<u64>) -> Ergebnis {
        let n = self.signup_newsletters(u).await?;
        let ctx = Ctx {
            store: &self.store,
            public_url: &self.settings.public_url,
            newsletters: &n,
            installation: false,
        };
        let mut l = service::list(&ctx).await.map_err(|e| e.to_string())?;
        // Optional: only one newsletter, chosen like everywhere else.
        if a.get("newsletter").is_some_and(|v| !v.is_null()) {
            let only = self.newsletter_waehlen(u, a).await?;
            l.retain(|m| m["newsletter_id"].as_u64() == Some(only));
        } else if self.only_superadmin(user).await.is_ok() {
            let all = self.installation_target(Kind::ServerTest).await?;
            l.extend(service::list(&all.ctx()).await.map_err(|e| e.to_string())?);
        }
        let lines: Vec<String> = l
            .iter()
            .map(|m| {
                let state = match m["state"].as_str() {
                    Some("own") => "eigener Text",
                    Some("draft") => "Änderung noch nicht übernommen",
                    _ => "Standardtext",
                };
                let off = if m["enabled"] == false {
                    ", ausgeschaltet"
                } else {
                    ""
                };
                format!(
                    "- {} „{}“: {state}{off}",
                    m["label"].as_str().unwrap_or_default(),
                    m["name"].as_str().unwrap_or_default()
                )
            })
            .collect();
        Ok((
            format!(
                "Mails und Seiten an Leser:\n{}\nÄndern: signup_mail_save, dann signup_mail_test, dann signup_mail_publish.",
                lines.join("\n")
            ),
            json!({"mails": l}),
        ))
    }

    pub(super) async fn reader_messages(&self) -> Ergebnis {
        let l = self
            .store
            .reader_message_list()
            .await
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = l
            .iter()
            .map(|m| {
                let text = m["text"]
                    .as_str()
                    .or(m["usual"].as_str())
                    .unwrap_or_default();
                let own = if m["text"].is_null() {
                    "Standardtext"
                } else {
                    "eigener Text"
                };
                format!(
                    "- {} ({}, {own}): {text}",
                    m["key"].as_str().unwrap_or_default(),
                    m["label"].as_str().unwrap_or_default()
                )
            })
            .collect();
        Ok((
            format!(
                "Meldungen im Formular (ändern: reader_message_save):\n{}",
                lines.join("\n")
            ),
            json!({"messages": l}),
        ))
    }

    pub(super) async fn reader_message_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let key = text(a, "key")?;
        let new = a["text"]
            .as_str()
            .ok_or("text fehlt (leer = Standardtext).")?;
        self.store
            .save_reader_message(key, new, "Assistent", chrono::Utc::now())
            .await
            .map_err(|e| match e {
                crate::store::StoreError::NotFound => {
                    "Diese Meldung gibt es nicht (siehe reader_messages).".to_string()
                }
                e => e.to_string(),
            })?;
        self.protokoll(user, "reader_message.save", ("newsletter", 0), key)
            .await;
        Ok((
            "Gespeichert; Leser sehen ab sofort diese Meldung.".into(),
            json!({"key": key, "saved": true}),
        ))
    }

    pub(super) async fn signup_mail_read(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let v = service::read(&t.ctx(), t.newsletter, t.kind)
            .await
            .map_err(|e| e.to_string())?;
        let current = &v["current"];
        let mut notes = vec![];
        if v["sent"] == false {
            notes.push(
                "Hinweis: Die Bestätigungs-Mail ist für diesen Newsletter ausgeschaltet; diese Mail geht gerade nicht \
                 raus (Anmeldungen gelten sofort)."
                    .to_string(),
            );
        }
        if let Some(missing) = v["missing_legal"].as_array().filter(|m| !m.is_empty()) {
            let names: Vec<&str> = missing.iter().filter_map(Value::as_str).collect();
            notes.push(format!(
                "Hinweis: Im Fuß fehlt {}, weil in den Einstellungen nichts eingetragen ist.",
                names.join(" und ")
            ));
        }
        if v["legal_removed"] == true {
            notes.push(
                "Hinweis: Diese Mail zeigt Impressum oder Datenschutz nicht (Baustein entfernt oder geändert)."
                    .to_string(),
            );
        }
        let versions: Vec<String> = v["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let when = if x["published_at"].is_null() {
                    "nicht übernommene Änderung".to_string()
                } else {
                    format!("übernommen {}", german(&x["published_at"]))
                };
                format!(
                    "- version {}: „{}“ ({when}, ersetzt {})",
                    x["id"],
                    x["subject"].as_str().unwrap_or_default(),
                    german(&x["replaced_at"])
                )
            })
            .collect();
        let versions = if versions.is_empty() {
            "Frühere Fassungen: keine.".to_string()
        } else {
            format!(
                "Frühere Fassungen (zurückholen mit signup_mail_restore):\n{}",
                versions.join("\n")
            )
        };
        Ok((
            format!(
                "{} „{}“ ({}). Betreff: {}\n\n{}\n\n{}{}{}",
                v["label"].as_str().unwrap_or_default(),
                v["name"].as_str().unwrap_or_default(),
                state_text(&v),
                current["subject"].as_str().unwrap_or_default(),
                current["text"].as_str().unwrap_or_default(),
                match v["fixed_parts"].as_str().unwrap_or_default() {
                    "" => String::new(),
                    parts => format!("Feste Teile: {parts}\n"),
                },
                notes.iter().map(|n| format!("{n}\n")).collect::<String>(),
                versions,
            ),
            v,
        ))
    }

    pub(super) async fn signup_mail_save(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let (newsletter, kind) = (t.newsletter, t.kind);
        let input = Input {
            subject: text(a, "subject")?.to_string(),
            text: a["text"].as_str().unwrap_or_default().to_string(),
            html: a["html"].as_str().map(str::to_string),
            blocks: Some(a["blocks"].clone()).filter(|b| !b.is_null()),
            text_manual: a["blocks"].is_null() || a["text"].is_string(),
            revision: None,
        };
        let v = service::save(
            &t.ctx(),
            newsletter,
            kind,
            input,
            a["revision"].as_str(),
            "Assistent",
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| e.to_string())?;
        self.protokoll(
            user,
            "signup_mail.save",
            t.object(),
            &service::key(newsletter, kind),
        )
        .await;
        Ok((
            "Als Änderung gespeichert; Leser bekommen weiter die bisherige Fassung. Nächster Schritt: \
             signup_mail_test, danach mit Zustimmung der Person signup_mail_publish."
                .into(),
            v,
        ))
    }

    pub(super) async fn signup_mail_test(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let (newsletter, kind) = (t.newsletter, t.kind);
        if kind.is_page() {
            let (v, title) = service::test(
                &t.ctx(),
                &*self.mailer,
                newsletter,
                kind,
                "",
                chrono::Utc::now(),
            )
            .await
            .map_err(|e| e.to_string())?;
            return Ok((
                format!(
                    "Vorschau der Seite „{title}“ (so sehen Leser sie, ohne den festen Rahmen):\n\n{}\n\nÜbernehmen \
                     (signup_mail_publish) erst, wenn die Person die Vorschau gesehen hat und es ausdrücklich will.",
                    v["preview"]["text"].as_str().unwrap_or_default()
                ),
                v,
            ));
        }
        if self.pruefadressen.is_empty() {
            return Err(
                "Keine Prüfadresse eingetragen (in der Verwaltung unter Einstellungen).".into(),
            );
        }
        let to = match a["adresse"].as_str().map(str::trim) {
            Some(x) if !x.is_empty() => x,
            _ => self.pruefadressen[0].as_str(),
        };
        if !self.pruefadressen.contains(&to.to_lowercase()) {
            return Err(format!(
                "{to} ist keine eingetragene Prüfadresse. Test-Mails gehen nur an: {}",
                self.pruefadressen.join(", ")
            ));
        }
        let (v, subject) = service::test(
            &t.ctx(),
            &*self.mailer,
            newsletter,
            kind,
            to,
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| e.to_string())?;
        self.protokoll(
            user,
            "signup_mail.test",
            t.object(),
            &service::key(newsletter, kind),
        )
        .await;
        Ok((
            format!(
                "Test-Mail „{subject}“ an {to} verschickt; ihre Links melden niemanden an. Übernehmen \
                 (signup_mail_publish) erst, wenn die Person die Test-Mail gesehen hat und es ausdrücklich will."
            ),
            v,
        ))
    }

    pub(super) async fn signup_mail_publish(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let (newsletter, kind) = (t.newsletter, t.kind);
        let v = service::publish(&t.ctx(), newsletter, kind, "Assistent", chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        self.protokoll(
            user,
            "signup_mail.publish",
            t.object(),
            &service::key(newsletter, kind),
        )
        .await;
        Ok((
            if kind.is_page() {
                "Übernommen: Leser sehen ab sofort diese Fassung der Seite."
            } else {
                "Übernommen: Ab sofort geht diese Fassung hinaus."
            }
            .into(),
            v,
        ))
    }

    pub(super) async fn signup_mail_reset(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let (newsletter, kind) = (t.newsletter, t.kind);
        if a["confirm"] != true {
            return Err(
                "Danach bekommen neue Anmeldungen den Standardtext; der eigene Text und eine offene Änderung bleiben \
                 unter den früheren Fassungen. Erst nach Zustimmung der Person mit confirm=true wiederholen."
                    .into(),
            );
        }
        let v = service::reset(&t.ctx(), newsletter, kind, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        self.protokoll(
            user,
            "signup_mail.reset",
            t.object(),
            &service::key(newsletter, kind),
        )
        .await;
        Ok(("Zurück auf den Standardtext.".into(), v))
    }

    pub(super) async fn signup_mail_restore(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let t = self.signup_target(a, u, user).await?;
        let (newsletter, kind) = (t.newsletter, t.kind);
        let Some(version) = a["version"].as_u64() else {
            return Err(
                "version fehlt: die Nummer einer früheren Fassung aus signup_mail_read.".into(),
            );
        };
        let v = service::restore(
            &t.ctx(),
            newsletter,
            kind,
            version,
            "Assistent",
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| e.to_string())?;
        self.protokoll(
            user,
            "signup_mail.restore",
            t.object(),
            &service::key(newsletter, kind),
        )
        .await;
        Ok((
            "Die frühere Fassung ist jetzt die offene Änderung; Leser bekommen weiter die bisherige. Nächster \
             Schritt: signup_mail_test, danach mit Zustimmung der Person signup_mail_publish."
                .into(),
            v,
        ))
    }

    pub(super) async fn signup_mail_welcome(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let Some(on) = a["enabled"].as_bool() else {
            return Err("enabled muss true oder false sein.".into());
        };
        let id = self.newsletter_waehlen(u, a).await?;
        let n = self.signup_newsletters(u).await?;
        let ctx = Ctx {
            store: &self.store,
            public_url: &self.settings.public_url,
            newsletters: &n,
            installation: false,
        };
        let v = service::enable(&ctx, id, on)
            .await
            .map_err(|e| e.to_string())?;
        let what = if on { "an" } else { "aus" };
        self.protokoll(
            user,
            "signup_mail.enabled",
            object(id),
            &format!("{}: {what}", service::key(id, Kind::Welcome)),
        )
        .await;
        Ok((
            if on {
                "Willkommens-Mail an: Wer bestätigt, bekommt sie ab sofort."
            } else {
                "Willkommens-Mail aus: Wer bestätigt, bekommt ab sofort keine."
            }
            .into(),
            v,
        ))
    }
}

/// Where a mail the assistant works on lives.
struct Target {
    store: Store,
    public_url: String,
    newsletters: Vec<u64>,
    installation: bool,
    newsletter: u64,
    kind: Kind,
}

impl Target {
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            store: &self.store,
            public_url: &self.public_url,
            newsletters: &self.newsletters,
            installation: self.installation,
        }
    }

    fn object(&self) -> (&'static str, u64) {
        if self.installation {
            ("installation", 0)
        } else {
            object(self.newsletter)
        }
    }
}

fn object(newsletter: u64) -> (&'static str, u64) {
    ("newsletter", newsletter)
}

fn state_text(v: &Value) -> &'static str {
    match v["state"].as_str() {
        Some("own") => "eigener Text",
        Some("draft") if v["draft_tested"] == true => {
            "Änderung mit Test-Mail, noch nicht übernommen"
        }
        Some("draft") => "Änderung ohne Test-Mail, noch nicht übernommen",
        _ => "Standardtext",
    }
}

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string", "description": "Kennung oder Name des Newsletters (siehe newsletters); ohne Angabe der einzige oder der Standard-Newsletter"});
    let kind = json!({"type": "string", "enum": Kind::ALL.map(Kind::key).to_vec(), "description": "confirm (Vorgabe) = Bestätigungs-Mail, welcome = Willkommens-Mail, unsubscribe_link = Systemmail „Neuer Abmelde-Link“, already_subscribed = Systemmail „Schon angemeldet“ (wer den Newsletter schon abonniert hat und sich erneut einträgt: Formular mit Tag immer, sonst je nach already_subscribed_mail in den Einstellungen; {{topic}} = Name des neuen Tags); Seiten im Browser: page_pending = „Bitte bestätigen“, page_confirmed = „Anmeldung bestätigt“, page_unsubscribed = „Abgemeldet“, page_link_expired = „Link abgelaufen“; weitere Zustände der Leserseiten (einmal für alle Newsletter; der Baustein controls mit Knopf, Feldbeschriftung und fallabhängigen Sätzen lässt sich ändern und verschieben, nicht entfernen): page_pending_all, page_signed_up, page_confirm, page_already, page_unsub, page_unsub_request, page_unsub_sent, page_unsub_invalid, page_closed, page_busy, page_busy_unsub, page_error, page_not_found, page_tag_confirm, page_tag_confirmed, page_tag_leave, page_tag_left, page_tag_invalid; access_notice = Hinweis an Personen mit vorhandenem Konto ({{admin_link}} Pflicht); Texte der ganzen Installation (nur Superadmin, ohne newsletter): signin_reset, signin_recovery, signin_code, new_device, account_locked, address_confirm, address_changed, delete_code, sender_probe, server_test (Mails zur Anmeldung an der Verwaltung und Prüf-Mails), page_list_gone, page_form_gone, page_form_failed, page_test_mail (Seiten ohne Newsletter); page_form_limit und page_form_partial = Antworten auf ein ohne Skript gesendetes Formular; Mails ans Team: invitation = Einladung in die Verwaltung ({{setup_link}} Pflicht), send_report = Bericht nach dem Versand (Bausteine send_numbers und unreachable nur dort)"});
    let target = json!({"newsletter": newsletter, "kind": kind});
    let with = |extra: Value| {
        let mut p = target.clone();
        if let (Some(p), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            p.extend(e.clone());
        }
        p
    };
    let read = json!({"readOnlyHint": true, "openWorldHint": false});
    let change = |destructive: bool| json!({"readOnlyHint": false, "destructiveHint": destructive, "idempotentHint": true, "openWorldHint": false});
    vec![
        json!({"name": "signup_mails", "title": "Mails und Seiten an Leser auflisten",
            "description": "Je Newsletter Bestätigungs- und Willkommens-Mail, die Systemmail „Neuer Abmelde-Link“ und die \
                            vier Bestätigungsseiten, mit Stand (Standardtext, eigener Text, Änderung offen). Tags haben \
                            keine eigenen Mails.",
            "inputSchema": {"type": "object", "properties": {"newsletter": {"type": "string", "description": "Kennung oder Name des Newsletters (siehe newsletters); ohne Angabe alle"}}},
            "annotations": read}),
        json!({"name": "reader_messages", "title": "Meldungen im Formular auflisten",
            "description": "Die Meldungen, die Leser am Anmeldeformular und bei der Bot-Prüfung sehen, mit Standardtext und eigenem Text.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": read}),
        json!({"name": "reader_message_save", "title": "Meldung im Formular ändern",
            "description": "Eigener Text für eine Meldung, gilt sofort für alle Leser. Nur auf ausdrücklichen Wunsch der Person. \
                            Leerer text: wieder Standardtext. Bei in_form=true zeigt das Formular selbst den Text: auf Websites mit kopiertem Code muss der Code dann neu kopiert werden.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter,
                "key": {"type": "string", "description": "Kennung aus reader_messages"},
                "text": {"type": "string", "description": "Eine Zeile; {{domain}} steht für die eingegebene Domain"}},
                "required": ["key", "text"]},
            "annotations": change(false)}),
        json!({"name": "signup_mail_read", "title": "Mail oder Seite an Leser lesen",
            "description": "Eine Mail oder Seite: gültige Fassung, offene Änderung, Standardtext, Platzhalter und die festen \
                            Teile, die das Programm immer anhängt. Bei Mails (nicht bei Seiten) stehen Logo und Fußzeilen \
                            selbst als Bausteine in current.blocks; footer_defaults nennt, was die Fußzeilen ohne eigenen \
                            Text sagen.",
            "inputSchema": {"type": "object", "properties": target},
            "annotations": read}),
        json!({"name": "signup_mail_save", "title": "Mail oder Seite an Leser ändern",
            "description": "Speichert eine Änderung; Leser bekommen sie erst nach signup_mail_test (bei Seiten: Vorschau) \
                            und signup_mail_publish. Der Bestätigungslink {{confirm_link}} bzw. der Abmeldelink \
                            {{unsubscribe_link}} muss in der Mail stehen; Fuß mit Impressum und Datenschutz hängt das \
                            Programm selbst an, außer die Mail besteht als Ganzes aus Bausteinen (erster Baustein page mit whole: true); dort müssen die nötigen Links selbst stehen. „Neuer Abmelde-Link“ gibt es nur einmal, beim ersten Newsletter, und gilt für alle. Bei mehreren Newslettern steht der Abmelde-Knopf in „Neuer Abmelde-Link“ mit seiner Hilfszeile je abonniertem Newsletter einmal; {{newsletter}} in der Beschriftung wird dessen Name. Seiten bestehen nur aus Bausteinen (blocks), ohne HTML. Auch dort sind mit page whole: true Logo (logo), Kontakt und Rechtliches (small mit part contact oder legal) Bausteine; form kennt zusätzlich consent_hint, choice_title, choice_more und choice_hint; others (title, button, done) ist die Liste „Weitere Newsletter“ auf „Abgemeldet“. Nur im Versandbericht: send_numbers (sent, skipped, failed = Text vor der Zahl) und unreachable (title, hint).",
            "inputSchema": {"type": "object", "properties": with(json!({
                "subject": {"type": "string", "description": "Betreff, eine Zeile; bei Seiten der Titel über dem Inhalt"},
                "text": {"type": "string", "description": "Text der Mail mit Platzhaltern wie {{newsletter}}, {{valid_days}}, {{topic}}, {{confirm_link}}, {{unsubscribe_link}}, {{signup_link}} (signup_mail_read nennt die Platzhalter der Art). Mit blocks optional: ohne Angabe schreibt das Programm die Textfassung aus den Bausteinen"},
                "html": {"type": "string", "description": "Optional, nur für Mails: HTML-Fassung"},
                "blocks": {"type": "array", "description": "Bausteine wie beim Entwurf (heading, text, button, note, divider, spacer, image, columns); Pflicht für Seiten. Bei Mails ist alles änderbar, verschiebbar und löschbar: \
                    zuerst {type: page, whole: true} (Farbe um die Mail, card, width, Schrift), {type: logo, media? (Nummer aus „Medien“; \
                    ohne = Logo aus den Einstellungen), width?, align?, link?} und {type: small, part?: reason|contact|legal|link_fallback, \
                    text?} (kleine Zeile; ohne text kommt der Inhalt aus den Einstellungen). Am besten current.blocks aus signup_mail_read \
                    ändern. Ohne diese Bausteine hängt das Programm Logo und Fuß selbst an. Nur page_signup: genau ein {type: form, email_label, email_placeholder?, button_label, consent_text}; hinter consent_text steht immer der Hinweis zur Abmeldung", "items": {"type": "object"}},
                "revision": {"type": "string", "description": "Optional: revision aus signup_mail_read; hat inzwischen jemand anderes geändert, wird nicht überschrieben"}
            })), "required": ["subject"]},
            "annotations": change(false)}),
        json!({"name": "signup_mail_test", "title": "Test-Mail oder Vorschau",
            "description": "Mails: schickt die Änderung (sonst die gültige Fassung) als „[Test] …“ an eine Prüfadresse; \
                            ihre Links melden niemanden an. Seiten: liefert die Vorschau. Erst danach geht \
                            signup_mail_publish.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "adresse": {"type": "string", "description": "Eine eingetragene Prüfadresse; ohne Angabe die erste"}
            }))},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true}}),
        json!({"name": "signup_mail_publish", "title": "Mail oder Seite übernehmen",
            "description": "Die getestete Änderung gilt sofort für alle Leser. Nur auf ausdrücklichen Wunsch der Person, \
                            nachdem sie die Test-Mail bzw. Vorschau gesehen hat.",
            "inputSchema": {"type": "object", "properties": target},
            "annotations": change(false)}),
        json!({"name": "signup_mail_reset", "title": "Mail oder Seite auf Standard",
            "description": "Danach gilt der Standardtext; eigener Text und offene Änderung bleiben unter den früheren \
                            Fassungen (signup_mail_restore). Ohne confirm=true nur die Rückfrage.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "confirm": {"type": "boolean", "description": "Erst nach Zustimmung der Person: wirklich zurücksetzen"}
            }))},
            "annotations": change(true)}),
        json!({"name": "signup_mail_restore", "title": "Frühere Fassung einer Mail oder Seite zurückholen",
            "description": "Holt eine frühere Fassung (Nummer aus signup_mail_read, „Frühere Fassungen“) als offene Änderung \
                            zurück; Leser bekommen sie erst nach signup_mail_test und signup_mail_publish. Eine offene \
                            Änderung bleibt unter den früheren Fassungen.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "version": {"type": "integer", "description": "Nummer der früheren Fassung"}
            })), "required": ["version"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}}),
        json!({"name": "signup_mail_welcome", "title": "Willkommens-Mail an- oder ausschalten",
            "description": "Schaltet die Willkommens-Mail eines Newsletters an oder aus; gilt sofort.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "enabled": {"type": "boolean", "description": "true an, false aus"}
            }, "required": ["enabled"]},
            "annotations": change(false)}),
    ]
}

/// A stored time of the JSON answer as the person reads it.
fn german(at: &Value) -> String {
    at.as_str()
        .and_then(|s| s.parse().ok())
        .map(zeit_de)
        .unwrap_or_default()
}

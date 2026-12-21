//! Mail servers for the assistant: the same steps as on the page „Mailserver“, with the same rights. Passwords are
//! only ever entered in the administration and never appear in an answer. Every server belongs to the installation,
//! one is the default of all, a newsletter may be assigned another one (card 9BF35111).

use super::{Ergebnis, Server};
use crate::mailserver::{Eingabe, MANDANT, Mailserver, tls_text};
use crate::store::StoreError;
use chrono::Utc;
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let newsletter =
        json!({"type": "string", "description": "Name of the newsletter (see newsletters)"});
    let id = json!({"type": "integer", "description": "Id of the server (see mail_servers); or give name"});
    let name = json!({"type": "string", "description": "Label of the server"});
    vec![
        json!({
            "name": "mail_servers",
            "title": "List mail servers",
            "description": "Every mail server of the installation, which one is the default of all and which one the \
                            newsletter sends over. Who manages all newsletters also sees where each server connects to \
                            and who it is assigned to.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "mail_server_check",
            "title": "Check a mail server and its DNS entries",
            "description": "Connects to the server step by step (address, port, encryption, login, sender) without \
                            sending a message, and looks up SPF, DKIM, DMARC and MX of the sender domain. Says what \
                            is missing and what to enter.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "name": name,
                "dkim_selector": {"type": "string", "description": "DKIM selector named by the mail provider"}}},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "mail_server_assign",
            "title": "Choose the mail server of a newsletter",
            "description": "The newsletter's campaigns and automatic mails go over this server. With default: true it \
                            follows the default of all again. Open drafts move along and need a new test mail. Only \
                            on explicit request.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "name": name,
                "default": {"type": "boolean", "description": "Follow the default of all"}}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "mail_server_test",
            "title": "Send a test mail over a mail server",
            "description": "Sends one test mail over this server to your own address.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "name": name}},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "mail_server_default",
            "title": "Choose the default mail server of all",
            "description": "Only for people who manage all newsletters. Every newsletter without its own assignment \
                            sends over this server from now on. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"id": id, "name": name}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "mail_server_save",
            "title": "Create or change a mail server",
            "description": "Only for people who manage all newsletters. Creates a server, or changes the one named by \
                            id or name. The password is entered in the administration, never here. Where a server in \
                            use connects to is changed in the administration only.",
            "inputSchema": {"type": "object", "properties": {
                "id": id, "name": name,
                "label": {"type": "string", "description": "New label"},
                "host": {"type": "string"}, "port": {"type": "integer"},
                "tls": {"type": "string", "enum": ["required", "wrapper", "none"]},
                "user": {"type": "string", "description": "Account name at the mail provider"},
                "sender_name": {"type": "string"}, "sender_address": {"type": "string"},
                "reply_to": {"type": "string"},
                "per_minute": {"type": "integer"}, "per_hour": {"type": "integer"}, "per_day": {"type": "integer"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "mail_server_delete",
            "title": "Delete a mail server",
            "description": "Only for people who manage all newsletters. Not the default of all, and only while no \
                            newsletter needs it. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"id": id, "name": name}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
    ]
}

fn message(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Diesen Mailserver gibt es nicht (siehe mail_servers).".into(),
        e => e.to_string(),
    }
}

/// The server named by `id` or `name`.
fn pick(list: Vec<Mailserver>, a: &Value) -> Result<Mailserver, String> {
    let name = a["name"].as_str().map(|n| n.trim().to_lowercase());
    let id = a["id"].as_u64();
    if id.is_none() && name.is_none() {
        return Err("Gib id oder name an.".into());
    }
    let mut found = list.into_iter().filter(|m| match id {
        Some(id) => m.id == id,
        None => name.as_deref() == Some(m.bezeichnung.to_lowercase().as_str()),
    });
    let first = found.next().ok_or_else(|| message(StoreError::NotFound))?;
    match found.next() {
        None => Ok(first),
        Some(_) => Err("Mehrere Mailserver heißen so; bitte die id angeben.".into()),
    }
}

fn line(m: &Mailserver) -> String {
    format!(
        "{} (id {}){}{}: {} <{}>",
        m.bezeichnung,
        m.id,
        if m.default_for_all {
            ", Standard für alle"
        } else {
            ""
        },
        if m.used_here { ", verschickt hier" } else { "" },
        m.absender_name,
        m.absender_adresse
    )
}

/// What everybody may know about a server: no target, no account.
fn brief(m: &Mailserver) -> Value {
    json!({"id": m.id, "label": m.bezeichnung, "default": m.default_for_all, "used_here": m.used_here,
        "sender_name": m.absender_name, "sender_address": m.absender_adresse, "reply_to": m.antwort_an})
}

impl Server {
    async fn record(&self, user: Option<u64>, customer: u64, action: &str, id: u64) {
        if let Err(e) = crate::benutzer::protokollieren(
            self.store.pool(),
            customer,
            user,
            "mcp",
            action,
            ("mailserver", Some(id)),
            "",
            Utc::now(),
        )
        .await
        {
            tracing::warn!("audit log: {e}");
        }
    }

    pub(super) async fn mail_servers(&self, user: Option<u64>) -> Ergebnis {
        let list = self
            .store
            .mailserver_liste(self.store.mandant())
            .await
            .map_err(message)?;
        let operator = self.only_superadmin(user).await.is_ok();
        let mut lines = Vec::new();
        let mut data = Vec::new();
        for m in &list {
            let mut v = brief(m);
            let mut text = line(m);
            if operator {
                let assigned = self.store.assigned_to(m.id).await.map_err(message)?;
                text.push_str(&format!(
                    "; {}:{}, Passwort {}; zugewiesen: {}",
                    m.host,
                    m.port,
                    if m.passwort_fehlt() {
                        "fehlt"
                    } else {
                        "in Ordnung"
                    },
                    if assigned.is_empty() {
                        "niemandem".to_string()
                    } else {
                        assigned.join(", ")
                    }
                ));
                for (key, value) in [
                    ("host", json!(m.host)),
                    ("port", json!(m.port)),
                    ("tls", json!(tls_text(m.tls))),
                    ("user", json!(m.benutzer)),
                    ("password_missing", json!(m.passwort_fehlt())),
                    ("assigned_to", json!(assigned)),
                ] {
                    v[key] = value;
                }
            }
            lines.push(text);
            data.push(v);
        }
        if lines.is_empty() {
            lines.push("Kein Mailserver.".into());
        }
        Ok((lines.join("\n"), json!({"mail_servers": data})))
    }

    /// A used server is changed only after a test mail over the new settings reached the person.
    async fn test_before_switching(
        &self,
        id: u64,
        input: &Eingabe,
        user: Option<u64>,
    ) -> Result<(), String> {
        let configs = self
            .store
            .untested_configs(id, input, &self.key)
            .await
            .map_err(message)?;
        if configs.is_empty() {
            return Ok(());
        }
        let to = self.test_address(user).await?;
        crate::mailserver::test_configs(&*self.mailer, &configs, &to)
            .await
            .map_err(message)
    }

    async fn test_address(&self, user: Option<u64>) -> Result<String, String> {
        Ok(match user {
            Some(u) => {
                crate::benutzer::benutzer(&self.store, u)
                    .await
                    .map_err(message)?
                    .email
            }
            None => self
                .pruefadressen
                .first()
                .cloned()
                .ok_or("Keine Prüfadresse eingerichtet.")?,
        })
    }

    async fn visible_server(&self, a: &Value) -> Result<Mailserver, String> {
        let list = self
            .store
            .mailserver_liste(self.store.mandant())
            .await
            .map_err(message)?;
        pick(list, a)
    }

    pub(super) async fn mail_server_assign(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let chosen = if a["default"].as_bool() == Some(true) {
            None
        } else {
            Some(self.visible_server(a).await?)
        };
        let customer = self.store.mandant();
        let now = self
            .store
            .assign_mail_server(customer, chosen.as_ref().map(|m| m.id))
            .await
            .map_err(message)?
            .ok_or("Es ist noch kein Mailserver eingerichtet.")?;
        self.record(user, customer, "mailserver.assign", now.id)
            .await;
        Ok((
            format!(
                "Dieser Newsletter verschickt jetzt über „{}“{}. Offene Entwürfe brauchen eine neue Test-Mail.",
                now.bezeichnung,
                if chosen.is_none() {
                    " (Standard für alle)"
                } else {
                    ""
                }
            ),
            json!({"id": now.id, "follows_default": chosen.is_none() || now.default_for_all}),
        ))
    }

    pub(super) async fn mail_server_check(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let operator = self.only_superadmin(user).await.is_ok();
        let m = self.visible_server(a).await?;
        let selector =
            crate::mail_check::selector(a["dkim_selector"].as_str().unwrap_or_default())?;
        let report = crate::mail_check::check(
            &m,
            &self.key,
            &self.installation,
            operator,
            selector.as_deref(),
        )
        .await;
        self.record(user, self.store.mandant(), "mailserver.check", m.id)
            .await;
        Ok((report.text(&m.bezeichnung), json!(report)))
    }

    pub(super) async fn mail_server_test(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let m = self.visible_server(a).await?;
        let to = self.test_address(user).await?;
        crate::mailserver::ziel_pruefen(&m.host, m.port.into(), self.installation.interne_ziele())
            .await
            .map_err(message)?;
        self.mailer
            .send(&m, crate::mailserver::test_mail(&m, &to))
            .await
            .map_err(|e| crate::mailserver::fehler_einfach(&e.to_string()))?;
        self.record(user, self.store.mandant(), "mailserver.test", m.id)
            .await;
        Ok((format!("Test-Mail an {to} verschickt."), json!({"to": to})))
    }

    pub(super) async fn mail_server_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let old = if a["id"].is_u64() || a["name"].is_string() {
            Some(self.visible_server(a).await?)
        } else {
            None
        };
        let word = |field: &str, before: Option<&str>, fallback: &str| {
            a[field].as_str().or(before).unwrap_or(fallback).to_string()
        };
        let number = |field: &str, before: Option<u32>, fallback: u32| {
            a[field]
                .as_u64()
                .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
                .or(before)
                .unwrap_or(fallback)
        };
        let o = old.as_ref();
        let input = Eingabe {
            bezeichnung: word("label", o.map(|m| m.bezeichnung.as_str()), ""),
            host: word("host", o.map(|m| m.host.as_str()), ""),
            port: number("port", o.map(|m| m.port.into()), 587),
            tls: word("tls", o.map(|m| tls_text(m.tls)), "required"),
            benutzer: word("user", o.map(|m| m.benutzer.as_str()), ""),
            passwort: None,
            absender_name: word("sender_name", o.map(|m| m.absender_name.as_str()), ""),
            absender_adresse: word("sender_address", o.map(|m| m.absender_adresse.as_str()), ""),
            antwort_an: word("reply_to", o.map(|m| m.antwort_an.as_str()), ""),
            pro_minute: number("per_minute", o.map(|m| m.grenzen.per_minute), 10),
            pro_stunde: number("per_hour", o.map(|m| m.grenzen.per_hour), 60),
            pro_tag: number("per_day", o.map(|m| m.grenzen.per_day), 500),
            ..Default::default()
        };
        let new_target = o.is_none_or(|m| {
            !m.host.eq_ignore_ascii_case(input.host.trim())
                || u32::from(m.port) != input.port
                || tls_text(m.tls) != input.tls
                || m.benutzer != input.benutzer.trim()
        });
        if let Some(m) = o
            && new_target
        {
            let used = m.default_for_all
                || !self
                    .store
                    .assigned_to(m.id)
                    .await
                    .map_err(message)?
                    .is_empty()
                || self
                    .store
                    .mailserver_in_benutzung(m)
                    .await
                    .map_err(message)?
                    > 0;
            if used {
                return Err(
                    "Dieser Mailserver wird benutzt. Server, Port, Verschlüsselung und Benutzer ändert die \
                     Person selbst unter „Mailserver“."
                        .into(),
                );
            }
        }
        if new_target {
            crate::mailserver::ziel_pruefen(
                &input.host,
                input.port,
                self.installation.interne_ziele(),
            )
            .await
            .map_err(message)?;
        }
        let now = Utc::now();
        let (id, action) = match o {
            Some(m) => {
                self.test_before_switching(m.id, &input, user).await?;
                self.store
                    .mailserver_aendern(m.id, &input, &self.key, now)
                    .await
                    .map_err(message)?;
                (m.id, "mailserver.aendern")
            }
            None => (
                self.store
                    .mailserver_anlegen(&input, &self.key, now)
                    .await
                    .map_err(message)?,
                "mailserver.anlegen",
            ),
        };
        self.record(user, MANDANT, action, id).await;
        let saved = self.store.installation_server(id).await.map_err(message)?;
        let hint = if saved.passwort_fehlt() {
            " Das Passwort fehlt noch: bitte in der Verwaltung unter „Mailserver“ eintragen."
        } else {
            ""
        };
        Ok((
            format!("Mailserver „{}“ gespeichert.{hint}", saved.bezeichnung),
            json!({"id": id, "password_missing": saved.passwort_fehlt()}),
        ))
    }

    pub(super) async fn mail_server_default(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let m = self.visible_server(a).await?;
        self.store
            .mailserver_zum_standard(m.id)
            .await
            .map_err(message)?;
        self.record(user, MANDANT, "mailserver.standard", m.id)
            .await;
        Ok((
            format!(
                "„{}“ ist jetzt der Standard für alle Newsletter ohne eigene Zuweisung.",
                m.bezeichnung
            ),
            json!({"id": m.id}),
        ))
    }

    pub(super) async fn mail_server_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let m = self.visible_server(a).await?;
        self.store
            .mailserver_loeschen(m.id)
            .await
            .map_err(message)?;
        self.record(user, MANDANT, "mailserver.loeschen", m.id)
            .await;
        Ok((
            format!("„{}“ gelöscht.", m.bezeichnung),
            json!({"id": m.id}),
        ))
    }
}

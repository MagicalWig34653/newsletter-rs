//! Mail servers for the assistant: the same steps as on the page „Mailserver“, with the same rights. Passwords are
//! only ever entered in the administration and never appear in an answer.

use super::{Ergebnis, Server};
use crate::mailserver::{Eingabe, MANDANT, Mailserver, ReleaseInput, tls_text};
use crate::mandanten::Mandant;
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
            "description": "The mail servers a newsletter can send with: own ones and shared ones of the operator, and \
                            which is the default. Who manages all newsletters also sees the settings and releases of \
                            every shared server.",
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
            "name": "mail_server_default",
            "title": "Choose the default mail server",
            "description": "Makes an own or shared server the newsletter's default for new campaigns and automatic \
                            mails. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "name": name}},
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
            "name": "mail_server_save",
            "title": "Create or change a shared mail server",
            "description": "Only for people who manage all newsletters. Creates a shared server, or changes the one \
                            named by id or name. The password is entered in the administration, never here. Where a \
                            server in use connects to is changed in the administration only.",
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
            "name": "mail_server_share",
            "title": "Release a shared mail server for newsletters",
            "description": "Only for people who manage all newsletters. Releases a shared server for all newsletters or \
                            for single ones, optionally with their own sender. A newsletter named here replaces its \
                            former entry; newsletters not named keep theirs. If id or name is an own server of \
                            `newsletter`, it becomes a shared one first: that newsletter keeps using it, and it cannot \
                            be turned back.",
            "inputSchema": {"type": "object", "properties": {
                "id": id, "name": name, "newsletter": newsletter,
                "all_newsletters": {"type": "boolean"},
                "newsletters": {"type": "array", "items": {"type": "object", "properties": {
                    "newsletter": {"type": "string"}, "released": {"type": "boolean"},
                    "sender_name": {"type": "string"}, "sender_address": {"type": "string"},
                    "reply_to": {"type": "string"}
                }, "required": ["newsletter", "released"]}}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "mail_server_delete",
            "title": "Delete a shared mail server",
            "description": "Only for people who manage all newsletters. Works only while no newsletter needs it. Only on \
                            explicit request.",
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
        if m.global { ", gemeinsam" } else { "" },
        if m.standard { ", Standard" } else { "" },
        m.absender_name,
        m.absender_adresse
    )
}

/// What a newsletter may know about a server; the target only of own servers.
fn brief(m: &Mailserver) -> Value {
    let mut v = json!({"id": m.id, "label": m.bezeichnung, "shared": m.global, "default": m.standard,
        "sender_name": m.absender_name, "sender_address": m.absender_adresse, "reply_to": m.antwort_an});
    if !m.global {
        v["host"] = json!(m.host);
        v["port"] = json!(m.port);
    }
    v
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
        let mut lines: Vec<String> = list.iter().map(line).collect();
        let mut data = json!({"mail_servers": list.iter().map(brief).collect::<Vec<_>>()});
        if self.only_superadmin(user).await.is_ok() {
            let mut shared = Vec::new();
            for m in self.store.global_servers().await.map_err(message)? {
                let (all, releases) = self.store.global_releases(m.id).await.map_err(message)?;
                let named = |f: fn(&crate::mailserver::Release) -> bool| {
                    releases
                        .iter()
                        .filter(|r| f(r))
                        .map(|r| r.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let released = if all {
                    "alle Newsletter".to_string()
                } else {
                    named(|r| r.released)
                };
                lines.push(format!(
                    "Gemeinsam: {} (id {}), {}:{}, Passwort {}; freigegeben für: {}; Standard bei: {}",
                    m.bezeichnung,
                    m.id,
                    m.host,
                    m.port,
                    if m.passwort_fehlt() { "fehlt" } else { "in Ordnung" },
                    if released.is_empty() { "niemanden" } else { &released },
                    named(|r| r.is_default),
                ));
                shared.push(json!({"id": m.id, "label": m.bezeichnung, "host": m.host, "port": m.port,
                    "tls": tls_text(m.tls), "user": m.benutzer, "password_missing": m.passwort_fehlt(),
                    "sender_name": m.absender_name, "sender_address": m.absender_adresse,
                    "all_newsletters": all, "newsletters": releases}));
            }
            data["shared_servers"] = json!(shared);
        }
        if lines.is_empty() {
            lines.push("Kein Mailserver.".into());
        }
        Ok((lines.join("\n"), data))
    }

    /// A used shared server is changed only after a test mail over the new settings reached the person.
    async fn test_before_switching(
        &self,
        id: u64,
        input: &Eingabe,
        base: bool,
        user: Option<u64>,
    ) -> Result<(), String> {
        let configs = self
            .store
            .untested_configs(id, input, &self.key, base)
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

    pub(super) async fn mail_server_default(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let m = self.visible_server(a).await?;
        self.store
            .mailserver_zum_standard(m.id)
            .await
            .map_err(message)?;
        self.record(user, self.store.mandant(), "mailserver.standard", m.id)
            .await;
        Ok((
            format!("„{}“ ist jetzt der Standard-Mailserver.", m.bezeichnung),
            json!({"id": m.id}),
        ))
    }

    pub(super) async fn mail_server_check(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let operator = self.only_superadmin(user).await.is_ok();
        let m = match self.visible_server(a).await {
            Ok(m) => m,
            // The operator checks a shared server before releasing it.
            Err(e) if operator => {
                pick(self.store.global_servers().await.map_err(message)?, a).map_err(|_| e)?
            }
            Err(e) => return Err(e),
        };
        let selector =
            crate::mail_check::selector(a["dkim_selector"].as_str().unwrap_or_default())?;
        let report = crate::mail_check::check(
            &m,
            &self.key,
            &self.installation,
            !m.global || operator,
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
            Some(pick(
                self.store.global_servers().await.map_err(message)?,
                a,
            )?)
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
            global: true,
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
            let (_, releases) = self.store.global_releases(m.id).await.map_err(message)?;
            if releases
                .iter()
                .any(|r| r.is_default || r.open_campaigns != 0)
            {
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
                self.test_before_switching(m.id, &input, true, user).await?;
                self.store
                    .global_update(m.id, &input, &self.key, now)
                    .await
                    .map_err(message)?;
                (m.id, "mailserver.aendern")
            }
            None => (
                self.store
                    .global_create(&input, &self.key, now)
                    .await
                    .map_err(message)?,
                "mailserver.anlegen",
            ),
        };
        self.record(user, MANDANT, action, id).await;
        let saved = self.store.global_server(id).await.map_err(message)?;
        let hint = if saved.passwort_fehlt() {
            " Das Passwort fehlt noch: bitte in der Verwaltung unter „Mailserver“ eintragen."
        } else {
            ""
        };
        Ok((
            format!(
                "Gemeinsamer Mailserver „{}“ gespeichert.{hint}",
                saved.bezeichnung
            ),
            json!({"id": id, "password_missing": saved.passwort_fehlt()}),
        ))
    }

    pub(super) async fn mail_server_share(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let shared = self.store.global_servers().await.map_err(message)?;
        // Not shared yet: an own server of the chosen customer, which becomes shared here.
        let (m, own) = match pick(shared, a) {
            Ok(m) => (m, false),
            Err(missing) => match self.visible_server(a).await {
                Ok(m) if !m.global => (m, true),
                _ => return Err(missing),
            },
        };
        let customers: Vec<Mandant> = crate::mandanten::liste(&self.store)
            .await
            .map_err(message)?;
        let mut list: Vec<ReleaseInput> = if own {
            customers
                .iter()
                .map(|k| ReleaseInput {
                    customer_id: k.id,
                    released: k.id == m.mandant_id,
                    ..Default::default()
                })
                .collect()
        } else {
            let (_, releases) = self.store.global_releases(m.id).await.map_err(message)?;
            releases
                .into_iter()
                .map(|r| ReleaseInput {
                    customer_id: r.customer_id,
                    released: r.released,
                    sender_name: r.sender_name,
                    sender_address: r.sender_address,
                    reply_to: r.reply_to,
                })
                .collect()
        };
        for wish in a["newsletters"].as_array().into_iter().flatten() {
            let wanted = wish["newsletter"].as_str().unwrap_or_default().trim();
            let customer = customers
                .iter()
                .find(|k| k.name.to_lowercase() == wanted.to_lowercase())
                .ok_or_else(|| format!("Den Newsletter „{wanted}“ gibt es nicht."))?;
            let released = wish["released"].as_bool().ok_or("released fehlt")?;
            let entry = list
                .iter_mut()
                .find(|r| r.customer_id == customer.id)
                .ok_or("Diesen Newsletter gibt es nicht.")?;
            entry.released = released;
            for (field, target) in [
                ("sender_name", &mut entry.sender_name),
                ("sender_address", &mut entry.sender_address),
                ("reply_to", &mut entry.reply_to),
            ] {
                if let Some(v) = wish[field].as_str() {
                    *target = v.to_string();
                }
            }
        }
        let all_customers = a["all_newsletters"].as_bool();
        if own {
            // Settings stay as they are, so there is nothing new to test.
            let input = Eingabe {
                all_customers,
                customers: Some(list),
                ..Eingabe::of(&m)
            };
            self.store
                .global_adopt(&m, &input, &self.key, Utc::now())
                .await
                .map_err(message)?;
        } else {
            let input = Eingabe {
                bezeichnung: m.bezeichnung.clone(),
                all_customers,
                customers: Some(list),
                ..Default::default()
            };
            self.test_before_switching(m.id, &input, false, user)
                .await?;
            self.store
                .global_share(m.id, &input)
                .await
                .map_err(message)?;
        }
        self.record(user, MANDANT, "mailserver.aendern", m.id).await;
        let what = if own {
            "ist jetzt ein gemeinsamer Mailserver, Freigaben gespeichert"
        } else {
            "Freigaben gespeichert"
        };
        Ok((format!("„{}“: {what}.", m.bezeichnung), json!({"id": m.id})))
    }

    pub(super) async fn mail_server_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let m = pick(self.store.global_servers().await.map_err(message)?, a)?;
        self.store.global_delete(m.id).await.map_err(message)?;
        self.record(user, MANDANT, "mailserver.loeschen", m.id)
            .await;
        Ok((
            format!("„{}“ gelöscht.", m.bezeichnung),
            json!({"id": m.id}),
        ))
    }
}

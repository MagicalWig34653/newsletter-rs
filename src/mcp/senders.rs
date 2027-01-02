//! Senders for the assistant (card CE415332): the same steps as on the page „Absender“, with the same rights. A
//! newsletter chooses a sender; the sender names the mail server it goes out over and how it is signed (DKIM).

use super::{Ergebnis, Server};
use crate::mailserver::MANDANT;
use crate::senders::{DkimMode, Input, Sender};
use crate::store::StoreError;
use chrono::Utc;
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let newsletter =
        json!({"type": "string", "description": "Name of the newsletter (see newsletters)"});
    let id = json!({"type": "integer", "description": "Id of the sender (see senders); or give address"});
    let address = json!({"type": "string", "description": "E-mail address of the sender"});
    vec![
        json!({
            "name": "senders",
            "title": "List senders",
            "description": "Every sender (name, address, domain, mail server, DKIM way), which one is the default of \
                            all, which one the newsletter sends with, and whether the DNS entries of its domain are \
                            in place.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "sender_dns",
            "title": "DNS entries of a sender's domain, checked now",
            "description": "Looks up SPF, DKIM, DMARC and MX of the sender's domain and says per entry whether it is \
                            right, with type, name and value to enter at the domain.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "address": address}},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "sender_test",
            "title": "Send a test mail of a sender",
            "description": "Sends a test mail as this sender to the registered test address (or the person). Its \
                            original, as it arrived, goes to sender_signature_check. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "address": address}},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "sender_signature_check",
            "title": "Check the signature of an arrived test mail",
            "description": "Says whether the own DKIM signature of the sender arrived intact. mail: the original of \
                            the arrived test mail with all header lines, unchanged. Nothing is stored.",
            "inputSchema": {"type": "object", "required": ["mail"], "properties": {"newsletter": newsletter,
                "id": id, "address": address, "mail": {"type": "string"}}},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "sender_assign",
            "title": "Choose the sender of a newsletter",
            "description": "The newsletter's campaigns and automatic mails go out with this sender. With default: \
                            true it follows the default of all again. Open drafts need a new test mail. Only on \
                            explicit request.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "id": id, "address": address,
                "default": {"type": "boolean", "description": "Follow the default of all"}}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "sender_save",
            "title": "Create or change a sender",
            "description": "Only for people who manage all newsletters. Creates a sender (name, address and mail_server \
                            needed), or changes the one named by id; a change keeps what is not given. dkim: 'own' = the newsletter system signs with its own key (the DNS entry comes from \
                            sender_dns), 'provider' = the mail provider signs, optionally with its selector.",
            "inputSchema": {"type": "object", "properties": {
                "id": {"type": "integer", "description": "Sender to change; without it a new one is created"},
                "name": {"type": "string", "description": "Name shown in the inbox, e.g. „Praxis Muster“"},
                "address": address,
                "reply_to": {"type": "string"},
                "mail_server": {"type": "integer", "description": "Id of the mail server (see mail_servers)"},
                "dkim": {"type": "string", "enum": ["own", "provider"]},
                "dkim_selector": {"type": "string"},
                "default": {"type": "boolean", "description": "New sender becomes the default of all"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "sender_default",
            "title": "Choose the default sender of all",
            "description": "Only for people who manage all newsletters. Every newsletter without its own choice sends \
                            with this sender from now on. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"id": id, "address": address}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "sender_delete",
            "title": "Delete a sender",
            "description": "Only for people who manage all newsletters. Not the default, not one a newsletter chose, \
                            not while a send with it is open. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {"id": id, "address": address}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
    ]
}

fn message(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Diesen Absender gibt es nicht (siehe senders).".into(),
        e => e.to_string(),
    }
}

fn line(s: &Sender, here: bool) -> String {
    let state = match s.warning() {
        None => format!("{} ist eingerichtet", s.domain()),
        Some(w) => w,
    };
    format!(
        "{} <{}> (id {}), über „{}“, DKIM {}{}{}. {state}",
        s.name,
        s.address,
        s.id,
        s.mail_server_label,
        match s.dkim_mode {
            DkimMode::Own => "vom Newslettersystem",
            DkimMode::Provider => "vom Mail-Anbieter",
        },
        if s.is_default {
            ", Standard für alle"
        } else {
            ""
        },
        if here { ", verschickt hier" } else { "" },
    )
}

impl Server {
    async fn record_sender(&self, user: Option<u64>, customer: u64, action: &str, id: u64) {
        if let Err(e) = crate::benutzer::protokollieren(
            self.store.pool(),
            customer,
            user,
            "mcp",
            action,
            ("sender", Some(id)),
            "",
            Utc::now(),
        )
        .await
        {
            tracing::warn!("audit log: {e}");
        }
    }

    /// The sender named by `id` or `address`.
    async fn pick_sender(&self, a: &Value) -> Result<Sender, String> {
        let all = self.store.senders().await.map_err(message)?;
        let address = a["address"].as_str().map(|x| x.trim().to_lowercase());
        let id = a["id"].as_u64();
        if id.is_none() && address.is_none() {
            return Err("Gib id oder address an.".into());
        }
        let found: Vec<Sender> = all
            .into_iter()
            .filter(|s| match id {
                Some(id) => s.id == id,
                None => address.as_deref() == Some(s.address.to_lowercase().as_str()),
            })
            .collect();
        if found.len() > 1 {
            // Several senders share the address: the one this newsletter sends as wins.
            let mine = self
                .store
                .sender_of(self.store.mandant())
                .await
                .map_err(message)?
                .map(|s| s.id);
            return match found.into_iter().find(|s| Some(s.id) == mine) {
                Some(s) => Ok(s),
                None => Err("Mehrere Absender haben diese Adresse; bitte die id angeben.".into()),
            };
        }
        found
            .into_iter()
            .next()
            .ok_or_else(|| message(StoreError::NotFound))
    }

    pub(super) async fn senders(&self) -> Ergebnis {
        let mine = self
            .store
            .sender_of(self.store.mandant())
            .await
            .map_err(message)?
            .map(|s| s.id);
        let all = self.store.senders().await.map_err(message)?;
        if all.is_empty() {
            return Ok((
                "Es ist noch kein Absender eingerichtet.".into(),
                json!({"senders": []}),
            ));
        }
        let text = all
            .iter()
            .map(|s| line(s, Some(s.id) == mine))
            .collect::<Vec<_>>()
            .join("\n");
        let data: Vec<Value> = all
            .iter()
            .map(|s| s.json(Some(s.id) == mine, 0, None))
            .collect();
        Ok((text, json!({"senders": data})))
    }

    pub(super) async fn sender_dns(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let s = self.pick_sender(a).await?;
        let operator = self.only_superadmin(user).await.is_ok();
        let (domain, now) =
            crate::senders::check_dns(&self.store, &self.installation, &s, Utc::now(), operator)
                .await
                .map_err(message)?;
        self.record_sender(user, self.store.mandant(), "sender.check", s.id)
            .await;
        let head = now
            .warning()
            .unwrap_or_else(|| format!("{} ist eingerichtet.", now.domain()));
        Ok((
            format!("{head}\n{}", domain.text()),
            json!({"domain": domain.domain, "records": domain.records, "status": now.status_json()}),
        ))
    }

    pub(super) async fn sender_test(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let s = self.pick_sender(a).await?;
        let server = self
            .store
            .installation_server(s.mail_server_id)
            .await
            .map_err(message)?;
        let server = crate::senders::outgoing(server, &s);
        let to = self.test_address(user).await?;
        crate::mailserver::ziel_pruefen(
            &server.host,
            server.port.into(),
            self.installation.interne_ziele(),
        )
        .await
        .map_err(message)?;
        let probe = crate::senders::probe_mail(&self.store, &s, &to).await;
        self.mailer
            .send(&server, probe)
            .await
            .map_err(|e| crate::mailserver::fehler_einfach(&e.to_string()))?;
        self.record_sender(user, self.store.mandant(), "sender.test", s.id)
            .await;
        Ok((
            format!("Test-Mail an {to} verschickt. Ihr Original prüft sender_signature_check."),
            json!({"to": to}),
        ))
    }

    pub(super) async fn sender_signature_check(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let s = self.pick_sender(a).await?;
        let mail = a["mail"]
            .as_str()
            .ok_or("Bitte die angekommene Test-Mail als mail angeben.")?;
        let verdict =
            crate::signature_check::check(self.installation.check_dns_server(), &s, mail).await;
        self.record_sender(user, self.store.mandant(), "sender.signature_check", s.id)
            .await;
        Ok((verdict.message.clone(), json!(verdict)))
    }

    pub(super) async fn sender_assign(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let chosen = if a["default"].as_bool() == Some(true) {
            None
        } else {
            Some(self.pick_sender(a).await?)
        };
        let customer = self.store.mandant();
        let now = self
            .store
            .assign_sender(customer, chosen.as_ref().map(|s| s.id))
            .await
            .map_err(message)?
            .ok_or("Es ist noch kein Absender eingerichtet.")?;
        self.record_sender(user, customer, "sender.assign", now.id)
            .await;
        Ok((
            format!(
                "Dieser Newsletter verschickt jetzt als „{}“ <{}>{}. Offene Entwürfe brauchen eine neue Test-Mail.",
                now.name,
                now.address,
                if chosen.is_none() {
                    " (Standard für alle)"
                } else {
                    ""
                }
            ),
            json!({"id": now.id, "follows_default": chosen.is_none() || now.is_default}),
        ))
    }

    pub(super) async fn sender_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        // A change keeps every field the call does not name; an empty text clears it.
        let old = match a["id"].as_u64() {
            Some(id) => Some(self.store.sender(id).await.map_err(message)?),
            None => None,
        };
        let text = |key: &str, kept: Option<&str>| -> String {
            a[key].as_str().or(kept).unwrap_or_default().into()
        };
        let old = old.as_ref();
        let dkim_mode = match a["dkim"].as_str() {
            Some("own") => DkimMode::Own,
            Some(_) => DkimMode::Provider,
            None => old.map(|s| s.dkim_mode).unwrap_or(DkimMode::Provider),
        };
        // The selector belongs to its signature way: the own one means nothing at the mail provider.
        let selector = old
            .filter(|s| s.dkim_mode == dkim_mode)
            .and_then(|s| s.dkim_selector.as_deref());
        let input = Input {
            name: text("name", old.map(|s| s.name.as_str())),
            address: text("address", old.map(|s| s.address.as_str())),
            reply_to: text("reply_to", old.map(|s| s.reply_to.as_str())),
            mail_server: a["mail_server"]
                .as_u64()
                .or(old.map(|s| s.mail_server_id))
                .unwrap_or_default(),
            dkim_mode,
            dkim_selector: text("dkim_selector", selector),
            standard: a["default"].as_bool().unwrap_or(false),
        };
        let id = match a["id"].as_u64() {
            Some(id) => {
                self.store
                    .sender_update(id, &input, &self.key, Utc::now())
                    .await
                    .map_err(message)?;
                id
            }
            None => self
                .store
                .sender_create(&input, &self.key, Utc::now())
                .await
                .map_err(message)?,
        };
        self.record_sender(
            user,
            MANDANT,
            if a["id"].is_u64() {
                "sender.update"
            } else {
                "sender.create"
            },
            id,
        )
        .await;
        Ok((
            format!(
                "Absender „{}“ gespeichert. Was bei der Domain einzutragen ist, zeigt sender_dns.",
                input.name.trim()
            ),
            json!({"id": id}),
        ))
    }

    pub(super) async fn sender_default(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let s = self.pick_sender(a).await?;
        self.store
            .sender_make_default(s.id)
            .await
            .map_err(message)?;
        self.record_sender(user, MANDANT, "sender.default", s.id)
            .await;
        Ok((
            format!(
                "„{}“ <{}> ist jetzt der Standard für alle Newsletter ohne eigene Auswahl.",
                s.name, s.address
            ),
            json!({"id": s.id}),
        ))
    }

    pub(super) async fn sender_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let s = self.pick_sender(a).await?;
        self.store.sender_delete(s.id).await.map_err(message)?;
        self.record_sender(user, MANDANT, "sender.delete", s.id)
            .await;
        Ok((
            format!("„{}“ <{}> gelöscht.", s.name, s.address),
            json!({"id": s.id}),
        ))
    }
}

//! Domain cards for the assistant (card 3E4351D2): the same list, check, add and remove as on the page
//! „Domains & Website“, with the same right.

use super::{Ergebnis, Server};
use crate::domains::{self, Context, DomainError};
use crate::store::StoreError;
use chrono::Utc;
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let newsletter =
        json!({"type": "string", "description": "Name of the newsletter (see newsletters)"});
    let domain =
        json!({"type": "string", "description": "The domain, e.g. beispielpraxis.example.test"});
    vec![
        json!({
            "name": "domains",
            "title": "List domains with their DNS entries",
            "description": "Every domain the newsletter uses or prepares, what uses it, and per DNS entry the name, \
                            type and value to enter and the state of the last check (gefunden, fehlt, falsch, nicht \
                            geprüft).",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "domain_check",
            "title": "Check a domain now",
            "description": "Looks up the DNS entries of one listed domain now. An entry that could not be asked is \
                            'nicht geprüft', never in order.",
            "inputSchema": {"type": "object", "required": ["domain"], "properties": {"newsletter": newsletter,
                "domain": domain}},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "domain_add",
            "title": "Add a domain",
            "description": "Adds a domain and answers with the DNS entries it needs. purposes: sender (mails come \
                            from it), links (address in e-mails, needs a subdomain), website (signup forms on it). \
                            Only on explicit request.",
            "inputSchema": {"type": "object", "required": ["domain", "purposes"], "properties": {
                "newsletter": newsletter, "domain": domain,
                "purposes": {"type": "array", "items": {"type": "string", "enum": ["sender", "links", "website"]}}}},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "domain_remove",
            "title": "Remove a domain",
            "description": "Removes a domain from the list, nothing at its provider. Refused with the reason while \
                            something uses it. Only on explicit request.",
            "inputSchema": {"type": "object", "required": ["domain"], "properties": {"newsletter": newsletter,
                "domain": domain}},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
    ]
}

fn message(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Diese Domain steht nicht in der Liste (siehe domains).".into(),
        e => e.to_string(),
    }
}

fn name(a: &Value) -> Result<&str, String> {
    a["domain"].as_str().ok_or_else(|| "Gib domain an.".into())
}

impl Server {
    async fn domain_context(&self, user: Option<u64>) -> Context<'_> {
        Context {
            installation: &self.installation,
            public_url: &self.settings.public_url,
            show_access: self.only_superadmin(user).await.is_ok(),
        }
    }

    async fn record_domain(&self, user: Option<u64>, action: &str, domain: &str) {
        if let Err(e) = crate::benutzer::protokollieren(
            self.store.pool(),
            self.store.mandant(),
            user,
            "mcp",
            action,
            ("domain", None),
            domain,
            Utc::now(),
        )
        .await
        {
            tracing::warn!("audit log: {e}");
        }
    }

    pub(super) async fn domains(&self, user: Option<u64>) -> Ergebnis {
        let show = self.domain_context(user).await.show_access;
        let cards = domains::cards(&self.store, show).await.map_err(message)?;
        let text = if cards.is_empty() {
            "Noch keine Domain. Ohne eigene Domain laufen Mails und Links über die Adresse des Systems.".into()
        } else {
            cards
                .iter()
                .map(domains::text)
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        Ok((text, json!({"domains": cards})))
    }

    pub(super) async fn domain_check(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let cx = self.domain_context(user).await;
        let card = domains::check(&self.store, &cx, name(a)?, Utc::now())
            .await
            .map_err(message)?;
        self.record_domain(user, "domain.check", &card.name).await;
        Ok((domains::text(&card), json!({"domain": card})))
    }

    pub(super) async fn domain_add(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let purposes: Vec<String> = a["purposes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_str().map(String::from))
            .collect();
        let cx = self.domain_context(user).await;
        let card = domains::add(&self.store, &cx, name(a)?, &purposes, Utc::now())
            .await
            .map_err(|e| match e {
                DomainError::Input { message, .. } => message,
                DomainError::Store(e) => message(e),
            })?;
        self.record_domain(user, "domain.add", &card.name).await;
        Ok((domains::text(&card), json!({"domain": card})))
    }

    pub(super) async fn domain_remove(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let removed = domains::remove(&self.store, name(a)?)
            .await
            .map_err(message)?;
        self.record_domain(user, "domain.remove", &removed).await;
        Ok((
            format!("„{removed}“ entfernt. Beim Anbieter der Domain ändert sich nichts."),
            json!({"domain": removed}),
        ))
    }
}

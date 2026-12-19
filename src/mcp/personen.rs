//! Werkzeuge zu Personen und ihren Kunden (wie die Seite je Person): nur für Superadmins, über alle Kunden.
//! Lokal über stdio (ohne Person) gilt alles. Was passiert, entscheidet [`crate::benutzer::kunde_aendern`].

use super::{Ergebnis, Server, text};
use crate::benutzer::{self, KundenAktion, KundenErgebnis};
use crate::mandanten::Mandant;
use serde_json::{Value, json};

pub(super) fn werkzeuge() -> Vec<Value> {
    vec![
        json!({
            "name": "personen",
            "title": "Personen und ihre Kunden auflisten",
            "description": "Alle Personen mit Zugang zur Verwaltung, je Person die Kunden und Gruppen. Nur für Personen, \
                            die alle Kunden verwalten.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "person_kunde",
            "title": "Person Kunden zuordnen",
            "description": "Gibt einer Person Zugang zu einem Kunden, ändert ihre Gruppen dort, entfernt den Kunden, \
                            verschiebt sie zu einem anderen oder entsperrt sie. Den letzten Kunden zu entfernen sperrt \
                            den Zugang: nur mit sperren: true und erst, nachdem die Person das ausdrücklich bestätigt \
                            hat. Beim Hinzufügen und Verschieben bekommt die Person eine Hinweis-Mail. Nur auf \
                            ausdrücklichen Wunsch.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Anmelde-Adresse der Person (siehe personen)"},
                "aktion": {"type": "string", "enum": ["hinzufuegen", "gruppen", "entfernen", "verschieben", "entsperren"]},
                "kunde": {"type": "string", "description": "Name des Kunden (bei verschieben: von hier)"},
                "nach": {"type": "string", "description": "Nur verschieben: Name des neuen Kunden"},
                "gruppen": {"type": "array", "items": {"type": "string"}, "description": "Gruppen beim Kunden, z. B. Verwaltung oder Adresspflege"},
                "sperren": {"type": "boolean", "description": "Nur beim letzten Kunden: Zugang sperren"}
            }, "required": ["email", "aktion"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
    ]
}

fn finden<'a>(kunden: &'a [Mandant], a: &Value, feld: &str) -> Result<&'a Mandant, String> {
    let w = text(a, feld)?.trim().to_lowercase();
    kunden
        .iter()
        .find(|m| m.name.to_lowercase() == w || m.kennung.as_deref() == Some(w.as_str()))
        .ok_or_else(|| {
            let n: Vec<&str> = kunden.iter().map(|m| m.name.as_str()).collect();
            format!("Diesen Kunden gibt es nicht. Zur Wahl: {}.", n.join(", "))
        })
}

impl Server {
    async fn nur_superadmin(&self, user: Option<u64>) -> Result<(), String> {
        match user {
            Some(u)
                if !benutzer::ist_superadmin(&self.store, u)
                    .await
                    .map_err(|e| e.to_string())? =>
            {
                Err(benutzer::NUR_SUPERADMIN.into())
            }
            _ => Ok(()),
        }
    }

    pub(super) async fn personen(&self, user: Option<u64>) -> Ergebnis {
        self.nur_superadmin(user).await?;
        let db = |e: crate::store::StoreError| e.to_string();
        let ids: Vec<u64> = sqlx::query_scalar("SELECT id FROM users ORDER BY name, id")
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| e.to_string())?;
        let mut daten = Vec::new();
        let mut zeilen = Vec::new();
        for id in ids {
            let (p, kunden) = benutzer::kunden_uebersicht(&self.store, id)
                .await
                .map_err(db)?;
            let bei: Vec<_> = kunden.iter().filter(|k| k.mitglied).collect();
            let namen: Vec<String> = bei
                .iter()
                .map(|k| format!("{} [{}]", k.name, k.gewaehlt.join(", ")))
                .collect();
            let zusatz = match (p.gesperrt, p.superadmin) {
                (true, _) => ", gesperrt",
                (false, true) => ", verwaltet alle Kunden",
                _ => "",
            };
            zeilen.push(format!(
                "{} ({}){zusatz}: {}",
                p.name,
                p.email,
                namen.join(", ")
            ));
            daten.push(json!({
                "email": p.email, "name": p.name, "gesperrt": p.gesperrt, "alle_kunden": p.superadmin,
                "kunden": bei.iter().map(|k| json!({"kunde": k.name, "gruppen": k.gewaehlt})).collect::<Vec<_>>(),
            }));
        }
        Ok((zeilen.join("\n"), json!({"personen": daten})))
    }

    pub(super) async fn person_kunde(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.nur_superadmin(user).await?;
        let db = |e: crate::store::StoreError| e.to_string();
        let email = text(a, "email")?.trim();
        let id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE email_norm = ?")
            .bind(crate::store::norm_key(email))
            .fetch_optional(self.store.pool())
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Diese Person gibt es nicht (siehe personen).")?;
        let kunden = crate::mandanten::liste(&self.store).await.map_err(db)?;
        let gruppen: Vec<String> = a["gruppen"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g.as_str().map(String::from))
            .collect();
        let kunde = || finden(&kunden, a, "kunde").map(|m| m.id);
        let mut neu = None;
        let aktion = match text(a, "aktion")? {
            "hinzufuegen" => {
                neu = Some(kunde()?);
                KundenAktion::Hinzufuegen {
                    kunde: kunde()?,
                    gruppen,
                }
            }
            "gruppen" => KundenAktion::Gruppen {
                kunde: kunde()?,
                gruppen,
            },
            "entfernen" => KundenAktion::Entfernen {
                kunde: kunde()?,
                sperren: a["sperren"] == json!(true),
            },
            "verschieben" => {
                let nach = finden(&kunden, a, "nach")?.id;
                neu = Some(nach);
                KundenAktion::Verschieben {
                    kunde: kunde()?,
                    nach,
                    gruppen,
                }
            }
            "entsperren" => KundenAktion::Entsperren,
            _ => return Err("Diese aktion gibt es nicht.".into()),
        };
        let now = chrono::Utc::now();
        let ergebnis = benutzer::kunde_aendern(&self.store, id, &aktion, user, "mcp", now)
            .await
            .map_err(|e| match e {
                crate::store::StoreError::NotFound => "Nicht gefunden.".into(),
                e => e.to_string(),
            })?;
        let meldung = match ergebnis {
            KundenErgebnis::Gesperrt => "Der Zugang ist gesperrt.".to_string(),
            KundenErgebnis::LetzterKunde(t) => {
                return Err(format!(
                    "{t} Frag die Person, ob sie das will, und rufe dann mit sperren: true erneut auf."
                ));
            }
            KundenErgebnis::Gespeichert => match neu {
                Some(m) => format!("Gespeichert. {}", self.zugang_hinweis(m, id).await),
                None => "Gespeichert.".into(),
            },
        };
        Ok((meldung, json!({"email": email})))
    }

    /// Hinweis-Mail an eine Person, die bei `mandant` neu Zugang hat; sagt, was damit geschah.
    async fn zugang_hinweis(&self, mandant: u64, id: u64) -> String {
        let person = match benutzer::benutzer(&self.store, id).await {
            Ok(p) if !p.gesperrt => p,
            _ => return "Keine Hinweis-Mail, der Zugang ist gesperrt.".into(),
        };
        let Ok(Some(ms)) = self.store.mailserver_standard(mandant).await else {
            return "Keine Hinweis-Mail, bei diesem Kunden ist kein Mailserver eingerichtet."
                .into();
        };
        let mail = crate::verwaltung::zugang_mail(
            &ms.absender_name,
            &person.email,
            &self.settings.public_url,
        );
        match self.mailer.send(&ms, mail).await {
            Ok(()) => "Die Person bekommt eine Hinweis-Mail.".into(),
            Err(e) => {
                tracing::warn!("Hinweis-Mail: {e}");
                "Die Hinweis-Mail ließ sich nicht verschicken.".into()
            }
        }
    }
}

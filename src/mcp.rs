//! Bedienung durch den Assistenten: ein MCP-Server (Model Context Protocol) über stdio.
//!
//! Der Assistent startet `newsletter mcp` als Kindprozess und spricht JSON-RPC 2.0, eine Nachricht
//! je Zeile. Zugang hat, wer das Programm mit den Zugangsdaten der Datenbank starten darf; eine
//! Netzwerk-Schnittstelle gibt es nicht. Schutz vor ungewolltem Versand:
//! - Test-Mails nur an eingetragene Prüfadressen (`NEWSLETTER_MCP_TEST_ADDRESSES`).
//! - Freigabe nur mit dem Code der letzten Test-Mail und nur, wenn sich der Inhalt seitdem nicht
//!   geändert hat; eine zweite Freigabe ist ein Fehler.
//! - Import nur aus einem eingetragenen Ordner (`NEWSLETTER_MCP_IMPORT_DIR`) und erst nach einem
//!   Probelauf: Gespeichert wird nur mit dem Code genau dieses Probelaufs.

use crate::import::{self, Art, Optionen};
use crate::mailer::Mailer;
use crate::store::Store;
use crate::versand;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Protokollversionen, die dieser Server versteht; die erste ist die bevorzugte.
const VERSIONEN: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const ANLEITUNG: &str = "Newsletter verschicken: 1. entwurf_speichern (Betreff, Text). \
2. test_mail_senden an die Prüfadresse der Person und sie die Mail ansehen lassen. \
3. Erst wenn die Person im Gespräch ausdrücklich „an alle senden“ o. ä. gesagt hat: freigeben mit dem \
Freigabe-Code der letzten Test-Mail. Jede Änderung braucht eine neue Test-Mail. \
4. bericht zeigt, wie viele Mails raus sind und welche Adressen nicht erreichbar waren. \
Import aus Mailchimp: erst import_mailchimp ohne ausfuehren_code (Probelauf), Ergebnis der Person \
zeigen, nach ihrer Zustimmung mit dem ausfuehren_code des Probelaufs wiederholen.";

/// Der MCP-Server mit allem, was die Werkzeuge brauchen.
pub struct Server {
    pub store: Store,
    pub mailer: Arc<dyn Mailer>,
    pub settings: versand::Settings,
    /// Erlaubte Empfänger von Test-Mails (klein geschrieben).
    pub pruefadressen: Vec<String>,
    /// Ordner, aus dem importiert werden darf.
    pub import_dir: Option<PathBuf>,
}

/// Liest eine Liste von Prüfadressen (durch Komma getrennt).
pub fn pruefadressen(liste: &str) -> Vec<String> {
    liste
        .split(',')
        .map(|a| a.trim().to_lowercase())
        .filter(|a| !a.is_empty())
        .collect()
}

type Ergebnis = Result<(String, Value), String>;

impl Server {
    /// Liest JSON-RPC-Zeilen von `ein` und schreibt die Antworten nach `aus`, bis `ein` endet.
    pub async fn run<R, W>(&self, ein: R, mut aus: W) -> std::io::Result<()>
    where
        R: tokio::io::AsyncBufRead + Unpin,
        W: tokio::io::AsyncWrite + Unpin,
    {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
        let mut zeilen = ein.lines();
        while let Some(z) = zeilen.next_line().await? {
            if z.trim().is_empty() {
                continue;
            }
            if let Some(antwort) = self.handle(&z).await {
                aus.write_all(antwort.to_string().as_bytes()).await?;
                aus.write_all(b"\n").await?;
                aus.flush().await?;
            }
        }
        Ok(())
    }

    /// Bearbeitet eine Nachricht; Benachrichtigungen (ohne `id`) bekommen keine Antwort.
    pub async fn handle(&self, zeile: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(zeile) {
            Ok(v) => v,
            Err(e) => return Some(fehler(Value::Null, -32700, &format!("kein JSON: {e}"))),
        };
        let id = msg.get("id").cloned()?;
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let antwort = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
        Some(match msg["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let gewuenscht = params["protocolVersion"].as_str().unwrap_or_default();
                let version = VERSIONEN
                    .iter()
                    .find(|v| **v == gewuenscht)
                    .unwrap_or(&VERSIONEN[0]);
                antwort(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "newsletter", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": ANLEITUNG,
                }))
            }
            "ping" => antwort(json!({})),
            "tools/list" => antwort(json!({"tools": werkzeuge()})),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let r = match name {
                    "entwurf_speichern" => self.entwurf(&args).await,
                    "test_mail_senden" => self.test_mail(&args).await,
                    "freigeben" => self.freigeben(&args).await,
                    "bericht" => self.bericht(&args).await,
                    "import_mailchimp" => self.import(&args).await,
                    _ => Err(format!("unbekanntes Werkzeug {name:?}")),
                };
                antwort(match r {
                    Ok((text, daten)) => json!({
                        "content": [{"type": "text", "text": text}],
                        "structuredContent": daten,
                    }),
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                })
            }
            m => fehler(id, -32601, &format!("unbekannte Methode {m:?}")),
        })
    }

    async fn entwurf(&self, a: &Value) -> Ergebnis {
        let betreff = text(a, "betreff")?;
        let inhalt = text(a, "text")?;
        let html = a["html"].as_str();
        let id = match a.get("id").filter(|v| !v.is_null()) {
            Some(v) => {
                let id = v.as_u64().ok_or("id muss eine Zahl sein")?;
                self.store
                    .update_campaign(id, betreff, inhalt, html)
                    .await
                    .map_err(|e| e.to_string())?;
                id
            }
            None => self
                .store
                .create_campaign(betreff, inhalt, html, chrono::Utc::now())
                .await
                .map_err(|e| e.to_string())?,
        };
        Ok((
            format!("Entwurf {id} gespeichert. Als Nächstes eine Test-Mail senden."),
            json!({"id": id}),
        ))
    }

    async fn test_mail(&self, a: &Value) -> Ergebnis {
        let id = nummer(a, "id")?;
        let adresse = text(a, "adresse")?.trim();
        if self.pruefadressen.is_empty() {
            return Err("Keine Prüfadresse eingetragen (NEWSLETTER_MCP_TEST_ADDRESSES).".into());
        }
        if !self.pruefadressen.contains(&adresse.to_lowercase()) {
            return Err(format!(
                "{adresse} ist keine eingetragene Prüfadresse. Test-Mails gehen nur an: {}",
                self.pruefadressen.join(", ")
            ));
        }
        let c = versand::send_test(&self.store, &*self.mailer, &self.settings, id, adresse).await?;
        let code = self
            .store
            .mark_tested(&c)
            .await
            .map_err(|e| e.to_string())?;
        Ok((
            format!(
                "Test-Mail „[Test] {}“ an {adresse} verschickt. Freigabe-Code dieser Fassung: {code}. \
                 Freigeben erst, wenn die Person die Test-Mail gesehen und ausdrücklich freigegeben hat.",
                c.subject
            ),
            json!({"id": id, "betreff": c.subject, "an": adresse, "freigabe_code": code}),
        ))
    }

    async fn freigeben(&self, a: &Value) -> Ergebnis {
        let id = nummer(a, "id")?;
        let code = text(a, "freigabe_code")?;
        let n = self
            .store
            .approve_tested_campaign(id, code, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        Ok((
            format!(
                "Newsletter {id} freigegeben für {n} angemeldete Empfänger. Der Versand läuft in \
                 Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht."
            ),
            json!({"id": id, "empfaenger": n}),
        ))
    }

    async fn bericht(&self, a: &Value) -> Ergebnis {
        let id = nummer(a, "id")?;
        let r = self.store.report(id).await.map_err(|e| e.to_string())?;
        let zustand = match r.status.as_str() {
            "draft" => "Entwurf, noch nicht freigegeben",
            "approved" | "sending" => "Versand läuft",
            "paused" => "angehalten",
            "done" => "fertig",
            x => x,
        };
        let mut t = format!(
            "Newsletter {id}: {zustand}. Gesendet: {} von {}, wartend {}, übersprungen (inzwischen \
             abgemeldet) {}, nicht erreichbar {}.",
            r.sent,
            r.total,
            r.pending,
            r.skipped,
            r.failed.len()
        );
        for f in &r.failed {
            t.push_str(&format!("\n- {}: {}", f.email, f.error));
        }
        Ok((t, serde_json::to_value(&r).map_err(|e| e.to_string())?))
    }

    async fn import(&self, a: &Value) -> Ergebnis {
        let ordner = self.import_dir.as_ref().ok_or(
            "Import über den Assistenten ist nicht eingerichtet (NEWSLETTER_MCP_IMPORT_DIR fehlt).",
        )?;
        let tz_name = a["zeitzone"].as_str().unwrap_or("UTC");
        let tz: chrono_tz::Tz = tz_name
            .parse()
            .map_err(|_| format!("unbekannte Zeitzone {tz_name:?}"))?;
        let ohne = match a["ohne_bestaetigung"].as_str().unwrap_or("uebernehmen") {
            "uebernehmen" => false,
            "ueberspringen" => true,
            v => {
                return Err(format!(
                    "ohne_bestaetigung: uebernehmen oder ueberspringen, nicht {v:?}"
                ));
            }
        };
        let mut gelesen = vec![];
        let mut fingerabdruck = format!("{tz_name}\n{ohne}\n");
        for (feld, art) in [
            ("angemeldet", Art::Angemeldet),
            ("abgemeldet", Art::Abgemeldet),
            ("bereinigt", Art::Bereinigt),
        ] {
            let Some(name) = a[feld].as_str() else {
                continue;
            };
            let pfad = im_ordner(ordner, name)?;
            let daten = std::fs::read(&pfad).map_err(|e| format!("{name}: {e}"))?;
            fingerabdruck.push_str(&format!("{feld}:{name}:{}\n", sha(&daten)));
            gelesen.push(import::lesen(art, name, &daten, tz)?);
        }
        if gelesen.is_empty() {
            return Err(
                "mindestens eine Datei nötig (angemeldet, abgemeldet oder bereinigt)".into(),
            );
        }
        let code = versand::code(&sha(fingerabdruck.as_bytes()));
        let ausfuehren = match a["ausfuehren_code"].as_str() {
            None => false,
            Some(c) if c.trim() == code => true,
            Some(_) => {
                return Err(
                    "Der ausfuehren_code passt nicht zu einem Probelauf mit genau diesen \
                            Dateien und Einstellungen. Erst den Probelauf wiederholen."
                        .into(),
                );
            }
        };
        let opt = Optionen {
            einwilligung_version: import::SOURCE.into(),
            ohne_bestaetigung_ueberspringen: ohne,
            ausfuehren,
        };
        let b = import::importieren(&self.store, gelesen, &opt, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        let mut text = b.text();
        let mut daten = serde_json::to_value(&b).map_err(|e| e.to_string())?;
        if !ausfuehren {
            text.push_str(&format!(
                "\nZum Speichern nach Zustimmung der Person erneut aufrufen mit ausfuehren_code {code}."
            ));
            daten["ausfuehren_code"] = json!(code);
        }
        Ok((text, daten))
    }
}

/// Pfad einer Datei, die sicher im Ordner liegt (keine absoluten Pfade, kein `..` hinaus).
fn im_ordner(ordner: &Path, name: &str) -> Result<PathBuf, String> {
    let basis = ordner
        .canonicalize()
        .map_err(|e| format!("Import-Ordner: {e}"))?;
    let pfad = basis
        .join(name)
        .canonicalize()
        .map_err(|e| format!("{name}: {e}"))?;
    if !pfad.starts_with(&basis) || !pfad.is_file() {
        return Err(format!("{name}: nur Dateien im Import-Ordner sind erlaubt"));
    }
    Ok(pfad)
}

fn sha(daten: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    versand::hex(&Sha256::digest(daten))
}

fn fehler(id: Value, code: i64, text: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}})
}

fn text<'a>(a: &'a Value, feld: &str) -> Result<&'a str, String> {
    a[feld].as_str().ok_or_else(|| format!("{feld} fehlt"))
}

fn nummer(a: &Value, feld: &str) -> Result<u64, String> {
    a[feld]
        .as_u64()
        .ok_or_else(|| format!("{feld} fehlt oder ist keine Zahl"))
}

/// Beschreibung der Werkzeuge für `tools/list`.
fn werkzeuge() -> Value {
    let id = json!({"type": "integer", "description": "Nummer des Newsletters"});
    json!([
        {
            "name": "entwurf_speichern",
            "title": "Newsletter-Entwurf speichern",
            "description": "Legt einen Newsletter-Entwurf an (ohne id) oder ändert ihn (mit id). Verschickt nichts. \
                            Nach jeder Änderung ist eine neue Test-Mail nötig.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "betreff": {"type": "string", "description": "Betreff, eine Zeile"},
                "text": {"type": "string", "description": "Inhalt als Text; die Abmelde-Fußzeile kommt automatisch dazu"},
                "html": {"type": "string", "description": "Optional: Inhalt als HTML"}
            }, "required": ["betreff", "text"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        },
        {
            "name": "test_mail_senden",
            "title": "Test-Mail senden",
            "description": "Schickt den Entwurf als Test-Mail an eine eingetragene Prüfadresse und liefert den \
                            Freigabe-Code genau dieser Fassung. Geht nie an Abonnenten.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "adresse": {"type": "string", "description": "Eingetragene Prüfadresse"}
            }, "required": ["id", "adresse"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        },
        {
            "name": "freigeben",
            "title": "Newsletter an alle freigeben",
            "description": "Verschickt den Newsletter an ALLE angemeldeten Kontakte. Nicht rückgängig zu machen. \
                            Nur aufrufen, wenn die Person die Test-Mail gesehen und im Gespräch ausdrücklich den \
                            Versand an alle verlangt hat. Braucht den Freigabe-Code der letzten Test-Mail.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "freigabe_code": {"type": "string", "description": "Code aus test_mail_senden für die aktuelle Fassung"}
            }, "required": ["id", "freigabe_code"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true}
        },
        {
            "name": "bericht",
            "title": "Versandbericht",
            "description": "Stand des Versands: gesendet, wartend, übersprungen und nicht erreichbare Adressen mit Grund.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "import_mailchimp",
            "title": "Kontakte aus Mailchimp importieren",
            "description": "Gleicht Mailchimp-Exportdateien aus dem Import-Ordner mit den Kontakten ab. Ohne \
                            ausfuehren_code ein Probelauf (speichert nichts) mit Bericht und Code. Speichern nur \
                            nach Zustimmung der Person mit dem Code des Probelaufs. Verschickt nie Mails.",
            "inputSchema": {"type": "object", "properties": {
                "angemeldet": {"type": "string", "description": "Dateiname der Angemeldeten im Import-Ordner"},
                "abgemeldet": {"type": "string", "description": "Dateiname der Abgemeldeten"},
                "bereinigt": {"type": "string", "description": "Dateiname der Bereinigten"},
                "zeitzone": {"type": "string", "description": "Zeitzone der Zeitangaben, z. B. Europe/Berlin (Standard UTC)"},
                "ohne_bestaetigung": {"type": "string", "enum": ["uebernehmen", "ueberspringen"],
                                      "description": "Angemeldete ohne Bestätigungszeit (Standard uebernehmen)"},
                "ausfuehren_code": {"type": "string", "description": "Code aus dem Probelauf; nur dann wird gespeichert"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }
    ])
}

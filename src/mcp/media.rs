//! MCP tools for „Medien“ (docs/konzept/media.md). Same rules as the administration (`crate::media`);
//! `foto_uebernehmen` stays as the older name of `media_upload`.

use super::{Ergebnis, Server, nummer, text, tool_scope};
use crate::media::{MAX_ALT_TEXT, Medium, Refusal};
use crate::rechte::Zugriff;
use chrono::Utc;
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string", "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let id = json!({"type": "integer", "description": "Nummer des Bildes (aus media_list)"});
    let link = json!({"type": "string", "description": "Download-Link des Bildes, z. B. des Anhangs im Chat"});
    let alt = json!({"type": "string", "maxLength": MAX_ALT_TEXT, "description": "Ein Satz, was auf dem Bild zu sehen ist; das lesen Menschen, deren Mail-Programm keine Bilder zeigt"});
    let confirm = json!({"type": "boolean", "description": "Erst nach Rückfrage bei der Person, wenn das Werkzeug es verlangt"});
    let tool = |name: &str,
                title: &str,
                description: &str,
                properties: Value,
                required: Value,
                read: bool,
                destructive: bool| {
        let mut properties = properties;
        properties["newsletter"] = newsletter.clone();
        json!({"name": name, "title": title, "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required},
            "annotations": {"readOnlyHint": read, "destructiveHint": destructive,
                            "openWorldHint": name == "media_upload" || name == "media_replace"}})
    };
    vec![
        tool(
            "media_list",
            "Medien auflisten",
            "Alle Bilder des Newsletters aus „Medien“ mit Link und Beschreibung, dazu der belegte Speicher.",
            json!({}),
            json!([]),
            true,
            false,
        ),
        tool(
            "media_get",
            "Ein Bild ansehen",
            "Ein Bild mit Link, Beschreibung, früherer Fassung und den Newslettern, die es zeigen.",
            json!({"id": id}),
            json!(["id"]),
            true,
            false,
        ),
        tool(
            "media_upload",
            "Bild in „Medien“ ablegen",
            "Lädt ein Bild über seinen Download-Link (z. B. ein Foto aus dem Chat), dreht und verkleinert es, \
             entfernt Aufnahmeort und Gerätedaten und liefert den festen Link und ein fertiges <img> (html) für \
             entwurf_speichern. Verschickt nichts.",
            json!({"link": link, "alt_text": alt}),
            json!(["link"]),
            false,
            false,
        ),
        tool(
            "media_update",
            "Bildbeschreibung ändern",
            "Ändert die Beschreibung eines Bildes. Schon geschriebene Newsletter behalten ihren Text.",
            json!({"id": id, "alt_text": alt}),
            json!(["id", "alt_text"]),
            false,
            false,
        ),
        tool(
            "media_replace",
            "Bild ersetzen",
            "Legt eine neue Datei unter denselben Link. Steckt das Bild in einer verschickten Mail, ist confirm \
             nötig, denn dort erscheint dann die neue Datei. Die bisherige Fassung bleibt 30 Tage.",
            json!({"id": id, "link": link, "confirm": confirm}),
            json!(["id", "link"]),
            false,
            true,
        ),
        tool(
            "media_restore_previous",
            "Frühere Fassung zurückholen",
            "Tauscht die Datei wieder gegen die frühere Fassung (bis 30 Tage nach dem Ersetzen).",
            json!({"id": id}),
            json!(["id"]),
            false,
            false,
        ),
        tool(
            "media_delete",
            "Bild löschen",
            "Löscht ein Bild samt Link. Zeigt ein Newsletter es, ist confirm nötig, denn dort fehlt es dann.",
            json!({"id": id, "confirm": confirm}),
            json!(["id"]),
            false,
            true,
        ),
    ]
}

fn refusal(r: Refusal, tool: &str) -> String {
    match r {
        Refusal::NotFound => {
            "Dieses Bild gibt es nicht (mehr). media_list zeigt die vorhandenen.".into()
        }
        Refusal::Invalid(t) => t,
        Refusal::Confirm(uses) if tool == "media_delete" => format!(
            "Dieses Bild wird verwendet in: {}. Nach dem Löschen fehlt es dort. Frag die Person und ruf \
             media_delete dann mit confirm: true auf.",
            uses.names(false)
        ),
        Refusal::Confirm(uses) => format!(
            "Dieses Bild steckt in verschickten Mails: {}. Die neue Datei erscheint auch dort. Frag die Person \
             und ruf {tool} dann mit confirm: true auf.",
            uses.names(true)
        ),
        Refusal::Locked => crate::media::LOCKED_MESSAGE.into(),
        Refusal::Database(e) => e.to_string(),
    }
}

fn line(m: &Value) -> String {
    let description = match m["alt_text"].as_str().unwrap_or_default() {
        "" => "Beschreibung fehlt".to_string(),
        t => format!("„{t}“"),
    };
    format!(
        "{}: {} ({} × {}, {} KB), {description}, {}",
        m["id"],
        m["filename"].as_str().unwrap_or_default(),
        m["width"],
        m["height"],
        (m["bytes"].as_u64().unwrap_or_default()).div_ceil(1000),
        m["link"].as_str().unwrap_or_default()
    )
}

impl Server {
    /// The medium as returned to the assistant: `url` and `html` are for drafts (the system address is replaced by
    /// the customer's when sending), `link` is the public link to copy.
    async fn medium_data(&self, m: &Medium) -> Result<Value, String> {
        let basis = self
            .store
            .kunde()
            .await
            .map_err(|e| e.to_string())?
            .basis(&self.settings.public_url);
        let mut v = m.describe(&self.settings.public_url, &basis);
        let url = crate::media::link(&self.settings.public_url, &m.token, &m.filename);
        v["html"] = json!(crate::media::html(&url, &m.alt_text, m.width, m.height));
        v["url"] = json!(url);
        v.as_object_mut().map(|o| o.remove("preview"));
        Ok(v)
    }

    /// Loads the file behind an allowed download link.
    async fn downloaded(&self, a: &Value) -> Result<(String, Vec<u8>), String> {
        let sources = self.installation.foto_quellen();
        if sources.is_empty() {
            return Err("Fotos aus dem Chat zu übernehmen ist nicht eingerichtet. Bitte die Person, das Bild \
                        in der Verwaltung unter „Medien“ hochzuladen."
                .into());
        }
        let link = text(a, "link")?;
        let data = crate::media::download(link, &sources).await?;
        let name = url::Url::parse(link.trim())
            .ok()
            .and_then(|u| u.path_segments()?.next_back().map(str::to_string))
            .unwrap_or_default();
        Ok((name, data))
    }

    async fn upload(
        &self,
        a: &Value,
        description: &str,
        user: Option<u64>,
    ) -> Result<Medium, String> {
        let (name, data) = self.downloaded(a).await?;
        let m = self
            .store
            .add_medium(&name, data, description, Utc::now())
            .await
            .map_err(|r| refusal(r, "media_upload"))?;
        self.protokoll(user, "media.upload", ("media", m.id), &m.filename)
            .await;
        Ok(m)
    }

    pub(super) async fn media_upload(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let description = a["alt_text"].as_str().unwrap_or_default();
        let m = self.upload(a, description, user).await?;
        let data = self.medium_data(&m).await?;
        let ask = if m.alt_text.is_empty() {
            " Bitte die Person um eine Beschreibung in einem Satz und trag sie mit media_update ein, bevor du das \
             Bild in einen Newsletter setzt."
        } else {
            ""
        };
        Ok((
            format!(
                "Bild abgelegt: {}.{ask} Für den Newsletter dieses html in den HTML-Teil setzen, mit \
                 entwurf_speichern speichern und eine neue Test-Mail schicken: {}",
                line(&data),
                data["html"].as_str().unwrap_or_default()
            ),
            data,
        ))
    }

    /// The older tool: the description is required.
    pub(super) async fn foto(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        if self.installation.foto_quellen().is_empty() {
            return Err("Fotos aus dem Chat zu übernehmen ist nicht eingerichtet. Bitte die Person um einen \
                        Link auf ein öffentlich erreichbares Bild oder lass das Foto weg."
                .into());
        }
        text(a, "link")?;
        let description = a["beschreibung"].as_str().unwrap_or_default().trim();
        if description.is_empty() || description.chars().count() > MAX_ALT_TEXT {
            return Err(format!(
                "beschreibung fehlt oder ist zu lang: In einem Satz (höchstens {MAX_ALT_TEXT} Zeichen), was auf \
                 dem Foto zu sehen ist; das lesen Menschen, deren Mail-Programm keine Bilder zeigt."
            ));
        }
        let m = self.upload(a, description, user).await?;
        let data = self.medium_data(&m).await?;
        let html = data["html"].as_str().unwrap_or_default();
        Ok((
            format!(
                "Foto übernommen ({} × {} Pixel, ohne Aufnahmeort und Gerätedaten). Setz dieses html an die \
                 passende Stelle im HTML-Teil und speichere mit entwurf_speichern; danach eine neue Test-Mail: \
                 {html}",
                m.width, m.height
            ),
            json!({"url": data["url"], "html": html, "breite": m.width, "hoehe": m.height, "id": m.id}),
        ))
    }

    pub(super) async fn media_list(&self) -> Ergebnis {
        let list = self.store.media().await.map_err(|e| e.to_string())?;
        let used = self.store.media_bytes().await.map_err(|e| e.to_string())?;
        let fetches = self
            .store
            .media_fetch_totals()
            .await
            .map_err(|e| e.to_string())?;
        let mut data = vec![];
        for m in &list {
            let mut v = self.medium_data(m).await?;
            v.as_object_mut().map(|o| o.remove("html"));
            v["fetches_total"] = json!(fetches.get(&m.id).copied().unwrap_or(0));
            data.push(v);
        }
        let mut lines: Vec<String> = data.iter().map(line).collect();
        if lines.is_empty() {
            lines.push("Noch keine Bilder.".into());
        }
        lines.push(format!("Belegt: {} KB.", used.div_euclid(1000)));
        Ok((lines.join("\n"), json!({"media": data, "used_bytes": used})))
    }

    async fn with_uses(&self, m: &Medium, z: &Zugriff) -> Result<(String, Value), String> {
        let uses = self
            .store
            .media_uses(&m.token, &z.umfang("versand.lesen"))
            .await
            .map_err(|e| e.to_string())?;
        let mut data = self.medium_data(m).await?;
        let used = if uses.is_empty() {
            "In keinem Newsletter.".to_string()
        } else {
            format!("Verwendet in: {}.", uses.names(false))
        };
        data["used_in"] = json!(uses.used_in);
        data["hidden"] = json!(uses.hidden);
        let fetches = self
            .store
            .media_fetches(m.id)
            .await
            .map_err(|e| e.to_string())?;
        let fetched = match (fetches.total, fetches.last_at) {
            (0, _) | (_, None) => "Noch nie abgerufen.".to_string(),
            (n, Some(at)) => format!(
                "{n} {}, zuletzt {}.",
                if n == 1 { "Abruf" } else { "Abrufe" },
                at.with_timezone(&chrono_tz::Europe::Berlin)
                    .format("%d.%m.%Y")
            ),
        };
        data["fetches"] = fetches.json();
        Ok((format!("{} {used} {fetched}", line(&data)), data))
    }

    fn id_of(a: &Value) -> Result<u64, String> {
        nummer(a, "id")
    }

    pub(super) async fn media_get(&self, a: &Value, z: &Zugriff) -> Ergebnis {
        let m = self
            .store
            .medium(Self::id_of(a)?)
            .await
            .map_err(|r| refusal(r, "media_get"))?;
        self.with_uses(&m, z).await
    }

    pub(super) async fn media_update(&self, a: &Value, z: &Zugriff, user: Option<u64>) -> Ergebnis {
        let description = a["alt_text"].as_str().ok_or("alt_text fehlt")?;
        let m = self
            .store
            .describe_medium(Self::id_of(a)?, description)
            .await
            .map_err(|r| refusal(r, "media_update"))?;
        self.protokoll(user, "media.alt_text", ("media", m.id), &m.filename)
            .await;
        self.with_uses(&m, z).await
    }

    pub(super) async fn media_replace(
        &self,
        a: &Value,
        z: &Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = Self::id_of(a)?;
        // Refuse before loading anything from elsewhere.
        self.store
            .medium(id)
            .await
            .map_err(|r| refusal(r, "media_replace"))?;
        let (_, data) = self.downloaded(a).await?;
        let confirm = a["confirm"].as_bool().unwrap_or(false);
        let m = self
            .store
            .replace_medium(
                id,
                data,
                confirm,
                &tool_scope(z, "media_replace"),
                Utc::now(),
            )
            .await
            .map_err(|r| refusal(r, "media_replace"))?;
        self.protokoll(user, "media.replace", ("media", m.id), &m.filename)
            .await;
        let (line, data) = self.with_uses(&m, z).await?;
        Ok((
            format!(
                "Ersetzt, der Link bleibt gleich. Entwürfe mit diesem Bild brauchen eine neue Test-Mail. Die \
                 bisherige Fassung bleibt 30 Tage (media_restore_previous). {line}"
            ),
            data,
        ))
    }

    pub(super) async fn media_restore(
        &self,
        a: &Value,
        z: &Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        let m = self
            .store
            .restore_medium(
                Self::id_of(a)?,
                &tool_scope(z, "media_restore_previous"),
                Utc::now(),
            )
            .await
            .map_err(|r| refusal(r, "media_restore_previous"))?;
        self.protokoll(user, "media.restore", ("media", m.id), &m.filename)
            .await;
        let (line, data) = self.with_uses(&m, z).await?;
        Ok((format!("Frühere Fassung ist wieder da. {line}"), data))
    }

    pub(super) async fn media_delete(&self, a: &Value, z: &Zugriff, user: Option<u64>) -> Ergebnis {
        let confirm = a["confirm"].as_bool().unwrap_or(false);
        let m = self
            .store
            .delete_medium(Self::id_of(a)?, confirm, &tool_scope(z, "media_delete"))
            .await
            .map_err(|r| refusal(r, "media_delete"))?;
        self.protokoll(user, "media.delete", ("media", m.id), &m.filename)
            .await;
        Ok((
            format!("„{}“ ist gelöscht.", m.filename),
            json!({"id": m.id}),
        ))
    }
}

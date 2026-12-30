//! Tools for the HTML of the sign-up forms (card 656D40E8): the same steps as in the administration, through
//! `form_templates`. Changing needs the chat right and `forms.edit_html`; what reaches the websites only with
//! `confirm`, after the person agreed.

use super::tags::umfang;
use super::{Ergebnis, Server, text};
use crate::benutzer::EDIT_FORM_HTML;
use crate::form_templates::{Error, PreviewState, Templates, sentences};
use crate::permissions::Access;
use serde_json::{Value, json};

impl Server {
    fn form_templates(&self) -> Templates<'_> {
        Templates { store: &self.store }
    }

    /// The form from `way`; without it the newsletter's template.
    async fn form_target(&self, a: &Value) -> Result<Option<u64>, String> {
        match a["way"].as_str().map(str::trim).filter(|w| !w.is_empty()) {
            None => Ok(None),
            Some(w) => self
                .store
                .way_find(w)
                .await
                .map(|w| Some(w.id))
                .map_err(|_| "Dieses Formular gibt es nicht (siehe optin_ways).".to_string()),
        }
    }

    /// Who works through the assistant, as the versions and drafts name them.
    async fn form_editor(&self, user: Option<u64>) -> String {
        let name: Option<String> = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
            .bind(user)
            .fetch_optional(self.store.pool())
            .await
            .unwrap_or_default();
        name.map_or("Assistent".into(), |n| format!("{n} (Assistent)"))
    }

    async fn form_log(&self, user: Option<u64>, action: &str, form: Option<u64>) {
        let object = match form {
            Some(id) => ("form", id),
            None => ("mandant", self.store.mandant()),
        };
        self.protokoll(user, action, object, "").await;
    }

    pub(super) async fn form_template(&self, a: &Value, z: &Access) -> Ergebnis {
        umfang(z, "assistent.lesen", "kontakte.lesen")?;
        let form = self.form_target(a).await?;
        let mut v = self.form_templates().read(form).await.map_err(say)?;
        let html = v["html"].as_str().unwrap_or_default().to_string();
        let preview = self
            .form_templates()
            // Without the styles of the website: they are foreign text, and an assistant reads this.
            .preview(form, &html, PreviewState::Empty, None)
            .await
            .map_err(say)?;
        v["preview_html"] = json!(preview.document);
        Ok((describe(&v), v))
    }

    pub(super) async fn form_template_save(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        let form = self.form_target(a).await?;
        let started = self
            .form_templates()
            .save_draft(
                form,
                text(a, "html")?,
                a["revision"].as_str(),
                &self.form_editor(user).await,
                chrono::Utc::now(),
            )
            .await
            .map_err(say)?;
        if started {
            self.form_log(user, "form_template.draft", form).await;
        }
        let v = self.form_templates().read(form).await.map_err(say)?;
        Ok((
            format!(
                "Als Entwurf gespeichert; die Website bleibt, wie sie ist. {}",
                describe(&v)
            ),
            v,
        ))
    }

    pub(super) async fn form_template_discard(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        let form = self.form_target(a).await?;
        self.form_templates()
            .discard_draft(form, a["revision"].as_str())
            .await
            .map_err(say)?;
        self.form_log(user, "form_template.discard", form).await;
        let v = self.form_templates().read(form).await.map_err(say)?;
        Ok(("Entwurf verworfen.".into(), v))
    }

    pub(super) async fn form_template_publish(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        let form = self.form_target(a).await?;
        if a["confirm"] != true {
            let v = self.form_templates().read(form).await.map_err(say)?;
            return Err(format!(
                "Noch nichts veröffentlicht. {} Zeigen Sie der Person, was sich ändert, und wiederholen Sie den \
                 Aufruf erst nach ihrer Zustimmung mit confirm=true und revision=\"{}\".",
                describe(&v),
                v["revision"].as_str().unwrap_or_default()
            ));
        }
        self.form_templates()
            .publish(
                form,
                agreed(a)?,
                &self.form_editor(user).await,
                chrono::Utc::now(),
            )
            .await
            .map_err(say)?;
        self.form_log(user, "form_template.publish", form).await;
        let v = self.form_templates().read(form).await.map_err(say)?;
        Ok((format!("Veröffentlicht. {}", effects(&v)), v))
    }

    pub(super) async fn form_template_restore(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        let form = self.form_target(a).await?;
        let version = a["version"]
            .as_u64()
            .ok_or("version fehlt (siehe form_template, versions)")?;
        self.form_templates()
            .restore(
                form,
                version,
                a["revision"].as_str(),
                &self.form_editor(user).await,
                chrono::Utc::now(),
            )
            .await
            .map_err(say)?;
        self.form_log(user, "form_template.restore", form).await;
        let v = self.form_templates().read(form).await.map_err(say)?;
        Ok((
            "Die frühere Version ist jetzt der Entwurf. Auf der Website gilt sie erst nach form_template_publish."
                .into(),
            v,
        ))
    }

    pub(super) async fn form_template_use_newsletter(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        text(a, "way")?;
        let form = self
            .form_target(a)
            .await?
            .ok_or("way fehlt (Name des Formulars, siehe optin_ways)")?;
        if a["confirm"] != true {
            let v = self.form_templates().read(Some(form)).await.map_err(say)?;
            return Err(format!(
                "Danach zeigt das Formular auf der Website sofort wieder die Vorlage des Newsletters; das eigene HTML \
                 bleibt gespeichert. Erst nach Zustimmung der Person mit confirm=true und revision=\"{}\" wiederholen.",
                v["revision"].as_str().unwrap_or_default()
            ));
        }
        self.form_templates()
            .use_newsletter_template(form, agreed(a)?)
            .await
            .map_err(say)?;
        self.form_log(user, "form_template.use_newsletter", Some(form))
            .await;
        let v = self.form_templates().read(Some(form)).await.map_err(say)?;
        Ok((
            "Das Formular nutzt wieder die Vorlage des Newsletters.".into(),
            v,
        ))
    }

    /// Only the test hook of the E2E build knows websites of this machine.
    fn local_websites(&self) -> bool {
        matches!(
            self.installation.link_check_target(),
            crate::link_address::CheckTarget::Local(_)
        )
    }

    pub(super) async fn form_template_preview_link(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", "kontakte.lesen")?;
        let form = self.form_target(a).await?;
        let shown = self.form_target(&json!({"way": a["form"]})).await?;
        let wanted = crate::form_templates::Wanted {
            shown,
            page: a["url"].as_str(),
            local: self.local_websites(),
            user,
            remember: z.allows(EDIT_FORM_HTML, self.store.mandant()),
        };
        let link = self
            .form_templates()
            .preview_link(form, wanted, chrono::Utc::now())
            .await
            .map_err(say)?;
        let object = match form {
            Some(id) => ("form", id),
            None => ("mandant", self.store.mandant()),
        };
        self.protokoll(user, "form_template.link", object, &link.about)
            .await;
        Ok((
            format!(
                "Der Link zeigt den Entwurf nur dem, der ihn öffnet, und gilt 1 Stunde. Besucher sehen weiter die \
                 veröffentlichte Fassung.\n{}",
                link.url
            ),
            json!(link),
        ))
    }

    pub(super) async fn form_template_look(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", EDIT_FORM_HTML)?;
        let now = chrono::Utc::now();
        if !self.installation.may_load_look(user, now) {
            return Err(crate::form_look::TOO_OFTEN.into());
        }
        let v = self
            .form_templates()
            .load_look(text(a, "url")?, self.local_websites(), now)
            .await
            .map_err(say)?;
        let host = v["host"].as_str().unwrap_or_default();
        self.protokoll(
            user,
            "form_template.look",
            ("mandant", self.store.mandant()),
            host,
        )
        .await;
        let missing: Vec<&str> = v["missing"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let missing = if missing.is_empty() {
            String::new()
        } else {
            format!(" In der Vorschau fehlt: {}.", missing.join(", "))
        };
        Ok((
            format!("Die Vorschau zeigt Formulare jetzt mit dem Aussehen von {host}.{missing}"),
            v,
        ))
    }
}

/// The state the person agreed to: what somebody else changed since then is not published.
fn agreed(a: &Value) -> Result<&str, String> {
    a["revision"].as_str().ok_or_else(|| {
        "revision fehlt: Rufen Sie das Werkzeug zuerst ohne confirm auf und nennen Sie die revision aus der Antwort."
            .into()
    })
}

fn say(e: Error) -> String {
    e.to_string()
}

fn describe(v: &Value) -> String {
    let what = match v["form"]["name"].as_str() {
        Some(name) if v["own_in_use"] == true => format!("Eigenes HTML des Formulars „{name}“"),
        Some(name) => format!("Formular „{name}“ (nutzt die Vorlage des Newsletters)"),
        None => "HTML-Vorlage für alle Formulare des Newsletters".into(),
    };
    let state = if v["has_draft"] == true {
        "mit Entwurf, der noch nicht auf der Website gilt"
    } else {
        "ohne Entwurf"
    };
    let problems: Vec<crate::form_html::Problem> = v["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| crate::form_html::Problem {
            line: p["line"].as_u64().and_then(|n| usize::try_from(n).ok()),
            text: p["text"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    let problems = if problems.is_empty() {
        String::new()
    } else {
        format!(" Nicht veröffentlichbar: {}", sentences(&problems))
    };
    format!("{what}, {state}.{problems} {}", effects(v))
}

/// Which forms change with the template, and which do not.
fn effects(v: &Value) -> String {
    if !v["form"].is_null() {
        return match v["form"]["effect"].as_str() {
            Some("on_website") => "Die Felder dieses Formulars stehen auf der Website; das HTML gilt dort erst, wenn es auf \
                 field_source system steht und der neue Code eingesetzt ist (optin_way_save)."
                .into(),
            _ => "Auf der Website gilt das Veröffentlichte sofort, sobald der neue Code dort steht.".into(),
        };
    }
    let names = |effect: &str| -> Vec<String> {
        v["forms"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f["effect"] == effect)
            .map(|f| format!("„{}“", f["name"].as_str().unwrap_or_default()))
            .collect()
    };
    let part = |effect: &str, label: &str| {
        let n = names(effect);
        (!n.is_empty()).then(|| format!("{label}: {}.", n.join(", ")))
    };
    [
        part("changes", "Beim Veröffentlichen ändern sich sofort"),
        part("not_embedded", "Neuer Code noch nicht auf der Website"),
        part(
            "on_website",
            "Alter Code auf der Website, bleibt wie er ist",
        ),
        part("own_template", "Eigene Vorlage, bleibt wie sie ist"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

pub(super) fn tools() -> Vec<Value> {
    let way = json!({"type": "string", "description": "Name oder Nummer eines Formulars (siehe optin_ways); ohne Angabe die Vorlage des Newsletters"});
    let revision = json!({"type": "string", "description": "revision aus form_template; hat inzwischen jemand anderes geändert, wird nichts überschrieben. Nötig zusammen mit confirm=true"});
    let confirm =
        json!({"type": "boolean", "description": "Erst nach Zustimmung der Person: true"});
    let read = json!({"readOnlyHint": true, "openWorldHint": false});
    let change = |destructive: bool| json!({"readOnlyHint": false, "destructiveHint": destructive, "idempotentHint": true, "openWorldHint": false});
    let mut tools = vec![
        json!({"name": "form_template", "title": "Formular-HTML lesen",
            "description": "Die HTML-Vorlage der Anmeldeformulare eines Newsletters oder das eigene HTML eines Formulars: \
                            Entwurf oder gültige Fassung, was am Veröffentlichen hindert, welche Formulare sich ändern, \
                            frühere Versionen und die Vorschau (preview_html).",
            "inputSchema": {"type": "object", "properties": {"way": way}},
            "annotations": read}),
        json!({"name": "form_template_save", "title": "Formular-HTML als Entwurf speichern",
            "description": "Speichert HTML als Entwurf; auf der Website gilt es erst nach form_template_publish. Nur der Inhalt \
                            des Formulars, ohne <form>. Nötig: <input type=\"email\" name=\"email\">, \
                            <label><input type=\"checkbox\" name=\"consent\"> {{consent_text}}</label>, ein <button>, \
                            eine leere Meldezeile mit class=\"nl-status\" und, wenn eine Datenschutz-Adresse eingetragen \
                            ist, <a href=\"{{privacy_url}}\">. Weitere Platzhalter: {{heading}}, {{button_label}}. \
                            Class-Namen sind frei, sie gestaltet das CSS der Website; style nur für Farben, Schrift, Abstände, \
                            Rahmen, Breite und Anordnung. Ein leeres <div class=\"nl-check\"> legt fest, wo die \
                            Sicherheitsprüfung steht (sonst vor dem Knopf). Nicht erlaubt: Skripte, <style>, Ereignisse \
                            (on…), id, Bilder, eingebettete Seiten, eigene Ziele.",
            "inputSchema": {"type": "object", "properties": {"way": way, "html": {"type": "string", "description": "Das HTML (höchstens 20.000 Zeichen)"}, "revision": revision}, "required": ["html"]},
            "annotations": change(false)}),
        json!({"name": "form_template_discard", "title": "Entwurf des Formular-HTML verwerfen",
            "description": "Löscht den Entwurf; die veröffentlichte Fassung bleibt.",
            "inputSchema": {"type": "object", "properties": {"way": way, "revision": revision}},
            "annotations": change(true)}),
        json!({"name": "form_template_publish", "title": "Formular-HTML veröffentlichen",
            "description": "Der Entwurf gilt danach sofort auf den Websites mit dem neuen Code (field_source system). Ohne \
                            confirm=true nur die Rückfrage, welche Formulare sich ändern. Mit way bekommt das Formular \
                            sein eigenes HTML.",
            "inputSchema": {"type": "object", "properties": {"way": way, "confirm": confirm, "revision": revision}},
            "annotations": change(false)}),
        json!({"name": "form_template_restore", "title": "Frühere Version des Formular-HTML holen",
            "description": "Macht eine frühere Version (form_template, versions) zum Entwurf. Veröffentlicht wird sie erst mit \
                            form_template_publish.",
            "inputSchema": {"type": "object", "properties": {"way": way, "version": {"type": "integer", "description": "id der Version"}, "revision": revision}, "required": ["version"]},
            "annotations": change(false)}),
        json!({"name": "form_template_use_newsletter", "title": "Formular nutzt wieder die Vorlage",
            "description": "Das Formular nutzt wieder die Vorlage des Newsletters, auf der Website sofort. Sein eigenes HTML \
                            bleibt gespeichert. Ohne confirm=true nur die Rückfrage.",
            "inputSchema": {"type": "object", "properties": {"way": way, "confirm": confirm, "revision": revision}, "required": ["way"]},
            "annotations": change(false)}),
        json!({"name": "form_template_look", "title": "Aussehen der Website für die Vorschau laden",
            "description": "Liest das CSS einer Seite der Website, damit die Vorschau der Formulare aussieht wie dort. Nur \
                            Websites, die für den Newsletter eingetragen sind (signup_protection_save, form_hosts).",
            "inputSchema": {"type": "object", "properties": {"url": {"type": "string", "description": "Adresse der Seite, z. B. https://www.ihre-praxis.de/newsletter"}}, "required": ["url"]},
            "annotations": change(false)}),
    ];
    tools.push(json!({"name": "form_template_preview_link", "title": "Entwurf auf der echten Seite ansehen",
        "description": "Gibt einen Link auf eine Seite der Website, der den Entwurf nur dem zeigt, der ihn öffnet, und 1 Stunde \
                        gilt. Besucher sehen weiter die veröffentlichte Fassung; das Formular verschickt in der Vorschau nichts. \
                        Geht nur, wo der neue Code (field_source system) schon auf der Website steht. Mit way der Entwurf \
                        des eigenen HTML, sonst der Entwurf der Vorlage in dem Formular aus form.",
        "inputSchema": {"type": "object", "properties": {
            "way": way,
            "form": {"type": "string", "description": "Ohne way: Name oder Nummer des Formulars, in dem die Vorlage zu sehen sein soll"},
            "url": {"type": "string", "description": "Adresse der Seite mit dem Formular, z. B. https://www.ihre-praxis.de/newsletter; ohne Angabe die vom letzten Mal"}}},
        "annotations": change(false)}));
    for tool in &mut tools {
        tool["inputSchema"]["properties"]["newsletter"] = json!({"type": "string",
            "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    }
    tools
}

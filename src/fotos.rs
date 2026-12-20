//! Fotos aus dem Chat (Stufe 2): Der Assistent gibt den Download-Link eines Chat-Anhangs weiter; das
//! Programm lädt das Foto nur von eingetragenen Quellen (`NEWSLETTER_FOTO_QUELLEN`), dreht es nach der
//! Exif-Angabe richtig, verkleinert es auf Mailbreite, speichert es als JPEG ohne Exif-Daten (kein Ort,
//! kein Gerät) in der Datenbank und liefert es öffentlich unter `/fotos/<zufall>.jpg` aus.
//! Nicht verwendete Fotos werden nach [`frist`] gelöscht; Fotos in Newslettern bleiben, weil Mail-Programme
//! sie auch Wochen später noch beim Öffnen laden.

use crate::store::Store;
use chrono::{DateTime, Utc};
use std::time::Duration;

/// Höchstgröße des geladenen Originals (Handyfotos haben meist 2–8 MB).
pub const MAX_LADEN: usize = 15 * 1024 * 1024;
/// Breite im Newsletter: 600 Pixel, doppelt für scharfe Anzeige auf hochauflösenden Bildschirmen.
pub const BREITE: u32 = 1200;
/// Größte angenommene Kantenlänge des Originals (Schutz vor Bildern, die beim Entpacken riesig werden).
const MAX_KANTE: u32 = 12_000;
const QUALITAET: u8 = 82;
const ZEITLIMIT: Duration = Duration::from_secs(20);
pub const MAX_BESCHREIBUNG: usize = 300;

/// Löschfrist für Fotos, die in keinem Newsletter vorkommen.
pub fn frist() -> chrono::Duration {
    chrono::Duration::days(7)
}

/// Liest die erlaubten Quellen (Ursprünge wie `https://chat.example.test`, durch Komma getrennt).
pub fn quellen(liste: &str) -> Result<Vec<String>, String> {
    liste
        .split(',')
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| {
            let u = url::Url::parse(q).map_err(|e| format!("NEWSLETTER_FOTO_QUELLEN: {q}: {e}"))?;
            if !matches!(u.scheme(), "https" | "http") || u.host().is_none() {
                return Err(format!(
                    "NEWSLETTER_FOTO_QUELLEN: {q} ist keine Web-Adresse"
                ));
            }
            Ok(u.origin().ascii_serialization())
        })
        .collect()
}

/// Ein fertiges Foto.
pub struct Foto {
    pub jpeg: Vec<u8>,
    pub breite: u32,
    pub hoehe: u32,
}

/// Lädt das Foto hinter `link`, nur von einer eingetragenen Quelle und ohne Umleitungen.
pub async fn laden(link: &str, quellen: &[String]) -> Result<Vec<u8>, String> {
    let nicht_erlaubt = || {
        format!(
            "Fotos lassen sich nur aus dem Chat übernehmen (Links von {}). Für ein anderes Bild bitte die \
             Person, es im Chat zu schicken.",
            quellen.join(", ")
        )
    };
    let u = url::Url::parse(link.trim()).map_err(|_| nicht_erlaubt())?;
    if !u.username().is_empty() || !quellen.contains(&u.origin().ascii_serialization()) {
        return Err(nicht_erlaubt());
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(ZEITLIMIT)
        .build()
        .map_err(|e| e.to_string())?;
    let nicht_laden = |grund: String| {
        format!(
            "Das Foto ließ sich nicht laden ({grund}). Bitte die Person, es noch einmal im Chat zu schicken."
        )
    };
    let mut r = client
        .get(u)
        .send()
        .await
        .map_err(|e| nicht_laden(format!("keine Verbindung: {e}")))?;
    let status = r.status();
    if status == reqwest::StatusCode::NOT_FOUND
        || status == reqwest::StatusCode::GONE
        || status == reqwest::StatusCode::FORBIDDEN
    {
        return Err(
            "Der Link zum Foto ist abgelaufen oder ungültig. Hol dir aus dem Chat einen neuen Link zum \
             Anhang und versuch es noch einmal."
                .into(),
        );
    }
    if !status.is_success() {
        return Err(nicht_laden(format!("Antwort {}", status.as_u16())));
    }
    let zu_gross = || {
        format!(
            "Das Foto ist größer als {} MB. Bitte die Person um eine kleinere Fassung.",
            MAX_LADEN / 1024 / 1024
        )
    };
    if r.content_length().is_some_and(|n| n as usize > MAX_LADEN) {
        return Err(zu_gross());
    }
    let mut daten = Vec::new();
    while let Some(teil) = r
        .chunk()
        .await
        .map_err(|e| nicht_laden(format!("abgebrochen: {e}")))?
    {
        if daten.len() + teil.len() > MAX_LADEN {
            return Err(zu_gross());
        }
        daten.extend_from_slice(&teil);
    }
    Ok(daten)
}

/// Dreht nach Exif, verkleinert auf [`BREITE`] und speichert als JPEG ohne Metadaten.
pub fn verarbeiten(daten: &[u8]) -> Result<Foto, String> {
    use image::{ImageDecoder, ImageReader};
    let kein_foto = || {
        "Das ist kein Foto im Format JPEG, PNG oder WebP. Fotos vom iPhone (HEIC) bitte als JPEG \
         schicken lassen (Einstellung „Kompatibel“ oder Bildschirmfoto)."
            .to_string()
    };
    let mut leser = ImageReader::new(std::io::Cursor::new(daten))
        .with_guessed_format()
        .map_err(|_| kein_foto())?;
    if !matches!(
        leser.format(),
        Some(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
    ) {
        return Err(kein_foto());
    }
    let mut grenzen = image::Limits::default();
    grenzen.max_image_width = Some(MAX_KANTE);
    grenzen.max_image_height = Some(MAX_KANTE);
    leser.limits(grenzen);
    let mut dekoder = leser.into_decoder().map_err(|_| kein_foto())?;
    // Ohne lesbare Exif-Angabe bleibt das Bild, wie es ist.
    let lage = dekoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut bild = image::DynamicImage::from_decoder(dekoder).map_err(|_| kein_foto())?;
    bild.apply_orientation(lage);
    if bild.width() > BREITE {
        bild = bild.resize(BREITE, u32::MAX, image::imageops::FilterType::Lanczos3);
    }
    let rgb = bild.to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, QUALITAET)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok(Foto {
        jpeg,
        breite: rgb.width(),
        hoehe: rgb.height(),
    })
}

/// Photos in a newsletter point to the customer's own address when it has one (the system address must not appear in
/// mails to readers). `basis` is [`crate::mandanten::Mandant::basis`]; on the system address nothing changes.
pub fn to_customer_address(
    c: &crate::versand::Campaign,
    public_url: &str,
    basis: &str,
) -> crate::versand::Campaign {
    let mut c = c.clone();
    c.body_text = rewrite_photo_links(&c.body_text, public_url, basis, false);
    c.body_html = c
        .body_html
        .map(|h| rewrite_photo_links(&h, public_url, basis, true));
    c
}

/// Rewrites `<system>/fotos/<token>.jpg` for the customer's address: the same path on an own subdomain, or
/// `<page>?action=photo&id=<token>` on a page of the customer's website (way A, the page serves the photo).
pub(crate) fn rewrite_photo_links(text: &str, public_url: &str, basis: &str, html: bool) -> String {
    if basis.starts_with(public_url) {
        return text.to_string();
    }
    let from = format!("{}/fotos/", public_url.trim_end_matches('/'));
    if !crate::links::is_website_page(basis) {
        return text.replace(&from, &format!("{}/fotos/", basis.trim_end_matches('/')));
    }
    let amp = if html { "&amp;" } else { "&" };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(&from) {
        out.push_str(&rest[..i]);
        let after = &rest[i + from.len()..];
        let token_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(after.len());
        match after[token_len..].starts_with(".jpg") {
            true => {
                out.push_str(&format!(
                    "{basis}?action=photo{amp}id={}",
                    &after[..token_len]
                ));
                rest = &after[token_len + 4..];
            }
            false => {
                out.push_str(&from);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Öffentlicher Link eines gespeicherten Fotos.
pub fn link(public_url: &str, token: &str) -> String {
    format!("{}/fotos/{token}.jpg", public_url.trim_end_matches('/'))
}

/// What every way of saving a draft says when [`images_allowed`] refuses it.
pub const IMAGE_RULE_MESSAGE: &str = "Ein Bild wird so nicht bei allen ankommen: Jedes Bild braucht eine Adresse, \
     die mit https:// beginnt, zum Beispiel aus der Mediathek Ihrer Website. Eingefügte Bilddaten und \
     http://-Adressen gehen nicht.";

/// The image rule for newsletter HTML, used by every way to save a draft: only `https://` links or own photos.
/// Embedded (`data:`), local and unencrypted images are not shown reliably by mail programs.
pub fn images_allowed(html: &str, public_url: &str) -> bool {
    let own = link(public_url, "").to_ascii_lowercase();
    let own = own.trim_end_matches(".jpg");
    let lower = html.to_ascii_lowercase();
    lower.split("<img").skip(1).all(|rest| {
        // `<imgfoo` is another element.
        if rest.starts_with(|c: char| !(c.is_ascii_whitespace() || c == '/' || c == '>')) {
            return true;
        }
        src_attribute(rest).is_some_and(|src| src.starts_with("https://") || src.starts_with(own))
    })
}

/// Value of the `src` attribute in the rest of a tag (after its name). Read attribute by attribute, as a browser
/// does: `data-src`, `srcset` or text inside another value do not count, and the first `src` wins.
fn src_attribute(tag: &str) -> Option<&str> {
    let space = |c: char| c.is_ascii_whitespace() || c == '/';
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(space);
        if rest.is_empty() || rest.starts_with('>') {
            return None;
        }
        // A name is at least one character long, even a stray `=`.
        let first = rest.chars().next()?.len_utf8();
        let end = rest[first..]
            .find(|c: char| space(c) || c == '=' || c == '>')
            .map_or(rest.len(), |i| i + first);
        let (name, after) = rest.split_at(end);
        rest = after.trim_start();
        let mut value = "";
        if let Some(v) = rest.strip_prefix('=') {
            let v = v.trim_start();
            (value, rest) = match v.chars().next() {
                Some(q @ ('"' | '\'')) => v[1..].split_once(q).unwrap_or((&v[1..], "")),
                _ => v.split_at(
                    v.find(|c: char| c.is_ascii_whitespace() || c == '>')
                        .unwrap_or(v.len()),
                ),
            };
        }
        if name == "src" {
            return Some(value.trim());
        }
    }
}

/// Fertiges `<img>` für den HTML-Teil: höchstens 600 Pixel breit, auf dem Handy so breit wie die Mail.
pub fn html(url: &str, beschreibung: &str, breite: u32, hoehe: u32) -> String {
    let b = breite.min(BREITE / 2);
    let h = (u64::from(hoehe) * u64::from(b) / u64::from(breite.max(1))) as u32;
    let alt = crate::hilfe::html_escape(beschreibung);
    format!(
        "<img src=\"{url}\" alt=\"{alt}\" width=\"{b}\" height=\"{h}\" \
         style=\"display:block;width:100%;max-width:{b}px;height:auto;border:0\">"
    )
}

/// Lädt, verarbeitet und speichert ein Foto; räumt dabei alte, unbenutzte Fotos auf.
pub async fn uebernehmen(
    store: &Store,
    link: &str,
    quellen: &[String],
    jetzt: DateTime<Utc>,
) -> Result<(String, Foto), String> {
    let daten = laden(link, quellen).await?;
    let foto = tokio::task::spawn_blocking(move || verarbeiten(&daten))
        .await
        .map_err(|e| e.to_string())??;
    let token = crate::links::new_token();
    store
        .foto_speichern(&token, &foto.jpeg, foto.breite, foto.hoehe, jetzt)
        .await
        .map_err(|e| e.to_string())?;
    if let Err(e) = store.fotos_aufraeumen(jetzt - frist()).await {
        tracing::error!("Fotos aufräumen: {e}");
    }
    Ok((token, foto))
}

impl Store {
    pub async fn foto_speichern(
        &self,
        token: &str,
        jpeg: &[u8],
        breite: u32,
        hoehe: u32,
        jetzt: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO fotos (mandant_id, token, breite, hoehe, daten, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(token)
        .bind(breite)
        .bind(hoehe)
        .bind(jpeg)
        .bind(jetzt.naive_utc())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// JPEG eines Fotos oder `None`, wenn es den Token nicht (mehr) gibt.
    /// A photo of this customer by its token (the page on the customer's website serves it).
    pub async fn customer_photo(&self, token: &str) -> Result<Option<Vec<u8>>, sqlx::Error> {
        // A photo that moved with its send stays visible on the former customer's website.
        sqlx::query_scalar(
            "SELECT f.daten FROM fotos f JOIN mandanten o ON o.id = f.mandant_id JOIN mandanten m ON m.id = ? \
             WHERE f.token = ? AND COALESCE(o.link_group, o.id) = COALESCE(m.link_group, m.id)",
        )
            .bind(self.mandant())
            .bind(token)
            .fetch_optional(self.pool())
            .await
    }

    pub async fn foto(&self, token: &str) -> Result<Option<Vec<u8>>, sqlx::Error> {
        sqlx::query_scalar("SELECT daten FROM fotos WHERE token = ?")
            .bind(token)
            .fetch_optional(self.pool())
            .await
    }

    /// Löscht Fotos von vor `vor`, die in keinem Newsletter vorkommen; liefert die Zahl.
    pub async fn fotos_aufraeumen(&self, vor: DateTime<Utc>) -> Result<u64, sqlx::Error> {
        // nl-frei: Systemlauf: Fotos aufräumen, die in keinem Versand des Kunden oder anderer Kunden vorkommen
        let r = sqlx::query(
            "DELETE FROM fotos WHERE created_at < ? AND NOT EXISTS \
             (SELECT 1 FROM campaigns c WHERE LOCATE(fotos.token, COALESCE(c.body_html, '')) > 0)",
        )
        .bind(vor.naive_utc())
        .execute(self.pool())
        .await?;
        Ok(r.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn html_mit_halber_breite_und_geschuetzter_beschreibung() {
        let h = super::html(
            "https://n.example.test/fotos/a.jpg",
            "Team & \"wir\"",
            1200,
            1800,
        );
        assert!(h.contains("width=\"600\" height=\"900\""), "{h}");
        assert!(h.contains("alt=\"Team &amp; &quot;wir&quot;\""), "{h}");
        let klein = super::html("https://n.example.test/fotos/b.jpg", "x", 400, 300);
        assert!(klein.contains("width=\"400\" height=\"300\""), "{klein}");
    }

    #[test]
    fn photo_links_follow_the_customer_address() {
        let token = "A".repeat(43);
        let source = format!(
            "<img src=\"https://sys.example.test/fotos/{token}.jpg\"> https://sys.example.test/fotos/{token}.jpg"
        );
        // Own subdomain: same path on the customer's host.
        assert_eq!(
            super::rewrite_photo_links(
                &source,
                "https://sys.example.test",
                "https://news.example.test",
                true
            ),
            source.replace("sys.example.test", "news.example.test")
        );
        // Page on the website (way A): the page serves the photo; `&` is escaped inside HTML.
        let page = "https://www.example.test/newsletter.php";
        assert_eq!(
            super::rewrite_photo_links(&source, "https://sys.example.test", page, true),
            format!(
                "<img src=\"{page}?action=photo&amp;id={token}\"> {page}?action=photo&amp;id={token}"
            )
        );
        assert_eq!(
            super::rewrite_photo_links(&source, "https://sys.example.test", page, false),
            format!("<img src=\"{page}?action=photo&id={token}\"> {page}?action=photo&id={token}")
        );
        // System address: nothing changes.
        assert_eq!(
            super::rewrite_photo_links(
                &source,
                "https://sys.example.test",
                "https://sys.example.test/k/x",
                true
            ),
            source
        );
    }

    /// B2 (acceptance f-1bd7d90f): only the real `src` attribute counts, wherever it stands.
    #[test]
    fn image_rule_reads_the_src_attribute() {
        let allowed = |h: &str| super::images_allowed(h, "https://sys.example.test");
        for h in [
            r#"<img srcset="https://example.test/a.jpg 2x" src="https://example.test/a.jpg">"#,
            r#"<img data-src="data:x" src="https://example.test/a.jpg">"#,
            r#"<img alt="a>b" src="https://example.test/a.jpg">"#,
            r#"<img alt="src=data:x" src="https://example.test/a.jpg">"#,
            r#"<IMG SRC=https://example.test/a.jpg>"#,
            "<img\nsrc = 'https://example.test/a.jpg'/>",
            r#"<img src="https://sys.example.test/fotos/a.jpg">"#,
            "<p>no image</p>",
        ] {
            assert!(allowed(h), "{h}");
        }
        for h in [
            r#"<img data-src="https://example.test/a.jpg" src="data:image/png;base64,AAAA">"#,
            r#"<img data-src="https://example.test/a.jpg">"#,
            r#"<img srcset="https://example.test/a.jpg" src="http://example.test/a.jpg">"#,
            r#"<img alt='src="https://example.test/a.jpg"' src="data:x">"#,
            r#"<img src="data:x" src="https://example.test/a.jpg">"#,
            r#"<img alt="x">"#,
        ] {
            assert!(!allowed(h), "{h}");
        }
    }

    #[test]
    fn quellen_als_ursprung() {
        assert_eq!(
            super::quellen(" https://chat.example.test/pfad , http://127.0.0.1:8080").unwrap(),
            vec!["https://chat.example.test", "http://127.0.0.1:8080"]
        );
        assert!(super::quellen("ftp://x.example.test").is_err());
        assert!(super::quellen("").unwrap().is_empty());
    }
}

//! Media of a customer (docs/konzept/media.md): images are reduced on upload, kept without Exif data (no place,
//! no device), PDFs are kept unchanged (linked in mails, never attached); both are stored in the database and served publicly under `/media/<token>/<filename>`. The link never
//! changes: replacing a file keeps it, and the previous version stays for [`PREVIOUS_DAYS`] days. The old path
//! `/photos/<token>.jpg` (and its former path) keeps working. Administration (`verwaltung::media`) and MCP (`mcp::media`) share every
//! rule here.

pub mod storage;

use crate::german_time::german_time;
use crate::legacy_paths::PHOTOS;
use crate::permissions::Scope;
use crate::store::Store;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde_json::{Value, json};
use sqlx::{MySql, MySqlConnection, Transaction};
use std::time::Duration;
use storage::{DatabaseStorage, MediaStorage, Slot};

/// Largest accepted original (phone photos are mostly 2 to 8 MB).
pub const MAX_UPLOAD: usize = 15 * 1024 * 1024;
/// Width in the newsletter: 600 pixels, doubled for sharp display on high-resolution screens.
pub const WIDTH: u32 = 1200;
/// Largest accepted edge of the original (protects against images that become huge when unpacked).
const MAX_EDGE: u32 = 12_000;
const JPEG_QUALITY: u8 = 82;
/// Up to this size a GIF is kept as it is (animation); above it only the first picture remains.
const MAX_GIF: usize = 1024 * 1024;
pub const PDF: &str = "application/pdf";
const TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_ALT_TEXT: usize = 300;
pub const PREVIOUS_DAYS: i64 = 30;

const HEIC: &str = "Dieses Foto ist im Format HEIC (iPhone). Bitte als JPEG speichern, oder am iPhone unter \
    Einstellungen → Kamera → Formate „Maximale Kompatibilität“ wählen.";
const NOT_AN_IMAGE: &str = "Diese Datei geht nicht: Ihr Inhalt ist weder ein PDF noch ein Bild (JPEG, PNG, GIF oder WebP). \
     Vielleicht ist sie beschädigt oder nur umbenannt. Speichern Sie sie neu als PDF oder Bild und laden Sie sie noch \
     einmal hoch.";
const KIND_CHANGE: &str = "Ein PDF lässt sich nur durch ein PDF ersetzen, ein Bild nur durch ein Bild. Laden Sie die \
    Datei als neues Medium hoch.";

/// Reads the allowed sources of chat attachments (origins such as `https://chat.example.test`, comma separated).
pub fn sources(list: &str) -> Result<Vec<String>, String> {
    list.split(',')
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| {
            let u = url::Url::parse(q).map_err(|e| format!("Erlaubte Quellen: {q}: {e}"))?;
            if !matches!(u.scheme(), "https" | "http") || u.host().is_none() {
                return Err(format!("Erlaubte Quellen: {q} ist keine Web-Adresse"));
            }
            Ok(u.origin().ascii_serialization())
        })
        .collect()
}

/// Loads the file behind `link`, only from an entered source and without redirects.
pub async fn download(link: &str, sources: &[String]) -> Result<Vec<u8>, String> {
    let not_allowed = || {
        format!(
            "Dateien lassen sich nur aus dem Chat übernehmen (Links von {}). Für eine andere Datei bitte die \
             Person, sie im Chat zu schicken.",
            sources.join(", ")
        )
    };
    let u = url::Url::parse(link.trim()).map_err(|_| not_allowed())?;
    if !u.username().is_empty() || !sources.contains(&u.origin().ascii_serialization()) {
        return Err(not_allowed());
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let failed = |reason: String| {
        format!(
            "Das Foto ließ sich nicht laden ({reason}). Bitte die Person, es noch einmal im Chat zu schicken."
        )
    };
    let mut r = client
        .get(u)
        .send()
        .await
        .map_err(|e| failed(format!("keine Verbindung: {e}")))?;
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
        return Err(failed(format!("Antwort {}", status.as_u16())));
    }
    if r.content_length().is_some_and(|n| n as usize > MAX_UPLOAD) {
        return Err(too_large());
    }
    let mut data = Vec::new();
    while let Some(part) = r
        .chunk()
        .await
        .map_err(|e| failed(format!("abgebrochen: {e}")))?
    {
        if data.len() + part.len() > MAX_UPLOAD {
            return Err(too_large());
        }
        data.extend_from_slice(&part);
    }
    Ok(data)
}

fn too_large() -> String {
    format!(
        "Die Datei ist größer als {} MB. Bitte eine kleinere Fassung nehmen.",
        MAX_UPLOAD / 1024 / 1024
    )
}

/// A file ready to be stored.
pub struct Processed {
    pub data: Vec<u8>,
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    pub first_frame_only: bool,
    pub original_bytes: u32,
    /// Size and format of the uploaded file after turning by Exif.
    pub original_width: u32,
    pub original_height: u32,
    pub original_format: &'static str,
}

/// Turns by Exif, reduces to [`WIDTH`] and encodes without metadata: photos as JPEG, transparent images as PNG,
/// small GIFs unchanged.
pub fn process(original: &[u8]) -> Result<Processed, String> {
    use image::{ImageDecoder, ImageFormat, ImageReader};
    if original.len() > MAX_UPLOAD {
        return Err(too_large());
    }
    if original.get(4..8) == Some(b"ftyp")
        && matches!(
            original.get(8..12),
            Some(b"heic" | b"heix" | b"hevc" | b"heim" | b"heis" | b"mif1" | b"msf1")
        )
    {
        return Err(HEIC.into());
    }
    let broken = |_| NOT_AN_IMAGE.to_string();
    let mut reader = ImageReader::new(std::io::Cursor::new(original))
        .with_guessed_format()
        .map_err(|_| NOT_AN_IMAGE.to_string())?;
    let format = reader.format();
    let original_format = match format {
        Some(ImageFormat::Jpeg) => "JPEG",
        Some(ImageFormat::Png) => "PNG",
        Some(ImageFormat::Gif) => "GIF",
        Some(ImageFormat::WebP) => "WebP",
        _ => "",
    };
    if !matches!(
        format,
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP)
    ) {
        return Err(NOT_AN_IMAGE.into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(broken)?;
    // Without a readable Exif entry the image stays as it is.
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(broken)?;
    let original_bytes = original.len() as u32;
    if format == Some(ImageFormat::Gif) && original.len() <= MAX_GIF {
        return Ok(Processed {
            data: original.to_vec(),
            mime: "image/gif",
            width: image.width(),
            height: image.height(),
            first_frame_only: false,
            original_bytes,
            original_width: image.width(),
            original_height: image.height(),
            original_format,
        });
    }
    image.apply_orientation(orientation);
    let (original_width, original_height) = (image.width(), image.height());
    if image.width() > WIDTH {
        image = image.resize(WIDTH, u32::MAX, image::imageops::FilterType::Lanczos3);
    }
    let transparent = image.color().has_alpha() && image.to_rgba8().pixels().any(|p| p[3] < 255);
    let mut data = Vec::new();
    let mime = if transparent {
        image::DynamicImage::from(image.to_rgba8())
            .write_to(&mut std::io::Cursor::new(&mut data), ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        "image/png"
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, JPEG_QUALITY)
            .encode_image(&image.to_rgb8())
            .map_err(|e| e.to_string())?;
        "image/jpeg"
    };
    Ok(Processed {
        data,
        mime,
        width: image.width(),
        height: image.height(),
        first_frame_only: format == Some(ImageFormat::Gif),
        original_bytes,
        original_width,
        original_height,
        original_format,
    })
}

/// A PDF as it is: nothing is rewritten, it has no size in pixels.
fn pdf(data: Vec<u8>) -> Result<Processed, String> {
    if data.len() > MAX_UPLOAD {
        return Err(too_large());
    }
    let original_bytes = data.len() as u32;
    Ok(Processed {
        data,
        mime: PDF,
        width: 0,
        height: 0,
        first_frame_only: false,
        original_bytes,
        original_width: 0,
        original_height: 0,
        original_format: "PDF",
    })
}

/// A file of "Medien" (PDF or image) ready to be stored; images on a thread of their own, decoding a large photo takes
/// a moment.
async fn prepare(original: Vec<u8>) -> Result<Processed, String> {
    if original.starts_with(b"%PDF-") {
        return pdf(original);
    }
    tokio::task::spawn_blocking(move || process(&original))
        .await
        .map_err(|e| e.to_string())?
}

/// The description of an image for people whose mail program shows no pictures; empty = not yet written.
fn alt_text(text: &str) -> Result<&str, Refusal> {
    let text = text.trim();
    if text.chars().count() > MAX_ALT_TEXT {
        return Err(Refusal::Invalid(format!(
            "Die Beschreibung ist zu lang (höchstens {MAX_ALT_TEXT} Zeichen)."
        )));
    }
    Ok(text)
}

/// Name in the link, from the name of the uploaded file: lower case, without special characters.
fn link_name(filename: &str, mime: &str) -> String {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let stem = base.rsplit_once('.').map_or(base, |(s, _)| s);
    let mut name = String::new();
    for c in stem.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => name.push(c),
            'ä' => name.push_str("ae"),
            'ö' => name.push_str("oe"),
            'ü' => name.push_str("ue"),
            'ß' => name.push_str("ss"),
            _ if !name.is_empty() && !name.ends_with('-') => name.push('-'),
            _ => {}
        }
    }
    let mut name: String = name.chars().take(60).collect();
    name.truncate(name.trim_end_matches('-').len());
    if name.is_empty() {
        name = if mime == PDF { "datei" } else { "bild" }.into();
    }
    let extension = match mime {
        PDF => "pdf",
        "image/png" => "png",
        "image/gif" => "gif",
        _ => "jpg",
    };
    format!("{name}.{extension}")
}

/// Path of a medium on this program.
pub fn path(token: &str, filename: &str) -> String {
    format!("/media/{token}/{filename}")
}

/// Public link on the system address; mails point to the customer's address ([`to_customer_address`]).
pub fn link(public_url: &str, token: &str, filename: &str) -> String {
    format!(
        "{}{}",
        public_url.trim_end_matches('/'),
        path(token, filename)
    )
}

/// Images in a newsletter point to the customer's own address when it has one (the system address must not appear in
/// mails to readers). `basis` is [`crate::customer::Mandant::basis`]; on the system address nothing changes.
pub fn to_customer_address(
    c: &crate::versand::Campaign,
    public_url: &str,
    basis: &str,
) -> crate::versand::Campaign {
    let mut c = c.clone();
    c.body_text = rewrite_media_links(&c.body_text, public_url, basis, false);
    c.body_html = c
        .body_html
        .map(|h| rewrite_media_links(&h, public_url, basis, true));
    c
}

/// Rewrites `<system>/media/<token>/<name>` and `<system>/photos/<token>.jpg` for the customer's address: the same
/// path on an own subdomain, or `<page>?action=photo&id=<token>` on a page of the customer's website (way A, the
/// page serves the image; `photo` also works with an SDK from before the media library).
pub(crate) fn rewrite_media_links(text: &str, public_url: &str, basis: &str, html: bool) -> String {
    if basis.starts_with(public_url) {
        return text.to_string();
    }
    let system = public_url.trim_end_matches('/');
    if !crate::links::is_website_page(basis) {
        let own = basis.trim_end_matches('/');
        return text
            .replace(&format!("{system}/media/"), &format!("{own}/media/"))
            .replace(&format!("{system}/photos/"), &format!("{own}/photos/"))
            .replace(&format!("{system}{PHOTOS}"), &format!("{own}{PHOTOS}"));
    }
    let amp = if html { "&amp;" } else { "&" };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(system) {
        out.push_str(&rest[..i]);
        let after = &rest[i + system.len()..];
        let (old, tail) = match after.strip_prefix("/media/") {
            Some(t) => (false, Some(t)),
            None => (
                true,
                after
                    .strip_prefix("/photos/")
                    .or_else(|| after.strip_prefix(PHOTOS)),
            ),
        };
        let found = tail.and_then(|tail| {
            let token = &tail[..tail.find(|c| !word(c)).unwrap_or(tail.len())];
            let after_token = &tail[token.len()..];
            let left = if old {
                after_token.strip_prefix(".jpg")?
            } else {
                let name = after_token.strip_prefix('/')?;
                let end = name.find(|c| !(word(c) || c == '.')).unwrap_or(name.len());
                // A full stop after the link belongs to the sentence.
                &name[name[..end].trim_end_matches('.').len()..]
            };
            Some((token, left))
        });
        match found {
            Some((token, left)) => {
                out.push_str(&format!("{basis}?action=photo{amp}id={token}"));
                rest = left;
            }
            None => {
                out.push_str(system);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What every way of saving a draft says when [`images_allowed`] refuses it.
pub const IMAGE_RULE_MESSAGE: &str = "Ein Bild wird so nicht bei allen ankommen: Jedes Bild braucht eine Adresse, \
     die mit https:// beginnt, zum Beispiel aus „Medien“. Eingefügte Bilddaten und http://-Adressen gehen nicht.";

/// The image rule for newsletter HTML, used by every way to save a draft: only `https://` links or own media.
/// Embedded (`data:`), local and unencrypted images are not shown reliably by mail programs.
pub fn images_allowed(html: &str, public_url: &str) -> bool {
    let system = public_url.trim_end_matches('/').to_ascii_lowercase();
    let former = PHOTOS.to_ascii_lowercase();
    let own = ["/media/", "/photos/", &former].map(|p| format!("{system}{p}"));
    let lower = html.to_ascii_lowercase();
    lower.split("<img").skip(1).all(|rest| {
        // `<imgfoo` is another element.
        if rest.starts_with(|c: char| !(c.is_ascii_whitespace() || c == '/' || c == '>')) {
            return true;
        }
        src_attribute(rest).is_some_and(|src| {
            src.starts_with("https://") || own.iter().any(|o| src.starts_with(o.as_str()))
        })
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

/// Finished `<img>` for the HTML part: at most 600 pixels wide, on a phone as wide as the mail.
pub fn html(url: &str, description: &str, width: u32, height: u32) -> String {
    let w = width.min(WIDTH / 2);
    let h = (u64::from(height) * u64::from(w) / u64::from(width.max(1))) as u32;
    let alt = crate::util::html_escape(description);
    format!(
        "<img src=\"{url}\" alt=\"{alt}\" width=\"{w}\" height=\"{h}\" \
         style=\"display:block;width:100%;max-width:{w}px;height:auto;border:0\">"
    )
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Medium {
    pub id: u64,
    pub token: String,
    pub filename: String,
    pub mime: String,
    pub bytes: i64,
    pub width: u32,
    pub height: u32,
    pub original_bytes: u32,
    pub original_width: Option<u32>,
    pub original_height: Option<u32>,
    pub original_format: Option<String>,
    pub first_frame_only: bool,
    pub alt_text: String,
    pub created_at: NaiveDateTime,
    pub previous_bytes: Option<i64>,
    pub previous_width: Option<u32>,
    pub previous_height: Option<u32>,
    pub replaced_at: Option<NaiveDateTime>,
}

impl Medium {
    /// The medium as administration and MCP return it. `basis`: [`crate::customer::Mandant::basis`].
    pub fn describe(&self, public_url: &str, basis: &str) -> Value {
        let system = link(public_url, &self.token, &self.filename);
        let previous = self.replaced_at.map(|at| {
            json!({
                "bytes": self.previous_bytes,
                "width": self.previous_width,
                "height": self.previous_height,
                "replaced_at": at.and_utc(),
                "expires_at": (at + chrono::Duration::days(PREVIOUS_DAYS)).and_utc(),
            })
        });
        // What the upload started from; unknown for older media and a restored version.
        let original = match (
            self.original_width,
            self.original_height,
            &self.original_format,
        ) {
            _ if self.mime == PDF => None,
            (Some(width), Some(height), Some(format)) => Some(json!({
                "bytes": self.original_bytes,
                "width": width,
                "height": height,
                "format": format,
            })),
            _ => None,
        };
        // The thumbnail comes from the own origin; the version keeps a replaced image from the browser cache.
        let version = self.replaced_at.unwrap_or(self.created_at).and_utc();
        json!({
            "id": self.id,
            "filename": self.filename,
            "mime": self.mime,
            "bytes": self.bytes,
            "width": self.width,
            "height": self.height,
            "original_bytes": self.original_bytes,
            "original": original,
            "first_frame_only": self.first_frame_only,
            "alt_text": self.alt_text,
            "created_at": self.created_at.and_utc(),
            "link": rewrite_media_links(&system, public_url, basis, false),
            // What goes into a draft: sending replaces it with the customer's address of that moment.
            "url": system,
            "preview": format!("{}?v={}", path(&self.token, &self.filename), version.timestamp_millis()),
            "previous": previous,
        })
    }
}

/// A newsletter a medium appears in.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Use {
    pub id: u64,
    pub subject: String,
    /// `false`: still a draft, nothing has reached a reader.
    pub sent: bool,
    pub status: String,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Where a medium is used: what this person may see by name, and how many more there are.
#[derive(Debug, Default, serde::Serialize)]
pub struct Uses {
    pub used_in: Vec<Use>,
    pub hidden: usize,
    /// Any of them (also a hidden one) has left the drafts.
    pub in_sent: bool,
    /// It is the logo of the system mails and reader pages.
    pub logo: bool,
    /// It is the symbol of the reader pages.
    pub symbol: bool,
    /// It is the image of the link preview.
    pub link_preview: bool,
}

impl Uses {
    pub fn is_empty(&self) -> bool {
        self.used_in.is_empty()
            && self.hidden == 0
            && !self.logo
            && !self.symbol
            && !self.link_preview
    }

    /// „A“, „B“ und 2 weitere Newsletter
    pub fn names(&self, only_sent: bool) -> String {
        let mut names: Vec<String> = self
            .used_in
            .iter()
            .filter(|u| u.sent || !only_sent)
            .map(|u| format!("„{}“", u.subject))
            .collect();
        if self.hidden > 0 {
            names.push(format!("{} weitere ohne Zugriff", self.hidden));
        }
        if self.logo {
            names.push("das Logo in den E-Mails zum Anmelden".into());
        }
        if self.symbol {
            names.push("das Symbol der Leserseiten".into());
        }
        if self.link_preview {
            names.push("das Bild der Link-Vorschau".into());
        }
        names.join(", ")
    }
}

/// Logo, dark logo, symbol and link preview image of a newsletter.
type AppearanceRow = (Option<u64>, Option<u64>, Option<u64>, Option<u64>);

/// Days the page of a medium draws.
pub const FETCH_DAYS: i64 = 30;

/// How often a medium was fetched.
pub struct Fetches {
    pub total: i64,
    pub last_at: Option<DateTime<Utc>>,
    /// The last [`FETCH_DAYS`] days, oldest first, days without a fetch with 0.
    pub per_day: Vec<(NaiveDate, i64)>,
}

impl Fetches {
    pub fn json(&self) -> Value {
        json!({
            "total": self.total,
            "last_at": self.last_at,
            "per_day": self.per_day.iter().map(|(d, n)| json!({"day": d, "count": n})).collect::<Vec<_>>(),
        })
    }
}

/// 1 MB of the storage limit; the page shows sizes in the same unit.
pub const MB: i64 = 1_000_000;
/// Largest limit that can be entered, in MB (1 TB).
pub const MAX_STORAGE_MB: u32 = 1_000_000;

/// Storage of a newsletter: what its media take (previous versions included) and what they may take.
#[derive(Clone, Copy)]
pub struct Storage {
    pub used_bytes: i64,
    pub limit_bytes: i64,
}

fn size_text(bytes: i64) -> String {
    if bytes < MB {
        format!("{} KB", (bytes + 999) / 1000)
    } else {
        format!("{:.1} MB", bytes as f64 / MB as f64).replace('.', ",")
    }
}

impl Storage {
    /// Refuses a change that takes the newsletter over its limit. A change that frees space always passes.
    fn check(self, after: i64) -> Result<(), Refusal> {
        if after <= self.limit_bytes || after <= self.used_bytes {
            return Ok(());
        }
        let remedy = "Löschen Sie unter „Medien“ Bilder oder PDFs, die in keinem Newsletter stecken \
                      („Noch nicht verwendet“), dann geht das Hochladen wieder. Mehr \
                      Speicher gibt, wer alle Newsletter verwaltet.";
        Err(Refusal::Invalid(if self.used_bytes >= self.limit_bytes {
            format!(
                "Der Speicher ist voll ({} von {} belegt). {remedy}",
                size_text(self.used_bytes),
                size_text(self.limit_bytes)
            )
        } else {
            format!(
                "Die Datei passt nicht mehr in den Speicher: Frei sind {}, gebraucht werden {}. {remedy}",
                size_text(self.limit_bytes - self.used_bytes),
                size_text(after - self.used_bytes)
            )
        }))
    }
}

pub const LOCKED_MESSAGE: &str = "Diese Datei steckt auch in Newslettern anderer, die hier nicht bearbeitet werden \
     dürfen. Ändern und löschen kann es, wer alle diese Newsletter bearbeiten darf.";

/// Why a change was not made.
#[derive(Debug)]
pub enum Refusal {
    NotFound,
    Invalid(String),
    /// The medium is used; the caller must confirm after naming these newsletters.
    Confirm(Uses),
    /// It is part of a newsletter the person may not edit, so it stays as it is for them.
    Locked,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Refusal {
    fn from(e: sqlx::Error) -> Self {
        Refusal::Database(e)
    }
}

const MEDIA_BYTES: &str = "SELECT CAST(COALESCE(SUM(bytes + COALESCE(previous_bytes, 0)), 0) AS SIGNED) \
     FROM media WHERE customer_id = ?";

macro_rules! select_medium {
    ($rest:literal) => {
        concat!(
            "SELECT id, token, filename, mime, CAST(bytes AS SIGNED) AS bytes, width, height, \
             original_bytes, original_width, original_height, original_format, first_frame_only, alt_text, created_at, \
             CAST(previous_bytes AS SIGNED) AS previous_bytes, previous_width, previous_height, replaced_at \
             FROM media ",
            $rest
        )
    };
}

impl Store {
    /// Where the bytes of the media are kept (see [`storage`]).
    pub fn media_storage(&self) -> DatabaseStorage {
        DatabaseStorage
    }

    /// All media of the customer, newest first.
    pub async fn media(&self) -> Result<Vec<Medium>, sqlx::Error> {
        sqlx::query_as(select_medium!(
            "WHERE customer_id = ? ORDER BY created_at DESC, id DESC"
        ))
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await
    }

    pub async fn medium(&self, id: u64) -> Result<Medium, Refusal> {
        sqlx::query_as(select_medium!("WHERE customer_id = ? AND id = ?"))
            .bind(self.mandant())
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or(Refusal::NotFound)
    }

    /// A reader fetched the medium behind `token` (a link in a mail or the website). Counted per day (Berlin),
    /// without any detail about the reader. An unknown token counts nothing.
    pub async fn count_fetch(&self, token: &str) {
        let now = Utc::now();
        let day = german_time(now).date_naive();
        let r = sqlx::query(
            "INSERT INTO media_fetches (media_id, day, fetches, last_at) SELECT id, ?, 1, ? FROM media WHERE token = ? \
             ON DUPLICATE KEY UPDATE fetches = fetches + 1, last_at = VALUES(last_at)",
        )
        .bind(day)
        .bind(now.naive_utc())
        .bind(token)
        .execute(self.pool())
        .await;
        if let Err(e) = r {
            // Counting never stops the delivery.
            tracing::warn!("counting a fetch: {e}");
        }
    }

    /// Fetches per medium of the customer.
    pub async fn media_fetch_totals(
        &self,
    ) -> Result<std::collections::HashMap<u64, i64>, sqlx::Error> {
        let rows: Vec<(u64, i64)> = sqlx::query_as(
            "SELECT f.media_id, CAST(SUM(f.fetches) AS SIGNED) FROM media_fetches f \
             JOIN media m ON m.id = f.media_id WHERE m.customer_id = ? GROUP BY f.media_id",
        )
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().collect())
    }

    /// Total, time of the last fetch and the last [`FETCH_DAYS`] days of one medium (call after [`Self::medium`]).
    pub async fn media_fetches(&self, id: u64) -> Result<Fetches, sqlx::Error> {
        let rows: Vec<(NaiveDate, i64, NaiveDateTime)> = sqlx::query_as(
            "SELECT f.day, CAST(f.fetches AS SIGNED), f.last_at FROM media_fetches f \
             JOIN media m ON m.id = f.media_id WHERE f.media_id = ? AND m.customer_id = ? ORDER BY f.day",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        let today = german_time(Utc::now()).date_naive();
        let per_day = (0..FETCH_DAYS)
            .rev()
            .map(|back| {
                let day = today - chrono::Duration::days(back);
                let count = rows.iter().find(|r| r.0 == day).map_or(0, |r| r.1);
                (day, count)
            })
            .collect();
        Ok(Fetches {
            total: rows.iter().map(|r| r.1).sum(),
            last_at: rows.iter().map(|r| r.2).max().map(|t| t.and_utc()),
            per_day,
        })
    }

    /// How many newsletters (of the whole customer, only counted, never named) show each medium.
    pub async fn media_use_counts(
        &self,
    ) -> Result<std::collections::HashMap<u64, i64>, sqlx::Error> {
        // nl-frei: customer right `versand.lesen`, only a number per medium, no subject
        let rows: Vec<(u64, i64)> = sqlx::query_as(
            "SELECT m.id, CAST(COUNT(k.id) AS SIGNED) FROM media m \
             JOIN campaigns k ON k.mandant_id = m.customer_id \
              AND (LOCATE(m.token, k.body_text) > 0 OR LOCATE(m.token, COALESCE(k.body_html, '')) > 0) \
             WHERE m.customer_id = ? GROUP BY m.id",
        )
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?;
        Ok(rows.into_iter().collect())
    }

    /// The media the newsletter's appearance uses, each with (logo, symbol, image of the link preview).
    pub async fn media_appearance_uses(
        &self,
    ) -> Result<std::collections::HashMap<u64, (bool, bool, bool)>, sqlx::Error> {
        let row: Option<AppearanceRow> = sqlx::query_as(
            "SELECT logo_media_id, logo_dark_media_id, symbol_media_id, share_media_id FROM mandanten WHERE id = ?",
        )
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        let mut uses = std::collections::HashMap::<u64, (bool, bool, bool)>::new();
        if let Some((logo, dark, symbol, preview)) = row {
            for id in [logo, dark].into_iter().flatten() {
                uses.entry(id).or_default().0 = true;
            }
            if let Some(id) = symbol {
                uses.entry(id).or_default().1 = true;
            }
            if let Some(id) = preview {
                uses.entry(id).or_default().2 = true;
            }
        }
        Ok(uses)
    }

    /// Used and allowed storage of the newsletter.
    pub async fn media_storage_use(&self) -> Result<Storage, sqlx::Error> {
        let limit: u32 = sqlx::query_scalar("SELECT storage_limit_mb FROM mandanten WHERE id = ?")
            .bind(self.mandant())
            .fetch_one(self.pool())
            .await?;
        Ok(Storage {
            used_bytes: self.media_bytes().await?,
            limit_bytes: i64::from(limit) * MB,
        })
    }

    /// The same inside a change, with the newsletter locked until the commit: a second upload waits and then counts
    /// this one. Must be the first statement of the transaction.
    async fn locked_storage(&self, tx: &mut MySqlConnection) -> Result<Storage, sqlx::Error> {
        let limit: u32 =
            sqlx::query_scalar("SELECT storage_limit_mb FROM mandanten WHERE id = ? FOR UPDATE")
                .bind(self.mandant())
                .fetch_one(&mut *tx)
                .await?;
        let used_bytes = sqlx::query_scalar(MEDIA_BYTES)
            .bind(self.mandant())
            .fetch_one(tx)
            .await?;
        Ok(Storage {
            used_bytes,
            limit_bytes: i64::from(limit) * MB,
        })
    }

    /// Bytes the customer's media take, previous versions included.
    pub async fn media_bytes(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(MEDIA_BYTES)
            .bind(self.mandant())
            .fetch_one(self.pool())
            .await
    }

    /// Content type and bytes of a public link.
    pub async fn public_medium(
        &self,
        token: &str,
    ) -> Result<Option<(String, Vec<u8>)>, sqlx::Error> {
        let row: Option<(u64, String)> =
            sqlx::query_as("SELECT id, mime FROM media WHERE token = ?")
                .bind(token)
                .fetch_optional(self.pool())
                .await?;
        self.with_bytes(row).await
    }

    /// The bytes of a medium found by its link.
    async fn with_bytes(
        &self,
        row: Option<(u64, String)>,
    ) -> Result<Option<(String, Vec<u8>)>, sqlx::Error> {
        let Some((id, mime)) = row else {
            return Ok(None);
        };
        let mut conn = self.pool().acquire().await?;
        let bytes = DatabaseStorage.read(&mut conn, id, Slot::Current).await?;
        Ok(bytes.map(|bytes| (mime, bytes)))
    }

    /// The same for the page on this customer's website.
    pub async fn customer_medium(
        &self,
        token: &str,
    ) -> Result<Option<(String, Vec<u8>)>, sqlx::Error> {
        // A medium that moved with its send stays visible on the former customer's website.
        let row: Option<(u64, String)> = sqlx::query_as(
            "SELECT f.id, f.mime FROM media f JOIN mandanten o ON o.id = f.customer_id \
             JOIN mandanten m ON m.id = ? \
             WHERE f.token = ? AND COALESCE(o.link_group, o.id) = COALESCE(m.link_group, m.id)",
        )
        .bind(self.mandant())
        .bind(token)
        .fetch_optional(self.pool())
        .await?;
        self.with_bytes(row).await
    }

    /// Newsletters of the customer that show the medium, by name as far as `scope` reaches.
    pub async fn media_uses(&self, token: &str, scope: &Scope) -> Result<Uses, sqlx::Error> {
        let sql = format!(
            "SELECT k.id, k.subject, k.status, k.finished_at, CAST(({}) AS SIGNED) FROM campaigns k \
             WHERE k.mandant_id = ? AND (LOCATE(?, k.body_text) > 0 OR LOCATE(?, COALESCE(k.body_html, '')) > 0) \
             ORDER BY k.id DESC",
            scope.campaigns_sql("k")
        );
        let rows: Vec<(u64, String, String, Option<NaiveDateTime>, i64)> =
            sqlx::query_as(sqlx::AssertSqlSafe(sql))
                .bind(self.mandant())
                .bind(token)
                .bind(token)
                .fetch_all(self.pool())
                .await?;
        let (logo, symbol): (i64, i64) = sqlx::query_as(
            "SELECT CAST(COALESCE(SUM(m.id = n.logo_media_id OR m.id = n.logo_dark_media_id), 0) AS SIGNED), \
             CAST(COALESCE(SUM(m.id = n.symbol_media_id), 0) AS SIGNED) \
             FROM mandanten n JOIN media m ON m.id IN (n.logo_media_id, n.logo_dark_media_id, n.symbol_media_id) \
             WHERE n.id = ? AND m.token = ?",
        )
        .bind(self.mandant())
        .bind(token)
        .fetch_one(self.pool())
        .await?;
        let preview: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM mandanten n JOIN media m ON m.id = n.share_media_id WHERE n.id = ? AND m.token = ?",
        )
        .bind(self.mandant())
        .bind(token)
        .fetch_one(self.pool())
        .await?;
        let mut uses = Uses {
            logo: logo > 0,
            symbol: symbol > 0,
            link_preview: preview > 0,
            ..Uses::default()
        };
        for (id, subject, status, finished, visible) in rows {
            let sent = status != "draft";
            uses.in_sent |= sent;
            if visible == 0 {
                uses.hidden += 1;
                continue;
            }
            uses.used_in.push(Use {
                id,
                subject,
                sent,
                status,
                finished_at: finished.map(|t| t.and_utc()),
            });
        }
        Ok(uses)
    }

    /// Where the medium is used, if the person may change all of it (`edit`: their scope of `versand.bearbeiten`).
    async fn changeable(&self, token: &str, edit: &Scope) -> Result<Uses, Refusal> {
        let uses = self.media_uses(token, edit).await?;
        if uses.hidden > 0 {
            return Err(Refusal::Locked);
        }
        Ok(uses)
    }

    /// A changed image needs a new test mail for every draft that shows it.
    async fn retest_drafts(
        &self,
        conn: &mut MySqlConnection,
        token: &str,
    ) -> Result<(), sqlx::Error> {
        // nl-frei: customer right `versand.bearbeiten` on the medium; only the test mail of drafts is reset
        sqlx::query(
            "UPDATE campaigns SET tested_hash = NULL, test_code = NULL WHERE mandant_id = ? AND status = 'draft' \
             AND (LOCATE(?, body_text) > 0 OR LOCATE(?, COALESCE(body_html, '')) > 0)",
        )
        .bind(self.mandant())
        .bind(token)
        .bind(token)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// Starts the change of a medium: the row stays locked until the commit, so a second change waits and then sees
    /// the result of this one. Nothing in the transaction may use the pool.
    async fn lock_medium(&self, id: u64) -> Result<Transaction<'static, MySql>, Refusal> {
        let mut tx = self.pool().begin().await?;
        sqlx::query_scalar::<_, u64>(
            "SELECT id FROM media WHERE id = ? AND customer_id = ? FOR UPDATE",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Refusal::NotFound)?;
        Ok(tx)
    }

    pub async fn add_medium(
        &self,
        filename: &str,
        original: Vec<u8>,
        description: &str,
        now: DateTime<Utc>,
    ) -> Result<Medium, Refusal> {
        let description = alt_text(description)?;
        let p = prepare(original).await.map_err(Refusal::Invalid)?;
        let mut tx = self.pool().begin().await?;
        let storage = self.locked_storage(&mut tx).await?;
        storage.check(storage.used_bytes + p.data.len() as i64)?;
        let id = sqlx::query(
            "INSERT INTO media (customer_id, token, filename, mime, bytes, width, height, original_bytes, \
             original_width, original_height, original_format, first_frame_only, alt_text, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(crate::links::new_token())
        .bind(link_name(filename, p.mime))
        .bind(p.mime)
        .bind(p.data.len() as u32)
        .bind(p.width)
        .bind(p.height)
        .bind(p.original_bytes)
        .bind(p.original_width)
        .bind(p.original_height)
        .bind(p.original_format)
        .bind(p.first_frame_only)
        .bind(description)
        .bind(now.naive_utc())
        .execute(&mut *tx)
        .await?
        .last_insert_id();
        DatabaseStorage
            .write(&mut tx, id, Slot::Current, &p.data)
            .await?;
        tx.commit().await?;
        self.medium(id).await
    }

    pub async fn describe_medium(&self, id: u64, description: &str) -> Result<Medium, Refusal> {
        let description = alt_text(description)?;
        self.medium(id).await?;
        sqlx::query("UPDATE media SET alt_text = ? WHERE id = ? AND customer_id = ?")
            .bind(description)
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        self.medium(id).await
    }

    /// New file under the same link. A medium in a sent mail needs `confirm`; the current file becomes the previous
    /// version (an older one is dropped).
    pub async fn replace_medium(
        &self,
        id: u64,
        original: Vec<u8>,
        confirm: bool,
        edit: &Scope,
        now: DateTime<Utc>,
    ) -> Result<Medium, Refusal> {
        let m = self.medium(id).await?;
        let uses = self.changeable(&m.token, edit).await?;
        // A file that cannot be used is refused before anyone is asked about sent mail.
        let p = prepare(original).await.map_err(Refusal::Invalid)?;
        // The link ends in the kind of file and the newsletters show it as such.
        if (m.mime == PDF) != (p.mime == PDF) {
            return Err(Refusal::Invalid(KIND_CHANGE.into()));
        }
        if uses.in_sent && !confirm {
            return Err(Refusal::Confirm(uses));
        }
        // Newsletter first, then the medium: the same order as an upload.
        let mut tx = self.pool().begin().await?;
        let space = self.locked_storage(&mut tx).await?;
        let previous: i64 = sqlx::query_scalar(
            "SELECT CAST(COALESCE(previous_bytes, 0) AS SIGNED) FROM media \
             WHERE id = ? AND customer_id = ? FOR UPDATE",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Refusal::NotFound)?;
        // The current file stays as the previous version, the older one goes.
        space.check(space.used_bytes - previous + p.data.len() as i64)?;
        // The bytes first: the current file becomes the previous one (an older one is dropped).
        let storage = self.media_storage();
        match storage.read(&mut tx, id, Slot::Current).await? {
            Some(current) => storage.write(&mut tx, id, Slot::Previous, &current).await?,
            None => storage.remove(&mut tx, id, Slot::Previous).await?,
        }
        storage.write(&mut tx, id, Slot::Current, &p.data).await?;
        // MariaDB assigns from left to right: the previous columns take the current values first.
        sqlx::query(
            "UPDATE media SET previous_mime = mime, previous_width = width, previous_height = height, \
             previous_original_bytes = original_bytes, previous_first_frame_only = first_frame_only, \
             previous_bytes = bytes, mime = ?, bytes = ?, width = ?, height = ?, original_bytes = ?, \
             original_width = ?, original_height = ?, original_format = ?, first_frame_only = ?, \
             replaced_at = ? WHERE id = ? AND customer_id = ?",
        )
        .bind(p.mime)
        .bind(p.data.len() as u32)
        .bind(p.width)
        .bind(p.height)
        .bind(p.original_bytes)
        .bind(p.original_width)
        .bind(p.original_height)
        .bind(p.original_format)
        .bind(p.first_frame_only)
        .bind(now.naive_utc())
        .bind(id)
        .bind(self.mandant())
        .execute(&mut *tx)
        .await?;
        self.retest_drafts(&mut tx, &m.token).await?;
        tx.commit().await?;
        self.medium(id).await
    }

    /// Swaps the file with its previous version.
    pub async fn restore_medium(
        &self,
        id: u64,
        edit: &Scope,
        now: DateTime<Utc>,
    ) -> Result<Medium, Refusal> {
        type Version = (String, u32, u32, u32, bool, i64);
        let m = self.medium(id).await?;
        self.changeable(&m.token, edit).await?;
        let mut tx = self.lock_medium(id).await?;
        let current: Version = sqlx::query_as(
            "SELECT mime, width, height, original_bytes, first_frame_only, CAST(bytes AS SIGNED) FROM media \
             WHERE id = ? AND customer_id = ?",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_one(&mut *tx)
        .await?;
        let previous: Option<Version> = sqlx::query_as(
            "SELECT previous_mime, previous_width, previous_height, previous_original_bytes, \
             previous_first_frame_only, CAST(previous_bytes AS SIGNED) FROM media \
             WHERE id = ? AND customer_id = ? AND previous_bytes IS NOT NULL",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(&mut *tx)
        .await?;
        let Some(previous) = previous else {
            return Err(Refusal::Invalid(
                "Es gibt keine frühere Fassung mehr.".into(),
            ));
        };
        // The bytes swap places.
        let storage = self.media_storage();
        let (now_current, now_previous) = (
            storage.read(&mut tx, id, Slot::Previous).await?,
            storage.read(&mut tx, id, Slot::Current).await?,
        );
        let (Some(now_current), Some(now_previous)) = (now_current, now_previous) else {
            return Err(Refusal::Invalid(
                "Es gibt keine frühere Fassung mehr.".into(),
            ));
        };
        storage
            .write(&mut tx, id, Slot::Current, &now_current)
            .await?;
        storage
            .write(&mut tx, id, Slot::Previous, &now_previous)
            .await?;
        sqlx::query(
            "UPDATE media SET original_width = NULL, original_height = NULL, original_format = NULL, \
             mime = ?, width = ?, height = ?, original_bytes = ?, first_frame_only = ?, bytes = ?, \
             previous_mime = ?, previous_width = ?, previous_height = ?, previous_original_bytes = ?, \
             previous_first_frame_only = ?, previous_bytes = ?, replaced_at = ? WHERE id = ? AND customer_id = ?",
        )
        .bind(previous.0)
        .bind(previous.1)
        .bind(previous.2)
        .bind(previous.3)
        .bind(previous.4)
        .bind(previous.5)
        .bind(current.0)
        .bind(current.1)
        .bind(current.2)
        .bind(current.3)
        .bind(current.4)
        .bind(current.5)
        .bind(now.naive_utc())
        .bind(id)
        .bind(self.mandant())
        .execute(&mut *tx)
        .await?;
        self.retest_drafts(&mut tx, &m.token).await?;
        tx.commit().await?;
        self.medium(id).await
    }

    /// A used medium needs `confirm`: the image then disappears from those mails.
    pub async fn delete_medium(
        &self,
        id: u64,
        confirm: bool,
        edit: &Scope,
    ) -> Result<Medium, Refusal> {
        let m = self.medium(id).await?;
        let uses = self.changeable(&m.token, edit).await?;
        if !uses.is_empty() && !confirm {
            return Err(Refusal::Confirm(uses));
        }
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM media WHERE id = ? AND customer_id = ?")
            .bind(id)
            .bind(self.mandant())
            .execute(&mut *tx)
            .await?;
        // Otherwise the next start would bring a moved photo back.
        sqlx::query("DELETE FROM fotos WHERE token = ?")
            .bind(&m.token)
            .execute(&mut *tx)
            .await?;
        // The row is gone; a storage that keeps the bytes elsewhere drops them here.
        let storage = self.media_storage();
        storage.remove(&mut tx, id, Slot::Current).await?;
        storage.remove(&mut tx, id, Slot::Previous).await?;
        self.retest_drafts(&mut tx, &m.token).await?;
        tx.commit().await?;
        Ok(m)
    }

    /// Copies photos that only the table `fotos` knows: at the update, and those the previous image stored after a
    /// way back to it. Their links keep working.
    pub async fn adopt_photos(&self) -> Result<u64, sqlx::Error> {
        let r = sqlx::query(
            // The old table lives in the database, so the bytes are copied within it (storage "db").
            "INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, bytes, data, \
             created_at) SELECT f.mandant_id, f.token, CONCAT('foto-', f.id, '.jpg'), 'image/jpeg', f.breite, \
             f.hoehe, LENGTH(f.daten), LENGTH(f.daten), f.daten, f.created_at FROM fotos f \
             WHERE NOT EXISTS (SELECT 1 FROM media m WHERE m.token = CONVERT(f.token USING ascii))",
        )
        .execute(self.pool())
        .await?;
        Ok(r.rows_affected())
    }

    /// Stores the sizes again where an older image wrote bytes without them (after a way back). Columns without bytes
    /// keep their size, as another storage holds them.
    pub async fn repair_media_sizes(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE media SET bytes = COALESCE(LENGTH(data), bytes), \
             previous_bytes = COALESCE(LENGTH(previous_data), previous_bytes)",
        )
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Drops previous versions older than [`PREVIOUS_DAYS`] days.
    pub async fn purge_previous_media(&self, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
        let limit = (now - chrono::Duration::days(PREVIOUS_DAYS)).naive_utc();
        // Locked until the commit: a version that a replace renews meanwhile is left alone.
        let mut tx = self.pool().begin().await?;
        let ids: Vec<u64> =
            sqlx::query_scalar("SELECT id FROM media WHERE replaced_at < ? FOR UPDATE")
                .bind(limit)
                .fetch_all(&mut *tx)
                .await?;
        let storage = self.media_storage();
        for id in ids {
            storage.remove(&mut tx, id, Slot::Previous).await?;
        }
        let r = sqlx::query(
            "UPDATE media SET previous_mime = NULL, previous_width = NULL, previous_height = NULL, \
             previous_original_bytes = NULL, previous_first_frame_only = NULL, previous_bytes = NULL, \
             replaced_at = NULL WHERE replaced_at < ?",
        )
        .bind(limit)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(r.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn html_with_half_width_and_escaped_description() {
        let h = super::html(
            "https://n.example.test/media/a/a.jpg",
            "Team & \"wir\"",
            1200,
            1800,
        );
        assert!(h.contains("width=\"600\" height=\"900\""), "{h}");
        assert!(h.contains("alt=\"Team &amp; &quot;wir&quot;\""), "{h}");
        let small = super::html("https://n.example.test/media/b/b.jpg", "x", 400, 300);
        assert!(small.contains("width=\"400\" height=\"300\""), "{small}");
    }

    #[test]
    fn link_names() {
        for (file, mime, name) in [
            ("Wartezimmer Neu.JPG", "image/jpeg", "wartezimmer-neu.jpg"),
            (
                "Öffnungs-Zeiten (2).png",
                "image/png",
                "oeffnungs-zeiten-2.png",
            ),
            ("../../etc/passwd", "image/jpeg", "passwd.jpg"),
            ("😀.gif", "image/gif", "bild.gif"),
        ] {
            assert_eq!(super::link_name(file, mime), name, "{file}");
        }
    }

    /// Mails and drafts written before the paths became English contain `/fotos/…`.
    #[test]
    fn photo_links_stored_under_the_former_path_keep_working() {
        let system = "https://sys.example.test";
        let token = "A".repeat(43);
        let source = format!("<img src=\"{system}/fotos/{token}.jpg\">");
        assert_eq!(
            super::rewrite_media_links(&source, system, "https://news.example.test", true),
            format!("<img src=\"https://news.example.test/fotos/{token}.jpg\">")
        );
        let page = "https://www.example.test/newsletter.php";
        assert_eq!(
            super::rewrite_media_links(&source, system, page, false),
            format!("<img src=\"{page}?action=photo&id={token}\">")
        );
        assert!(super::images_allowed(
            "<img src=\"http://localhost:8080/fotos/a.jpg\">",
            "http://localhost:8080"
        ));
    }

    #[test]
    fn media_links_follow_the_customer_address() {
        let system = "https://sys.example.test";
        let token = "A".repeat(43);
        let source = format!(
            "<img src=\"{system}/photos/{token}.jpg\"><img src=\"{system}/media/{token}/logo.png\"> \
             {system}/media/{token}/logo.png. {system}/unsubscribe"
        );
        // Own subdomain: same path on the customer's host.
        assert_eq!(
            super::rewrite_media_links(&source, system, "https://news.example.test", true),
            source
                .replace(
                    &format!("{system}/photos"),
                    "https://news.example.test/photos"
                )
                .replace(
                    &format!("{system}/media"),
                    "https://news.example.test/media"
                )
        );
        // Page on the website (way A): the page serves the image; `&` is escaped inside HTML.
        let page = "https://www.example.test/newsletter.php";
        for (html, amp) in [(true, "&amp;"), (false, "&")] {
            let url = format!("{page}?action=photo{amp}id={token}");
            assert_eq!(
                super::rewrite_media_links(&source, system, page, html),
                format!("<img src=\"{url}\"><img src=\"{url}\"> {url}. {system}/unsubscribe")
            );
        }
        // System address: nothing changes.
        assert_eq!(
            super::rewrite_media_links(&source, system, &format!("{system}/c/x"), true),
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
            r#"<img src="https://sys.example.test/photos/a.jpg">"#,
            r#"<img src="https://sys.example.test/media/a/a.jpg">"#,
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
        // Own media also on a test installation without https.
        assert!(super::images_allowed(
            r#"<img src="http://127.0.0.1:8080/media/a/a.jpg">"#,
            "http://127.0.0.1:8080"
        ));
    }

    #[test]
    fn sources_as_origins() {
        assert_eq!(
            super::sources(" https://chat.example.test/pfad , http://127.0.0.1:8080").unwrap(),
            vec!["https://chat.example.test", "http://127.0.0.1:8080"]
        );
        assert!(super::sources("ftp://x.example.test").is_err());
        assert!(super::sources("").unwrap().is_empty());
    }
}

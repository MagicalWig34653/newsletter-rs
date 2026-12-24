//! Look of the administration (card 792E646C): name, logo, symbol and colour for the whole installation, used by the
//! sign-in page, the sidebar, the browser tab and the installed app. Without an entry the program's own marks stay.

use crate::store::{Store, StoreError};
use base64::Engine;
use chrono::{DateTime, Utc};
use image::ImageFormat;
use serde::{Deserialize, Serialize};

/// Longest name: it has to fit the sidebar and the home screen.
const MAX_NAME: usize = 40;
/// Smallest and largest edge of the symbol in pixels.
const SYMBOL_EDGE: (u32, u32) = (180, 512);
/// Widest stored logo.
const LOGO_WIDTH: u32 = 640;

#[derive(Debug, Clone, Default, Serialize)]
pub struct AdminLook {
    pub name: Option<String>,
    pub color: Option<String>,
    pub has_logo: bool,
    pub has_symbol: bool,
}

/// Change of the look. A missing field stays; an empty one returns to the program's own.
#[derive(Debug, Default, Deserialize)]
pub struct Change {
    pub name: Option<String>,
    pub color: Option<String>,
    /// Image file as base64.
    pub logo: Option<String>,
    /// Square image file as base64.
    pub symbol: Option<String>,
    /// Image from "Medien" to take a copy of, instead of `logo`.
    pub logo_media_id: Option<u64>,
    /// Image from "Medien" to take a copy of, instead of `symbol`.
    pub symbol_media_id: Option<u64>,
    /// Everything back to the program's own, before the other fields apply.
    #[serde(default)]
    pub reset: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Picture {
    Logo,
    Symbol,
}

impl Picture {
    fn columns(self) -> (&'static str, &'static str) {
        match self {
            Picture::Logo => ("logo_mime", "logo"),
            Picture::Symbol => ("symbol_mime", "symbol"),
        }
    }
}

type Stored = Option<(String, Vec<u8>)>;

pub async fn load(st: &Store) -> Result<AdminLook, StoreError> {
    let row: Option<(Option<String>, Option<String>, bool, bool)> = sqlx::query_as(
        "SELECT name, color, logo IS NOT NULL, symbol IS NOT NULL FROM admin_branding WHERE id = 1",
    )
    .fetch_optional(st.pool())
    .await?;
    Ok(
        row.map_or_else(AdminLook::default, |(name, color, has_logo, has_symbol)| {
            AdminLook {
                name,
                color,
                has_logo,
                has_symbol,
            }
        }),
    )
}

pub async fn picture(st: &Store, which: Picture) -> Result<Stored, StoreError> {
    let (mime, data) = which.columns();
    let q =
        format!("SELECT {mime}, {data} FROM admin_branding WHERE id = 1 AND {data} IS NOT NULL");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
        .fetch_optional(st.pool())
        .await?)
}

/// The uploaded file, turned, reduced and without metadata (the same way "Medien" stores images).
fn decode(field: &str, bytes: &[u8]) -> Result<crate::media::Processed, String> {
    crate::media::process(bytes).map_err(|e| format!("{field}: {e}"))
}

fn png(field: &str, p: &crate::media::Processed, width: u32) -> Result<Vec<u8>, String> {
    let unreadable = |_| format!("{field}: Die Datei ließ sich nicht lesen.");
    let mut image = image::load_from_memory(&p.data).map_err(unreadable)?;
    if image.width() > width {
        image = image.resize(width, u32::MAX, image::imageops::FilterType::Lanczos3);
    }
    let mut out = Vec::new();
    image::DynamicImage::from(image.to_rgba8())
        .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)
        .map_err(unreadable)?;
    Ok(out)
}

fn logo_file(data: &[u8]) -> Result<Vec<u8>, String> {
    png("Logo", &decode("Logo", data)?, LOGO_WIDTH)
}

fn symbol_file(data: &[u8]) -> Result<Vec<u8>, String> {
    let p = decode("Symbol", data)?;
    if p.width != p.height || p.width < SYMBOL_EDGE.0 {
        return Err(format!(
            "Symbol: bitte ein quadratisches Bild ab {} Pixel (dieses hat {} × {}).",
            SYMBOL_EDGE.0, p.width, p.height
        ));
    }
    png("Symbol", &p, SYMBOL_EDGE.1)
}

/// The new image of a field: `None` keeps the stored one, `Some(None)` removes it. It comes as base64 or as a copy of
/// an image of `media`, so it stays when that image is deleted there.
async fn image_change(
    media: &Store,
    field: &str,
    data: Option<&str>,
    medium: Option<u64>,
    make: fn(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<Option<Option<Vec<u8>>>, StoreError> {
    let bytes = match (data, medium) {
        (None, None) => return Ok(None),
        (Some(""), None) => return Ok(Some(None)),
        (Some(data), None) => base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .map_err(|_| StoreError::State(format!("{field}: Die Datei ließ sich nicht lesen.")))?,
        (None, Some(id)) => medium_bytes(media, id).await?.ok_or_else(|| {
            StoreError::State(format!(
                "{field}: Dieses Bild gibt es in den Medien dieses Newsletters nicht."
            ))
        })?,
        (Some(_), Some(_)) => {
            return Err(StoreError::State(format!(
                "{field}: bitte nur eine Datei oder ein Bild aus „Medien“ angeben."
            )));
        }
    };
    make(&bytes)
        .map(|f| Some(Some(f)))
        .map_err(StoreError::State)
}

/// The file of an image of this newsletter's "Medien"; `None` if it has no such image.
async fn medium_bytes(st: &Store, id: u64) -> Result<Option<Vec<u8>>, StoreError> {
    let medium = match st.medium(id).await {
        Ok(m) => m,
        Err(crate::media::Refusal::Database(e)) => return Err(e.into()),
        Err(_) => return Ok(None),
    };
    Ok(st
        .public_medium(&medium.token)
        .await?
        .map(|(_, bytes)| bytes))
}

/// Checks and stores a change. The error text is for the person and starts with the field. `media` is the newsletter
/// whose "Medien" an image may be taken from.
pub async fn save(
    st: &Store,
    media: &Store,
    change: &Change,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = change.name.as_deref().map(str::trim);
    if let Some(n) = name
        && (n.chars().count() > MAX_NAME || n.chars().any(char::is_control))
    {
        return Err(StoreError::State(format!(
            "Name: bitte eine Zeile mit höchstens {MAX_NAME} Zeichen."
        )));
    }
    let color = change
        .color
        .as_deref()
        .map(|c| c.trim().to_ascii_lowercase());
    if let Some(c) = &color
        && !c.is_empty()
        && crate::theme::parse_hex(c).is_none()
    {
        return Err(StoreError::State(
            "Farbe: bitte in der Form #0054a3.".into(),
        ));
    }
    let logo = image_change(
        media,
        "Logo",
        change.logo.as_deref(),
        change.logo_media_id,
        logo_file,
    )
    .await?;
    let symbol = image_change(
        media,
        "Symbol",
        change.symbol.as_deref(),
        change.symbol_media_id,
        symbol_file,
    )
    .await?;

    let mut changed = Vec::new();
    let mut tx = st.pool().begin().await?;
    if change.reset {
        sqlx::query("DELETE FROM admin_branding WHERE id = 1")
            .execute(&mut *tx)
            .await?;
        changed.push("zurückgesetzt");
    }
    sqlx::query("INSERT IGNORE INTO admin_branding (id) VALUES (1)")
        .execute(&mut *tx)
        .await?;
    for (column, label, value) in [
        ("name", "Name", name.map(str::to_string)),
        ("color", "Farbe", color),
    ] {
        let Some(value) = value else { continue };
        let q = format!("UPDATE admin_branding SET {column} = NULLIF(?, '') WHERE id = 1");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(value)
            .execute(&mut *tx)
            .await?;
        changed.push(label);
    }
    for (which, label, value) in [
        (Picture::Logo, "Logo", logo),
        (Picture::Symbol, "Symbol", symbol),
    ] {
        let Some(value) = value else { continue };
        let (mime, data) = which.columns();
        let q = format!("UPDATE admin_branding SET {mime} = ?, {data} = ? WHERE id = 1");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(value.as_ref().map(|_| "image/png"))
            .bind(value)
            .execute(&mut *tx)
            .await?;
        changed.push(label);
    }
    if changed.is_empty() {
        return Ok(());
    }
    crate::benutzer::protokollieren(
        &mut *tx,
        st.mandant(),
        by,
        way,
        "installation.einstellungen",
        ("installation", None),
        &format!("Aussehen der Verwaltung: {}", changed.join(", ")),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::DynamicImage::new_rgb8(w, h)
            .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn symbol_must_be_square_and_large_enough() {
        assert!(symbol_file(&file(180, 180)).is_ok());
        assert!(symbol_file(&file(120, 120)).unwrap_err().contains("180"));
        assert!(
            symbol_file(&file(400, 200))
                .unwrap_err()
                .contains("quadratisch")
        );
        assert!(symbol_file(b"kein bild").is_err());
        let big = image::load_from_memory(&symbol_file(&file(900, 900)).unwrap()).unwrap();
        assert_eq!((big.width(), big.height()), (512, 512));
    }
}

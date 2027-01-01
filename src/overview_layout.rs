//! The arrangement of the overview: which tiles a person sees per newsletter, in which order and size. The same
//! functions serve the administration and the MCP tool. Warnings are not tiles: they always stay on top.
use crate::permissions::Access;
use crate::store::{Store, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    /// One of four columns.
    S,
    /// Two columns.
    M,
    /// The whole width.
    L,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub id: String,
    pub size: Size,
}

struct Kind {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    /// The right without which the tile does not exist for a person.
    right: &'static str,
    sizes: &'static [Size],
}

const SMALL: &[Size] = &[Size::S, Size::M];
const WIDE: &[Size] = &[Size::M, Size::L];
const ANY: &[Size] = &[Size::S, Size::M, Size::L];

const fn kind(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    right: &'static str,
    sizes: &'static [Size],
) -> Kind {
    Kind {
        id,
        name,
        description,
        right,
        sizes,
    }
}

const READ_CONTACTS: &str = "kontakte.lesen";
const READ_SENDS: &str = "versand.lesen";

/// Every tile there is, in the order of the catalogue.
const CATALOG: &[Kind] = &[
    kind(
        "started_draft",
        "Angefangen",
        "Der zuletzt angefangene Entwurf mit „Weiterschreiben“.",
        "versand.bearbeiten",
        WIDE,
    ),
    kind(
        "subscribed",
        "Angemeldet",
        "Wie viele den Newsletter bekommen.",
        READ_CONTACTS,
        SMALL,
    ),
    kind(
        "pending",
        "Unbestätigt",
        "Wer noch auf die Bestätigung wartet.",
        READ_CONTACTS,
        SMALL,
    ),
    kind(
        "unsubscribed",
        "Abgemeldet",
        "Wer nichts mehr bekommt.",
        READ_CONTACTS,
        SMALL,
    ),
    kind(
        "undeliverable",
        "Unzustellbar",
        "Bei wem die letzte Mail gescheitert ist.",
        READ_CONTACTS,
        SMALL,
    ),
    kind(
        "subscribers_chart",
        "Angemeldete Empfänger",
        "Verlauf der Angemeldeten als Linie.",
        READ_CONTACTS,
        WIDE,
    ),
    kind(
        "changes_chart",
        "Neu und abgemeldet",
        "Anmeldungen und Abmeldungen im Zeitraum.",
        READ_CONTACTS,
        WIDE,
    ),
    kind(
        "sends_chart",
        "Letzte Versände",
        "Zugestellt und gescheitert je Versand.",
        READ_SENDS,
        WIDE,
    ),
    kind(
        "last_send",
        "Letzter Versand",
        "Mit Zustell- und Abmeldequote.",
        READ_SENDS,
        WIDE,
    ),
    kind(
        "running_send",
        "Laufender Versand",
        "Fortschritt und „Anhalten“.",
        READ_SENDS,
        SMALL,
    ),
    kind(
        "drafts",
        "Entwürfe in Arbeit",
        "Wie viele es sind und wie viele zum Senden bereit sind.",
        READ_SENDS,
        SMALL,
    ),
    kind(
        "log",
        "Neueste Einträge im Protokoll",
        "Wer zuletzt was geändert hat.",
        "benutzer.verwalten",
        WIDE,
    ),
    kind(
        "domains",
        "Stand der Domains",
        "Sind die DNS-Einträge der Absender vollständig?",
        "mailserver.verwalten",
        SMALL,
    ),
    kind(
        "sending_today",
        "Heute versendet",
        "Heute versendete Mails und dauerhaft ausgeschlossene Adressen.",
        READ_CONTACTS,
        ANY,
    ),
];

/// Shown until a person changes something: the started newsletter, then the figures, charts and last send.
fn standard() -> Vec<Tile> {
    [
        ("started_draft", Size::L),
        ("subscribed", Size::S),
        ("pending", Size::S),
        ("unsubscribed", Size::S),
        ("undeliverable", Size::S),
        ("subscribers_chart", Size::M),
        ("changes_chart", Size::M),
        ("last_send", Size::L),
        ("sending_today", Size::L),
    ]
    .into_iter()
    .map(|(id, size)| Tile {
        id: id.into(),
        size,
    })
    .collect()
}

fn find(id: &str) -> Option<&'static Kind> {
    CATALOG.iter().find(|k| k.id == id)
}

fn allowed(rights: &Access, id: &str) -> bool {
    find(id).is_some_and(|k| rights.has(k.right))
}

/// The stored arrangement; `None` as long as the person has not changed anything. Unknown tiles are skipped.
async fn stored(store: &Store, user: u64) -> Result<Option<Vec<Tile>>, StoreError> {
    let text: Option<String> = sqlx::query_scalar(
        "SELECT layout FROM overview_layouts WHERE user_id = ? AND mandant_id = ?",
    )
    .bind(user)
    .bind(store.mandant())
    .fetch_optional(store.pool())
    .await?;
    Ok(text.map(|t| {
        serde_json::from_str::<Vec<Value>>(&t)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Tile>(v).ok())
            .filter(|t| find(&t.id).is_some())
            .collect()
    }))
}

fn answer(rights: &Access, stored: Option<Vec<Tile>>) -> Value {
    let customized = stored.is_some();
    let mut tiles = stored.unwrap_or_else(standard);
    tiles.retain(|t| allowed(rights, &t.id));
    let catalog: Vec<Value> = CATALOG
        .iter()
        .filter(|k| rights.has(k.right))
        .map(
            |k| json!({"id": k.id, "name": k.name, "description": k.description, "sizes": k.sizes}),
        )
        .collect();
    json!({"tiles": tiles, "customized": customized, "catalog": catalog})
}

/// The person's own arrangement at the store's newsletter, with the tiles they may add.
pub async fn read(store: &Store, user: u64, rights: &Access) -> Result<Value, StoreError> {
    Ok(answer(rights, stored(store, user).await?))
}

/// Checks a wanted arrangement; the error says what is wrong in the person's words.
pub fn parse(rights: &Access, tiles: &Value) -> Result<Vec<Tile>, String> {
    let tiles: Vec<Tile> = serde_json::from_value(tiles.clone())
        .map_err(|_| "Jede Kachel braucht id und size (s, m oder l).".to_string())?;
    for (i, tile) in tiles.iter().enumerate() {
        let Some(kind) = find(&tile.id).filter(|k| rights.has(k.right)) else {
            return Err(format!("Die Kachel „{}“ gibt es nicht.", tile.id));
        };
        if !kind.sizes.contains(&tile.size) {
            return Err(format!("„{}“ gibt es nicht in dieser Größe.", kind.name));
        }
        if tiles[..i].iter().any(|t| t.id == tile.id) {
            return Err(format!("„{}“ steht doppelt in der Liste.", kind.name));
        }
    }
    Ok(tiles)
}

/// Saves what the person arranged. Tiles they may not see at the moment stay at their place and come back with
/// the right.
pub async fn save(
    store: &Store,
    user: u64,
    rights: &Access,
    mut tiles: Vec<Tile>,
) -> Result<Value, StoreError> {
    let before = stored(store, user).await?.unwrap_or_else(standard);
    for (i, hidden) in before.into_iter().enumerate() {
        if !allowed(rights, &hidden.id) {
            tiles.insert(i.min(tiles.len()), hidden);
        }
    }
    let text = serde_json::to_string(&tiles).expect("tiles are plain data");
    sqlx::query(
        "INSERT INTO overview_layouts (user_id, mandant_id, layout) VALUES (?, ?, ?) \
         ON DUPLICATE KEY UPDATE layout = VALUES(layout)",
    )
    .bind(user)
    .bind(store.mandant())
    .bind(text)
    .execute(store.pool())
    .await?;
    Ok(answer(rights, Some(tiles)))
}

/// Back to the standard.
pub async fn reset(store: &Store, user: u64, rights: &Access) -> Result<Value, StoreError> {
    sqlx::query("DELETE FROM overview_layouts WHERE user_id = ? AND mandant_id = ?")
        .bind(user)
        .bind(store.mandant())
        .execute(store.pool())
        .await?;
    Ok(answer(rights, None))
}

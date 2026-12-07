//! Benutzer der Verwalter-Oberfläche und des Remote-MCP: Gruppen, Rechte, Sitzungen, Einrichtungslinks und
//! Protokoll (Konzept 2.3). Gemeinsame Basis für Browser-Anmeldung und OAuth: ein Benutzer, seine Passkeys
//! (`crate::passkey`). Ein Passwort gibt es nicht (Entscheidung 4.12.).
//!
//! Rechte sind eine feste Liste im Programm ([`RECHTE`]); welche Gruppe welches Recht hat, steht in der
//! Datenbank. Ohne Gruppe darf ein Benutzer nichts, ein gesperrter Benutzer ebenfalls nichts. Der letzte
//! aktive Benutzer mit `benutzer.verwalten` lässt sich weder sperren noch entrechten.

use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use sqlx::Row;

/// Feste Liste der Rechte mit dem Namen, den die Oberfläche zeigt (Alltagssprache, die einzige
/// Quelle für diese Namen; Konto und „Gruppen und Rechte“ lesen sie vom Server).
pub const RECHTE: &[(&str, &str)] = &[
    ("kontakte.lesen", "Empfänger und Übersicht ansehen"),
    (
        "kontakte.anlegen",
        "Empfänger hinzufügen (sie bekommen eine Bestätigungs-Mail)",
    ),
    (
        "kontakte.aendern",
        "Adresse eines Empfängers ändern (mit Bestätigungs-Mail)",
    ),
    ("kontakte.abmelden", "Empfänger abmelden"),
    (
        "kontakte.export",
        "Empfängerliste als Tabelle herunterladen",
    ),
    ("import.ausfuehren", "Adressen aus Mailchimp übernehmen"),
    ("versand.lesen", "Newsletter und Berichte ansehen"),
    (
        "versand.bearbeiten",
        "Newsletter schreiben und Test-Mails an sich schicken",
    ),
    (
        "versand.freigeben",
        "Newsletter freigeben, anhalten und fortsetzen",
    ),
    (
        "assistent.lesen",
        "Im Chat: Berichte und bisherige Newsletter abfragen",
    ),
    (
        "assistent.versenden",
        "Im Chat: Newsletter schreiben, testen, freigeben und anhalten, Adressen übernehmen",
    ),
    (
        "benutzer.verwalten",
        "Personen einladen, sperren und Gruppen zuweisen",
    ),
    (
        "gruppen.verwalten",
        "Gruppen anlegen und ihre Rechte festlegen",
    ),
    (
        "mailserver.verwalten",
        "Mailserver und Absender einrichten, Test-Mails darüber schicken",
    ),
    ("einstellungen.lesen", "Einstellungen ansehen"),
];

/// Gültigkeit eines Einrichtungslinks vom Server (`newsletter benutzer anlegen`) und eines selbst
/// angeforderten Wiederherstellungslinks.
pub fn link_ttl() -> Duration {
    Duration::minutes(60)
}

/// Gültigkeit einer Einladung aus der Oberfläche (die Person liest die Mail vielleicht erst später).
pub fn einladung_ttl() -> Duration {
    Duration::hours(48)
}

/// Sitzung endet nach so langer Untätigkeit.
pub fn sitzung_leerlauf() -> Duration {
    Duration::minutes(30)
}

/// Sitzung endet spätestens nach dieser Zeit.
pub fn sitzung_hoechstens() -> Duration {
    Duration::hours(12)
}

pub fn ist_recht(r: &str) -> bool {
    RECHTE.iter().any(|(n, _)| *n == r)
}

/// Ein Benutzer ohne Passwort-Hash.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Benutzer {
    pub id: u64,
    pub email: String,
    pub name: String,
    pub gesperrt: bool,
    pub letzte_anmeldung: Option<NaiveDateTime>,
    pub angelegt: NaiveDateTime,
    /// Hat mindestens einen Passkey (sonst wartet die Einladung).
    pub eingerichtet: bool,
    pub gruppen: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Gruppe {
    pub id: u64,
    pub name: String,
    pub beschreibung: String,
    pub rechte: Vec<String>,
    pub mitglieder: u64,
}

/// Gültige Sitzung mit Benutzer, Rechten und CSRF-Token.
#[derive(Debug, Clone)]
pub struct Sitzung {
    pub benutzer: Benutzer,
    pub rechte: Vec<String>,
    pub csrf: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Protokollzeile {
    pub at: NaiveDateTime,
    pub user_id: Option<u64>,
    pub benutzer: Option<String>,
    pub actor: String,
    pub action: String,
    pub object_type: String,
    pub object_id: Option<u64>,
    /// Erkennbarer Name des Objekts (Name, Gruppe, Betreff); bei Empfängern nie die Adresse.
    pub objekt: Option<String>,
    pub details: String,
}

const SELECT_BENUTZER: &str = "SELECT u.id, u.email, u.name, u.disabled_at IS NOT NULL AS gesperrt, u.last_login_at, \
     u.created_at, EXISTS (SELECT 1 FROM passkeys p WHERE p.user_id = u.id) AS gesetzt, \
     COALESCE((SELECT GROUP_CONCAT(g.name ORDER BY g.name SEPARATOR '\\n') FROM user_group_members m \
       JOIN user_groups g ON g.id = m.group_id WHERE m.user_id = u.id), '') AS gruppen FROM users u";

fn benutzer_aus(r: &sqlx::mysql::MySqlRow) -> Benutzer {
    let gruppen: String = r.get("gruppen");
    Benutzer {
        id: r.get("id"),
        email: r.get("email"),
        name: r.get("name"),
        gesperrt: r.get::<i64, _>("gesperrt") != 0,
        letzte_anmeldung: r.get("last_login_at"),
        angelegt: r.get("created_at"),
        eingerichtet: r.get::<i64, _>("gesetzt") != 0,
        gruppen: gruppen
            .split('\n')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
    }
}

/// Alle Benutzer, nach Name.
pub async fn liste(st: &Store) -> Result<Vec<Benutzer>, StoreError> {
    let q = format!("{SELECT_BENUTZER} ORDER BY u.name, u.id");
    let rows = sqlx::query(sqlx::AssertSqlSafe(q))
        .fetch_all(st.pool())
        .await?;
    Ok(rows.iter().map(benutzer_aus).collect())
}

pub async fn benutzer(st: &Store, id: u64) -> Result<Benutzer, StoreError> {
    let q = format!("{SELECT_BENUTZER} WHERE u.id = ?");
    let r = sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(id)
        .fetch_optional(st.pool())
        .await?
        .ok_or(StoreError::NotFound)?;
    Ok(benutzer_aus(&r))
}

/// Rechte eines Benutzers (leer, wenn gesperrt oder ohne Gruppe), sortiert.
pub async fn rechte(st: &Store, user_id: u64) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT r.`right` FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_group_rights r ON r.group_id = m.group_id WHERE u.id = ? AND u.disabled_at IS NULL \
         ORDER BY r.`right`",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?)
}

/// Gibt es den Benutzer und ist er nicht gesperrt?
pub async fn aktiv(st: &Store, user_id: u64) -> Result<bool, StoreError> {
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ? AND disabled_at IS NULL")
            .bind(user_id)
            .fetch_one(st.pool())
            .await?;
    Ok(n > 0)
}

async fn verwalter_zahl(tx: &mut sqlx::Transaction<'_, sqlx::MySql>) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(DISTINCT u.id) FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_group_rights r ON r.group_id = m.group_id \
         WHERE u.disabled_at IS NULL AND r.`right` = 'benutzer.verwalten'",
    )
    .fetch_one(&mut **tx)
    .await?)
}

const LETZTER: &str = "Das geht nicht: Danach gäbe es niemanden mehr, der Benutzer verwalten darf.";
const SELBST: &str = "Das geht nicht: Sich selbst kann man nicht sperren.";

/// Aktive Benutzer mit `benutzer.verwalten`, aufsteigend.
pub async fn verwalter_ids(st: &Store) -> Result<Vec<u64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT u.id FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_group_rights r ON r.group_id = m.group_id \
         WHERE u.disabled_at IS NULL AND r.`right` = 'benutzer.verwalten' ORDER BY u.id",
    )
    .fetch_all(st.pool())
    .await?)
}

/// Sperrt Änderungen an Benutzern und Gruppen gegeneinander (eine Zeile reicht als Riegel).
async fn riegel(tx: &mut sqlx::Transaction<'_, sqlx::MySql>) -> Result<(), StoreError> {
    sqlx::query("SELECT id FROM user_groups ORDER BY id LIMIT 1 FOR UPDATE")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Schließt eine Änderung ab, wenn danach noch ein aktiver Verwalter übrig ist.
async fn mit_verwalter(mut tx: sqlx::Transaction<'_, sqlx::MySql>) -> Result<(), StoreError> {
    if verwalter_zahl(&mut tx).await? == 0 {
        tx.rollback().await?;
        return Err(StoreError::State(LETZTER.into()));
    }
    tx.commit().await?;
    Ok(())
}

/// Schreibt eine Zeile ins Protokoll. `details` darf keine Adressen enthalten.
pub async fn protokollieren<'e, E: sqlx::MySqlExecutor<'e>>(
    ex: E,
    user_id: Option<u64>,
    actor: &str,
    action: &str,
    object: (&str, Option<u64>),
    details: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO audit_log (at, user_id, actor, action, object_type, object_id, details) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(millis(now))
    .bind(user_id)
    .bind(actor)
    .bind(action)
    .bind(object.0)
    .bind(object.1)
    .bind(details.chars().take(1000).collect::<String>())
    .execute(ex)
    .await?;
    Ok(())
}

/// Letzte Protokollzeilen, neueste zuerst.
pub async fn protokoll(st: &Store, limit: u32) -> Result<Vec<Protokollzeile>, StoreError> {
    let rows = sqlx::query(
        "SELECT a.at, a.user_id, u.name, a.actor, a.action, a.object_type, a.object_id, a.details, \
         CASE a.object_type WHEN 'user' THEN ou.name WHEN 'group' THEN og.name WHEN 'campaign' THEN oc.subject END \
         FROM audit_log a LEFT JOIN users u ON u.id = a.user_id \
         LEFT JOIN users ou ON a.object_type = 'user' AND ou.id = a.object_id \
         LEFT JOIN user_groups og ON a.object_type = 'group' AND og.id = a.object_id \
         LEFT JOIN campaigns oc ON a.object_type = 'campaign' AND oc.id = a.object_id \
         ORDER BY a.id DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(st.pool())
    .await?;
    Ok(rows
        .iter()
        .map(|r| Protokollzeile {
            at: r.get(0),
            user_id: r.get(1),
            benutzer: r.get(2),
            actor: r.get(3),
            action: r.get(4),
            object_type: r.get(5),
            object_id: r.get(6),
            objekt: r.get(8),
            details: r.get(7),
        })
        .collect())
}

async fn gruppen_ids(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    namen: &[&str],
) -> Result<Vec<u64>, StoreError> {
    let mut ids = Vec::new();
    for n in namen {
        let id: Option<u64> = sqlx::query_scalar("SELECT id FROM user_groups WHERE name = ?")
            .bind(n)
            .fetch_optional(&mut **tx)
            .await?;
        ids.push(id.ok_or_else(|| StoreError::State(format!("Gruppe „{n}“ gibt es nicht.")))?);
    }
    Ok(ids)
}

async fn mitgliedschaft(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    namen: &[&str],
) -> Result<(), StoreError> {
    let ids = gruppen_ids(tx, namen).await?;
    sqlx::query("DELETE FROM user_group_members WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    for g in ids {
        sqlx::query("INSERT IGNORE INTO user_group_members (user_id, group_id) VALUES (?, ?)")
            .bind(user_id)
            .bind(g)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

fn doppelt(e: sqlx::Error) -> StoreError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            StoreError::State("Diese Adresse hat schon einen Zugang.".into())
        }
        _ => StoreError::Db(e),
    }
}

async fn link_eintragen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    ip: Option<&str>,
    ttl: Duration,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let token = crate::links::new_token();
    sqlx::query(
        "INSERT INTO setup_links (user_id, token_hash, expires_at, requested_ip) VALUES (?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .bind(millis(now + ttl))
    .bind(ip)
    .execute(&mut **tx)
    .await?;
    Ok(token)
}

/// Legt einen Benutzer an und liefert ID und das Token seines Einrichtungslinks (`ttl`: [`link_ttl`]
/// vom Server, [`einladung_ttl`] aus der Oberfläche). Über den Link registriert die Person ihren Passkey.
pub async fn anlegen(
    st: &Store,
    email: &str,
    name: &str,
    gruppen: &[&str],
    von: Option<u64>,
    ttl: Duration,
    now: DateTime<Utc>,
) -> Result<(u64, String), StoreError> {
    let email = crate::web::normalize_email(email)
        .ok_or_else(|| StoreError::State("Bitte eine gültige E-Mail-Adresse eingeben.".into()))?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let id =
        sqlx::query("INSERT INTO users (email, name, created_by, created_at) VALUES (?, ?, ?, ?)")
            .bind(&email)
            .bind(name)
            .bind(von)
            .bind(millis(now))
            .execute(&mut *tx)
            .await
            .map_err(doppelt)?
            .last_insert_id();
    mitgliedschaft(&mut tx, id, gruppen).await?;
    let token = link_eintragen(&mut tx, id, None, ttl, now).await?;
    let det = format!("Gruppen: {}", gruppen.join(", "));
    protokollieren(
        &mut *tx,
        von,
        if von.is_some() { "web" } else { "cli" },
        "benutzer.anlegen",
        ("user", Some(id)),
        &det,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok((id, token))
}

/// Sperrt einen Benutzer und beendet seine Sitzungen.
pub async fn sperren(
    st: &Store,
    id: u64,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if von == Some(id) {
        return Err(StoreError::State(SELBST.into()));
    }
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let n = sqlx::query("UPDATE users SET disabled_at = ? WHERE id = ? AND disabled_at IS NULL")
        .bind(millis(now))
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(StoreError::NotFound);
    }
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    protokollieren(
        &mut *tx,
        von,
        "web",
        "benutzer.sperren",
        ("user", Some(id)),
        "",
        now,
    )
    .await?;
    mit_verwalter(tx).await
}

/// Hebt die Sperre auf.
pub async fn entsperren(
    st: &Store,
    id: u64,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let n =
        sqlx::query("UPDATE users SET disabled_at = NULL WHERE id = ? AND disabled_at IS NOT NULL")
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if n == 0 {
        return Err(StoreError::NotFound);
    }
    protokollieren(
        &mut *tx,
        von,
        "web",
        "benutzer.entsperren",
        ("user", Some(id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Setzt die Gruppen eines Benutzers.
pub async fn gruppen_setzen(
    st: &Store,
    id: u64,
    gruppen: &[&str],
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let da: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    mitgliedschaft(&mut tx, id, gruppen).await?;
    let det = format!("Gruppen: {}", gruppen.join(", "));
    protokollieren(
        &mut *tx,
        von,
        "web",
        "benutzer.gruppen",
        ("user", Some(id)),
        &det,
        now,
    )
    .await?;
    mit_verwalter(tx).await
}

/// Alle Gruppen mit Rechten und Mitgliederzahl, nach Name.
pub async fn gruppen(st: &Store) -> Result<Vec<Gruppe>, StoreError> {
    let rows: Vec<(u64, String, String, i64)> = sqlx::query_as(
        "SELECT g.id, g.name, g.description, (SELECT COUNT(*) FROM user_group_members m WHERE m.group_id = g.id) \
         FROM user_groups g ORDER BY g.name",
    )
    .fetch_all(st.pool())
    .await?;
    let rechte: Vec<(u64, String)> =
        sqlx::query_as("SELECT group_id, `right` FROM user_group_rights ORDER BY `right`")
            .fetch_all(st.pool())
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, beschreibung, n)| Gruppe {
            id,
            name,
            beschreibung,
            rechte: rechte
                .iter()
                .filter(|(g, _)| *g == id)
                .map(|(_, r)| r.clone())
                .collect(),
            mitglieder: n as u64,
        })
        .collect())
}

fn rechte_pruefen(rechte: &[&str]) -> Result<(), StoreError> {
    match rechte.iter().find(|r| !ist_recht(r)) {
        Some(r) => Err(StoreError::State(format!("Unbekanntes Recht: {r}"))),
        None => Ok(()),
    }
}

async fn rechte_schreiben(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    gid: u64,
    rechte: &[&str],
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM user_group_rights WHERE group_id = ?")
        .bind(gid)
        .execute(&mut **tx)
        .await?;
    for r in rechte {
        sqlx::query("INSERT IGNORE INTO user_group_rights (group_id, `right`) VALUES (?, ?)")
            .bind(gid)
            .bind(r)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Legt eine Gruppe an.
pub async fn gruppe_anlegen(
    st: &Store,
    name: &str,
    beschreibung: &str,
    rechte: &[&str],
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    rechte_pruefen(rechte)?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 64 Zeichen) eingeben.".into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    let gid = sqlx::query("INSERT INTO user_groups (name, description) VALUES (?, ?)")
        .bind(name)
        .bind(beschreibung.trim())
        .execute(&mut *tx)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                StoreError::State("Diese Gruppe gibt es schon.".into())
            }
            _ => StoreError::Db(e),
        })?
        .last_insert_id();
    rechte_schreiben(&mut tx, gid, rechte).await?;
    let det = rechte_text(rechte);
    protokollieren(
        &mut *tx,
        von,
        "web",
        "gruppe.anlegen",
        ("group", Some(gid)),
        &det,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(gid)
}

/// Setzt die Rechte einer Gruppe.
pub async fn gruppe_rechte_setzen(
    st: &Store,
    gid: u64,
    rechte: &[&str],
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    rechte_pruefen(rechte)?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let da: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE id = ?")
        .bind(gid)
        .fetch_one(&mut *tx)
        .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    rechte_schreiben(&mut tx, gid, rechte).await?;
    let det = rechte_text(rechte);
    protokollieren(
        &mut *tx,
        von,
        "web",
        "gruppe.rechte",
        ("group", Some(gid)),
        &det,
        now,
    )
    .await?;
    mit_verwalter(tx).await
}

/// Neue Sitzung; liefert Cookie-Token und CSRF-Token.
pub async fn sitzung_anlegen(
    st: &Store,
    user_id: u64,
    ip: &str,
    now: DateTime<Utc>,
) -> Result<(String, String), StoreError> {
    let token = crate::links::new_token();
    let csrf = crate::links::new_token();
    let mut tx = st.pool().begin().await?;
    // Abgelaufene Sitzungen nebenbei entfernen.
    sqlx::query("DELETE FROM sessions WHERE expires_at < ? LIMIT 100")
        .bind(millis(now))
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, csrf, created_at, last_seen, expires_at, ip) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .bind(&csrf)
    .bind(millis(now))
    .bind(millis(now))
    .bind(millis(now + sitzung_hoechstens()))
    .bind(ip)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE users SET last_login_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((token, csrf))
}

/// Liest eine Sitzung und verlängert den Leerlauf. `None`, wenn unbekannt, abgelaufen oder gesperrt.
pub async fn sitzung(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<Option<Sitzung>, StoreError> {
    if token.is_empty() {
        return Ok(None);
    }
    let row: Option<(u64, u64, String, NaiveDateTime, NaiveDateTime)> = sqlx::query_as(
        "SELECT s.id, s.user_id, s.csrf, s.last_seen, s.expires_at FROM sessions s \
         JOIN users u ON u.id = s.user_id WHERE s.token_hash = ? AND u.disabled_at IS NULL",
    )
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .fetch_optional(st.pool())
    .await?;
    let Some((sid, uid, csrf, last, exp)) = row else {
        return Ok(None);
    };
    let jetzt = millis(now);
    if jetzt > exp || jetzt - last > sitzung_leerlauf() {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(sid)
            .execute(st.pool())
            .await?;
        return Ok(None);
    }
    sqlx::query("UPDATE sessions SET last_seen = ? WHERE id = ?")
        .bind(jetzt)
        .bind(sid)
        .execute(st.pool())
        .await?;
    Ok(Some(Sitzung {
        benutzer: benutzer(st, uid).await?,
        rechte: rechte(st, uid).await?,
        csrf,
    }))
}

pub async fn sitzung_beenden(st: &Store, token: &str) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(crate::hilfe::sha256_hex(token.as_bytes()))
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Neuer Einrichtungslink für einen aktiven Benutzer (Verwalter schickt ihn erneut, z. B. nach Geräteverlust).
pub async fn link_neu(
    st: &Store,
    user_id: u64,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(Benutzer, String), StoreError> {
    let b = benutzer(st, user_id).await?;
    if b.gesperrt {
        return Err(StoreError::State(
            "Der Zugang ist gesperrt. Bitte erst entsperren.".into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    let token = link_eintragen(&mut tx, user_id, None, einladung_ttl(), now).await?;
    protokollieren(
        &mut *tx,
        von,
        "web",
        "benutzer.link",
        ("user", Some(user_id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok((b, token))
}

/// Fordert selbst einen Wiederherstellungslink an. `None`, wenn es keinen aktiven Benutzer mit der Adresse
/// gibt (die Oberfläche antwortet trotzdem gleich).
pub async fn link_anfordern(
    st: &Store,
    email: &str,
    ip: &str,
    now: DateTime<Utc>,
) -> Result<Option<(Benutzer, String)>, StoreError> {
    let id: Option<u64> =
        sqlx::query_scalar("SELECT id FROM users WHERE email_norm = ? AND disabled_at IS NULL")
            .bind(crate::store::norm_key(email.trim()))
            .fetch_optional(st.pool())
            .await?;
    let Some(id) = id else { return Ok(None) };
    let mut tx = st.pool().begin().await?;
    let token = link_eintragen(&mut tx, id, Some(ip), link_ttl(), now).await?;
    tx.commit().await?;
    Ok(Some((benutzer(st, id).await?, token)))
}

/// Prüft einen Einrichtungslink, ohne ihn zu verbrauchen; liefert Link-ID und Benutzer.
pub async fn link_pruefen(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<(u64, Benutzer), StoreError> {
    let row: Option<(u64, u64, NaiveDateTime)> = sqlx::query_as(
        "SELECT l.id, l.user_id, l.expires_at FROM setup_links l JOIN users u ON u.id = l.user_id \
         WHERE l.token_hash = ? AND l.used_at IS NULL AND u.disabled_at IS NULL",
    )
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .fetch_optional(st.pool())
    .await?;
    match row {
        None => Err(StoreError::NotFound),
        Some((_, _, e)) if millis(now) > e => Err(StoreError::Expired),
        Some((lid, uid, _)) => Ok((lid, benutzer(st, uid).await?)),
    }
}

/// Löst einen Einrichtungslink ein: speichert den geprüften Passkey, verbraucht den Link und beendet
/// alle Sitzungen des Benutzers (wie früher beim Passwort-Reset). Liefert die Benutzer-ID.
pub async fn einrichten(
    st: &Store,
    token: &str,
    neu: &crate::passkey::Neu,
    name: &str,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let row: Option<(u64, u64, NaiveDateTime)> = sqlx::query_as(
        "SELECT l.id, l.user_id, l.expires_at FROM setup_links l JOIN users u ON u.id = l.user_id \
         WHERE l.token_hash = ? AND l.used_at IS NULL AND u.disabled_at IS NULL FOR UPDATE",
    )
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .fetch_optional(&mut *tx)
    .await?;
    let (lid, uid, exp) = row.ok_or(StoreError::NotFound)?;
    if millis(now) > exp {
        return Err(StoreError::Expired);
    }
    if uid != neu.user_id {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE setup_links SET used_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(lid)
        .execute(&mut *tx)
        .await?;
    let pid = crate::passkey::speichern(&mut tx, neu, name, now).await?;
    // Einrichten meldet gleich an: Das ist die erste Benutzung dieses Passkeys.
    sqlx::query("UPDATE passkeys SET last_used_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(pid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    protokollieren(
        &mut *tx,
        Some(uid),
        "web",
        "benutzer.einrichten",
        ("user", Some(uid)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(uid)
}

/// Bereiche, nach denen die Oberfläche die Rechte gliedert (Reihenfolge der Anzeige).
pub const BEREICHE: &[&str] = &["Empfänger", "Newsletter", "Assistent im Chat", "Verwaltung"];

/// Bereich eines Rechts für die Gliederung in der Oberfläche.
pub fn bereich(recht: &str) -> &'static str {
    match recht.split('.').next().unwrap_or_default() {
        "kontakte" | "import" => "Empfänger",
        "versand" => "Newsletter",
        "assistent" => "Assistent im Chat",
        _ => "Verwaltung",
    }
}

/// Name eines Rechts für die Oberfläche (unbekannte bleiben, wie sie sind).
pub fn recht_name(recht: &str) -> &str {
    RECHTE
        .iter()
        .find(|(r, _)| *r == recht)
        .map_or(recht, |(_, b)| b)
}

/// Rechte als Text fürs Protokoll, mit den Namen der Oberfläche.
fn rechte_text(rechte: &[&str]) -> String {
    if rechte.is_empty() {
        return "keine Rechte".into();
    }
    let namen: Vec<&str> = rechte.iter().map(|r| recht_name(r)).collect();
    format!("Rechte: {}", namen.join("; "))
}

/// Rechte mit Namen und Bereich, wie die Oberfläche sie zeigt (in der Reihenfolge von [`RECHTE`]).
pub fn rechte_namen(nur: Option<&[String]>) -> Vec<serde_json::Value> {
    RECHTE
        .iter()
        .filter(|(r, _)| nur.is_none_or(|n| n.iter().any(|x| x == r)))
        .map(|(r, b)| serde_json::json!({"recht": r, "beschreibung": b, "bereich": bereich(r)}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jedes_recht_hat_einen_bereich_der_liste() {
        for (r, _) in RECHTE {
            let b = bereich(r);
            assert!(
                BEREICHE.contains(&b),
                "{r}: Bereich „{b}“ fehlt in BEREICHE"
            );
        }
        for b in BEREICHE {
            assert!(
                RECHTE.iter().any(|(r, _)| bereich(r) == *b),
                "leerer Bereich {b}"
            );
        }
    }

    #[test]
    fn protokoll_nennt_rechte_mit_namen() {
        assert_eq!(
            rechte_text(&["kontakte.lesen", "kontakte.abmelden"]),
            "Rechte: Empfänger und Übersicht ansehen; Empfänger abmelden"
        );
        assert_eq!(rechte_text(&[]), "keine Rechte");
    }

    #[test]
    fn rechte_namen_ohne_technische_begriffe() {
        // Die Kundin sieht nur diese Texte; keine Kennungen, keine Fachwörter.
        for (r, t) in RECHTE {
            assert!(!t.contains('.'), "{r}: {t}");
            for wort in [
                "CSV",
                "Probelauf",
                "Liste der Newsletter",
                "Entwurf, Test-Mail",
            ] {
                assert!(!t.contains(wort), "{r}: „{t}“ enthält „{wort}“");
            }
        }
    }
}

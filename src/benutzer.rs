//! Benutzer der Verwalter-Oberfläche und des Remote-MCP: Gruppen, Rechte, Sitzungen, Passwort-Reset und
//! Protokoll (Konzept 2.3). Gemeinsame Basis für Browser-Anmeldung und OAuth: ein Benutzer, ein Passwort.
//!
//! Rechte sind eine feste Liste im Programm ([`RECHTE`]); welche Gruppe welches Recht hat, steht in der
//! Datenbank. Ohne Gruppe darf ein Benutzer nichts, ein gesperrter Benutzer ebenfalls nichts. Der letzte
//! aktive Benutzer mit `benutzer.verwalten` lässt sich weder sperren noch entrechten.

use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use sqlx::Row;

/// Feste Liste der Rechte mit Beschreibung für die Oberfläche.
pub const RECHTE: &[(&str, &str)] = &[
    ("kontakte.lesen", "Empfänger und Übersicht ansehen"),
    (
        "kontakte.anlegen",
        "Empfänger anlegen (mit Bestätigungs-Mail)",
    ),
    (
        "kontakte.aendern",
        "Adresse eines Empfängers ändern (mit Bestätigungs-Mail)",
    ),
    ("kontakte.abmelden", "Empfänger abmelden"),
    ("kontakte.export", "Empfänger als CSV exportieren"),
    ("versand.lesen", "Versände und Berichte ansehen"),
    (
        "versand.bearbeiten",
        "Entwürfe schreiben und Test-Mails schicken",
    ),
    (
        "versand.freigeben",
        "Versand freigeben, anhalten und fortsetzen",
    ),
    (
        "import.ausfuehren",
        "Import aus Mailchimp (Probelauf und Ausführen)",
    ),
    (
        "benutzer.verwalten",
        "Benutzer anlegen, sperren und Gruppen zuweisen",
    ),
    ("gruppen.verwalten", "Gruppen und ihre Rechte bearbeiten"),
    ("einstellungen.lesen", "Einstellungen ansehen"),
    (
        "assistent.lesen",
        "Assistent: Berichte und Liste der Newsletter",
    ),
    (
        "assistent.versenden",
        "Assistent: Entwurf, Test-Mail, Freigabe, Anhalten, Import",
    ),
];

/// Mindestlänge eines Passworts.
pub const PASSWORT_MIN: usize = 12;

/// Gültigkeit eines Reset- bzw. Einladungslinks.
pub fn reset_ttl() -> Duration {
    Duration::minutes(60)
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
    /// Hat ein Passwort gesetzt (sonst wartet die Einladung).
    pub passwort_gesetzt: bool,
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
    pub details: String,
}

fn sha(token: &str) -> String {
    use sha2::{Digest, Sha256};
    crate::versand::hex(&Sha256::digest(token.as_bytes()))
}

fn hash_passwort(pw: &str) -> Result<String, StoreError> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let salt_bytes: [u8; 16] = rand::random();
    let salt = SaltString::encode_b64(&salt_bytes).map_err(|e| StoreError::State(e.to_string()))?;
    argon2::Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| StoreError::State(e.to_string()))
}

fn passwort_passt(pw: &str, hash: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    PasswordHash::new(hash).is_ok_and(|h| {
        argon2::Argon2::default()
            .verify_password(pw.as_bytes(), &h)
            .is_ok()
    })
}

/// Hash zum Vergleichen, wenn es den Benutzer nicht gibt: gleiche Rechenzeit, verrät nichts.
fn blind_hash() -> &'static str {
    static H: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    H.get_or_init(|| hash_passwort("kein-benutzer-hat-dieses-passwort").unwrap_or_default())
}

fn passwort_regel(pw: &str) -> Result<(), StoreError> {
    if pw.chars().count() < PASSWORT_MIN {
        return Err(StoreError::State(format!(
            "Das Passwort braucht mindestens {PASSWORT_MIN} Zeichen."
        )));
    }
    if pw.len() > 256 {
        return Err(StoreError::State("Das Passwort ist zu lang.".into()));
    }
    Ok(())
}

const SELECT_BENUTZER: &str = "SELECT u.id, u.email, u.name, u.disabled_at IS NOT NULL AS gesperrt, u.last_login_at, \
     u.created_at, u.password_hash IS NOT NULL AS gesetzt, \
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
        passwort_gesetzt: r.get::<i64, _>("gesetzt") != 0,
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

/// Prüft Adresse und Passwort. Gesperrte, unbekannte und Benutzer ohne Passwort liefern `None`; für
/// unbekannte Adressen wird trotzdem ein Hash geprüft, damit die Laufzeit nichts verrät.
pub async fn pruefe_passwort(
    st: &Store,
    email: &str,
    pw: &str,
) -> Result<Option<Benutzer>, StoreError> {
    let row: Option<(u64, Option<String>, Option<NaiveDateTime>)> =
        sqlx::query_as("SELECT id, password_hash, disabled_at FROM users WHERE email_norm = ?")
            .bind(crate::store::norm_key(email.trim()))
            .fetch_optional(st.pool())
            .await?;
    let hash = row
        .as_ref()
        .and_then(|r| r.1.clone())
        .unwrap_or_else(|| blind_hash().to_string());
    let pw = pw.to_string();
    let ok = tokio::task::spawn_blocking(move || passwort_passt(&pw, &hash))
        .await
        .unwrap_or(false);
    match row {
        Some((id, Some(_), None)) if ok => Ok(Some(benutzer(st, id).await?)),
        _ => Ok(None),
    }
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
        "SELECT a.at, a.user_id, u.name, a.actor, a.action, a.object_type, a.object_id, a.details \
         FROM audit_log a LEFT JOIN users u ON u.id = a.user_id ORDER BY a.id DESC LIMIT ?",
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

async fn reset_eintragen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    ip: Option<&str>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let token = crate::links::new_token();
    sqlx::query(
        "INSERT INTO password_resets (user_id, token_hash, expires_at, requested_ip) VALUES (?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(sha(&token))
    .bind(millis(now + reset_ttl()))
    .bind(ip)
    .execute(&mut **tx)
    .await?;
    Ok(token)
}

/// Legt einen Benutzer ohne Passwort an und liefert ID und Einladungslink-Token (gleich wie Reset).
pub async fn anlegen(
    st: &Store,
    email: &str,
    name: &str,
    gruppen: &[&str],
    von: Option<u64>,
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
    let token = reset_eintragen(&mut tx, id, None, now).await?;
    let det = format!("Gruppen: {}", gruppen.join(", "));
    protokollieren(
        &mut *tx,
        von,
        "web",
        "benutzer.anlegen",
        ("user", Some(id)),
        &det,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok((id, token))
}

/// Für Tests und das Unterkommando auf dem Server: Benutzer mit Passwort und Gruppen, ohne Mail.
pub async fn anlegen_mit_passwort(
    st: &Store,
    email: &str,
    name: &str,
    pw: &str,
    gruppen: &[&str],
) -> Result<u64, StoreError> {
    passwort_regel(pw)?;
    let email = crate::web::normalize_email(email)
        .ok_or_else(|| StoreError::State("Bitte eine gültige E-Mail-Adresse eingeben.".into()))?;
    let hash = hash_passwort(pw)?;
    let mut tx = st.pool().begin().await?;
    let id = sqlx::query("INSERT INTO users (email, name, password_hash) VALUES (?, ?, ?)")
        .bind(&email)
        .bind(name.trim())
        .bind(hash)
        .execute(&mut *tx)
        .await
        .map_err(doppelt)?
        .last_insert_id();
    mitgliedschaft(&mut tx, id, gruppen).await?;
    protokollieren(
        &mut *tx,
        None,
        "cli",
        "benutzer.anlegen",
        ("user", Some(id)),
        "",
        Utc::now(),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Sperrt einen Benutzer und beendet seine Sitzungen.
pub async fn sperren(
    st: &Store,
    id: u64,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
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
    let det = format!("Rechte: {}", rechte.join(", "));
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
    let det = format!("Rechte: {}", rechte.join(", "));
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
    .bind(sha(&token))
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
    .bind(sha(token))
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
        .bind(sha(token))
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Fordert einen Reset-Link an. `None`, wenn es keinen aktiven Benutzer mit der Adresse gibt (die
/// Oberfläche antwortet trotzdem gleich).
pub async fn reset_anfordern(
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
    let token = reset_eintragen(&mut tx, id, Some(ip), now).await?;
    tx.commit().await?;
    Ok(Some((benutzer(st, id).await?, token)))
}

/// Löst einen Reset- oder Einladungslink ein: setzt das Passwort, beendet alle Sitzungen.
pub async fn reset_einloesen(
    st: &Store,
    token: &str,
    pw: &str,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    passwort_regel(pw)?;
    let mut tx = st.pool().begin().await?;
    let row: Option<(u64, u64, NaiveDateTime)> = sqlx::query_as(
        "SELECT r.id, r.user_id, r.expires_at FROM password_resets r JOIN users u ON u.id = r.user_id \
         WHERE r.token_hash = ? AND r.used_at IS NULL AND u.disabled_at IS NULL FOR UPDATE",
    )
    .bind(sha(token))
    .fetch_optional(&mut *tx)
    .await?;
    let (rid, uid, exp) = row.ok_or(StoreError::NotFound)?;
    if millis(now) > exp {
        return Err(StoreError::Expired);
    }
    let pw = pw.to_string();
    let hash = tokio::task::spawn_blocking(move || hash_passwort(&pw))
        .await
        .map_err(|e| StoreError::State(e.to_string()))??;
    sqlx::query("UPDATE password_resets SET used_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(rid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(hash)
        .bind(uid)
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
        "benutzer.passwort",
        ("user", Some(uid)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(uid)
}

/// Prüft einen Reset-Link, ohne ihn zu verbrauchen.
pub async fn reset_pruefen(st: &Store, token: &str, now: DateTime<Utc>) -> Result<(), StoreError> {
    let exp: Option<NaiveDateTime> = sqlx::query_scalar(
        "SELECT r.expires_at FROM password_resets r JOIN users u ON u.id = r.user_id \
         WHERE r.token_hash = ? AND r.used_at IS NULL AND u.disabled_at IS NULL",
    )
    .bind(sha(token))
    .fetch_optional(st.pool())
    .await?;
    match exp {
        None => Err(StoreError::NotFound),
        Some(e) if millis(now) > e => Err(StoreError::Expired),
        Some(_) => Ok(()),
    }
}

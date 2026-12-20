//! Benutzer der Verwalter-Oberfläche und des Remote-MCP: Gruppen, Rechte, Sitzungen, Einrichtungslinks und
//! Protokoll (Konzept 2.3). Gruppen, Mitglieder und Protokoll gehören zum Kunden des [`Store`]
//! (`Store::fuer`); ein Superadmin darf bei jedem Kunden alles (Konzept Mandanten, Abschnitt 4). Gemeinsame Basis für Browser-Anmeldung und OAuth: ein Benutzer, seine Passkeys
//! (`crate::passkey`). Ein Passwort gibt es nicht (Entscheidung 4.12.).
//!
//! Rechte sind eine feste Liste im Programm ([`RECHTE`]); welche Gruppe welches Recht hat, steht in der
//! Datenbank. Ohne Gruppe darf ein Benutzer nichts, ein gesperrter Benutzer ebenfalls nichts. Der letzte
//! aktive Benutzer eines Kunden mit `benutzer.verwalten` lässt sich weder sperren noch entrechten.

use crate::rechte::{self, Zugriff};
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
        "kontakte.loeschen",
        "Empfänger endgültig löschen (mit Verlauf und Einwilligungsnachweis)",
    ),
    (
        "kontakte.export",
        "Empfängerliste als Tabelle herunterladen",
    ),
    ("import.ausfuehren", "Adressen aus Mailchimp übernehmen"),
    ("newsletter.bearbeiten", "Name eines Newsletters ändern"),
    (
        "newsletter.verwalten",
        "Kennung (Kurzname) eines Newsletters im Chat ändern (braucht auch das Chat-Recht zum Schreiben)",
    ),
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
        "Im Chat arbeiten, soweit die anderen Häkchen es erlauben",
    ),
    (
        "benutzer.verwalten",
        "Personen einladen, sperren, entfernen und Gruppen zuweisen",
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
    (
        "kunde.verwalten",
        "Farbe, Texte der Anmeldeseite und die Anbindung der Website ändern",
    ),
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

/// Sitzung endet nach so langer Untätigkeit (ein Arbeitstag, die PWA bleibt über Pausen angemeldet).
pub fn sitzung_leerlauf() -> Duration {
    Duration::hours(8)
}

/// Sitzung endet spätestens nach dieser Zeit, auch bei ständiger Nutzung; so lange gilt auch das Cookie.
pub fn sitzung_hoechstens() -> Duration {
    Duration::hours(24)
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
    /// Locked because the person was removed from their only customer.
    pub removed: bool,
    pub letzte_anmeldung: Option<NaiveDateTime>,
    pub angelegt: NaiveDateTime,
    /// Hat mindestens einen Passkey (sonst wartet die Einladung).
    pub eingerichtet: bool,
    pub gruppen: Vec<String>,
    /// Darf bei jedem Kunden alles.
    pub superadmin: bool,
    /// Bei wie vielen Kunden die Person Mitglied ist.
    pub kunden: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Gruppe {
    pub id: u64,
    pub name: String,
    pub beschreibung: String,
    pub rechte: Vec<String>,
    pub mitglieder: u64,
    /// Die Newsletter-Rechte gelten für alle Newsletter des Kunden, auch später angelegte.
    pub alle_newsletter: bool,
    /// Sonst nur für diese (IDs).
    pub newsletter: Vec<u64>,
}

/// Gültige Sitzung mit Benutzer, Rechten und CSRF-Token.
#[derive(Debug, Clone)]
pub struct Sitzung {
    pub id: u64,
    /// Wann der Passkey in dieser Sitzung zuletzt geprüft wurde (Anmeldung, Einrichtung, Bestätigung).
    pub bestaetigt: Option<NaiveDateTime>,
    pub benutzer: Benutzer,
    pub rechte: Vec<String>,
    /// Die Rechte je Newsletter beim gewählten Kunden.
    pub zugriff: crate::rechte::Zugriff,
    pub csrf: String,
    /// Der gewählte Kunde; `rechte` und `benutzer.gruppen` gelten für ihn.
    pub mandant: u64,
    /// Alle Kunden, zu denen die Person wechseln darf: (ID, Name).
    pub mandanten: Vec<(u64, String)>,
    /// Deactivated customers the person belongs to (they see nothing of them).
    pub paused: Vec<String>,
    /// Name of the first customer, who answers questions about a deactivated one.
    pub operator: String,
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

const SELECT_BENUTZER: &str = "SELECT u.id, u.email, u.name, u.disabled_at IS NOT NULL AS gesperrt, \
    u.disabled_at IS NOT NULL AND u.removed_at IS NOT NULL AS removed, u.last_login_at, \
     u.created_at, (u.passwort_hash IS NOT NULL OR EXISTS (SELECT 1 FROM passkeys p WHERE p.user_id = u.id)) AS gesetzt, \
     COALESCE((SELECT GROUP_CONCAT(g.name ORDER BY g.name SEPARATOR '\\n') FROM user_group_members m \
       JOIN user_groups g ON g.id = m.group_id WHERE m.user_id = u.id AND g.mandant_id = ?), '') AS gruppen, \
     u.superadmin <> 0 AS ist_super, \
     (SELECT COUNT(*) FROM mandant_mitglieder k WHERE k.user_id = u.id) AS kunden FROM users u";

fn benutzer_aus(r: &sqlx::mysql::MySqlRow) -> Benutzer {
    let gruppen: String = r.get("gruppen");
    Benutzer {
        id: r.get("id"),
        email: r.get("email"),
        name: r.get("name"),
        gesperrt: r.get::<i64, _>("gesperrt") != 0,
        removed: r.get::<i64, _>("removed") != 0,
        letzte_anmeldung: r.get("last_login_at"),
        angelegt: r.get("created_at"),
        eingerichtet: r.get::<i64, _>("gesetzt") != 0,
        gruppen: gruppen
            .split('\n')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        superadmin: r.get::<i64, _>("ist_super") != 0,
        kunden: r.get::<i64, _>("kunden") as u64,
    }
}

/// Die Benutzer des Kunden, nach Name.
pub async fn liste(st: &Store) -> Result<Vec<Benutzer>, StoreError> {
    let q = format!(
        "{SELECT_BENUTZER} WHERE EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id AND k.mandant_id = ?) \
         ORDER BY u.name, u.id"
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(st.mandant())
        .bind(st.mandant())
        .fetch_all(st.pool())
        .await?;
    Ok(rows.iter().map(benutzer_aus).collect())
}

pub async fn benutzer(st: &Store, id: u64) -> Result<Benutzer, StoreError> {
    let q = format!("{SELECT_BENUTZER} WHERE u.id = ?");
    let r = sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(st.mandant())
        .bind(id)
        .fetch_optional(st.pool())
        .await?
        .ok_or(StoreError::NotFound)?;
    Ok(benutzer_aus(&r))
}

/// Rechte eines Benutzers beim Kunden (leer, wenn gesperrt oder ohne Gruppe), sortiert. Superadmin: alle.
/// Ein Newsletter-Recht zählt, wenn es bei mindestens einem Newsletter gilt; welche, sagt [`crate::rechte::zugriff`].
pub async fn rechte(st: &Store, user_id: u64) -> Result<Vec<String>, StoreError> {
    Ok(crate::rechte::zugriff(st, user_id).await?.rechte())
}

/// Aktiver Superadmin?
pub async fn ist_superadmin(st: &Store, user_id: u64) -> Result<bool, StoreError> {
    let mut conn = st.pool().acquire().await?;
    rechte::is_superadmin(&mut conn, user_id, false).await
}

/// Die Kunden, zu denen die Person Zugang hat (Superadmin: alle), als (ID, Name). Nobody works in a deactivated one.
pub async fn mandanten_von(st: &Store, user_id: u64) -> Result<Vec<(u64, String)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT m.id, m.name FROM mandanten m JOIN users u ON u.id = ? AND u.disabled_at IS NULL \
         WHERE m.archived_at IS NULL AND (u.superadmin <> 0 OR EXISTS (SELECT 1 FROM mandant_mitglieder k \
           WHERE k.mandant_id = m.id AND k.user_id = u.id)) ORDER BY m.id",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?)
}

/// Über welchen Kunden gehen Mails zum Konto (Einrichtungs- und Anmeldelinks)? Wer nur bei einem Kunden ist,
/// bekommt sie von dort. Superadmins und Personen mehrerer Kunden bekommen sie vom ersten Kunden: wer einen
/// Mailserver einrichtet, darf nicht den Zugang zu anderen Kunden abfangen können.
pub async fn konto_mandant<'e, E: sqlx::MySqlExecutor<'e>>(
    ex: E,
    user_id: u64,
) -> Result<u64, StoreError> {
    let (superadmin, n, erster): (i64, i64, Option<u64>) = sqlx::query_as(
        "SELECT u.superadmin <> 0, COUNT(k.mandant_id), MIN(k.mandant_id) FROM users u \
         LEFT JOIN mandant_mitglieder k ON k.user_id = u.id WHERE u.id = ? GROUP BY u.id",
    )
    .bind(user_id)
    .fetch_optional(ex)
    .await?
    .ok_or(StoreError::NotFound)?;
    Ok(match erster {
        Some(m) if superadmin == 0 && n == 1 => m,
        _ => crate::mailserver::MANDANT,
    })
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

pub(crate) async fn verwalter_zahl(
    tx: &mut sqlx::MySqlConnection,
    mandant: u64,
) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(DISTINCT u.id) FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_groups g ON g.id = m.group_id AND g.mandant_id = ? \
         JOIN user_group_rights r ON r.group_id = m.group_id \
         WHERE u.disabled_at IS NULL AND r.`right` = 'benutzer.verwalten'",
    )
    .bind(mandant)
    .fetch_one(&mut *tx)
    .await?)
}

pub(crate) const LETZTER: &str =
    "Das geht nicht: Danach gäbe es niemanden mehr, der Personen verwalten darf.";
pub(crate) const SELBST: &str = "Das geht nicht: Sich selbst kann man nicht sperren.";
const ANDERSWO: &str = "Diese Person hat auch Zugang bei anderen Kunden oder verwaltet alle. Hier lassen sich nur ihre Gruppen ändern.";
const OWN_LINK: &str = "Für sich selbst geht das unter „Mein Konto“.";
const SELF_REMOVE: &str = "Das geht nicht: Sich selbst kann man nicht entfernen.";
pub const PERSON_EXCEEDS: &str = "Diese Person darf mehr als Sie. Ändern, sperren oder entfernen kann sie nur, wer mindestens so viel darf.";
const GROUP_EXCEEDS: &str = "Diese Gruppe darf mehr als Sie. Vergeben und ändern kann sie nur, wer mindestens so viel darf.";
const NEEDS_GROUP: &str =
    "Bitte mindestens eine Gruppe wählen. Wer keinen Zugang mehr haben soll, wird entfernt.";
/// Antwort für alle, die nicht alle Kunden verwalten.
pub const NUR_SUPERADMIN: &str = "Das darf nur, wer alle Kunden verwaltet.";
pub(crate) const SCHON_DA: &str = "Diese Adresse hat schon einen Zugang.";

/// Aktive Benutzer des Kunden mit `benutzer.verwalten`, aufsteigend.
pub async fn verwalter_ids(st: &Store) -> Result<Vec<u64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT u.id FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_groups g ON g.id = m.group_id AND g.mandant_id = ? \
         JOIN user_group_rights r ON r.group_id = m.group_id \
         WHERE u.disabled_at IS NULL AND r.`right` = 'benutzer.verwalten' ORDER BY u.id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?)
}

/// Sperrt Änderungen an Benutzern und Gruppen gegeneinander (eine Zeile reicht als Riegel).
pub(crate) async fn riegel(tx: &mut sqlx::Transaction<'_, sqlx::MySql>) -> Result<(), StoreError> {
    sqlx::query("SELECT id FROM user_groups ORDER BY id LIMIT 1 FOR UPDATE")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Schließt eine Änderung ab, wenn kein Kunde aus `vorher` dadurch seinen letzten Verwalter verliert.
pub(crate) async fn mit_verwalter(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    vorher: &[(u64, i64)],
) -> Result<(), StoreError> {
    for (mandant, n) in vorher {
        if *n > 0 && verwalter_zahl(&mut tx, *mandant).await? == 0 {
            tx.rollback().await?;
            return Err(StoreError::State(LETZTER.into()));
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Darf `von` diese Person ansprechen (Mitglied beim Kunden) und am Konto selbst etwas ändern?
pub(crate) async fn konto_pruefen(st: &Store, id: u64, von: Option<u64>) -> Result<(), StoreError> {
    // Ohne `von` handelt der Betreiber am Server (CLI).
    let Some(von) = von else { return Ok(()) };
    let (mitglied, superadmin, kunden, alle): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id AND k.mandant_id = ?), \
         u.superadmin <> 0, (SELECT COUNT(*) FROM mandant_mitglieder k WHERE k.user_id = u.id), \
         (SELECT COUNT(*) FROM mandanten) FROM users u WHERE u.id = ?",
    )
    .bind(st.mandant())
    .bind(id)
    .fetch_optional(st.pool())
    .await?
    .ok_or(StoreError::NotFound)?;
    // Who manages all customers also reaches a person who is left without any customer.
    if mitglied == 0 && (kunden > 0 || !ist_superadmin(st, von).await?) {
        return Err(StoreError::NotFound);
    }
    // Mit nur einem Kunden gibt es nichts Fremdes zu schützen: Verwalter bleiben untereinander gleich.
    if von != id && alle > 1 && (superadmin != 0 || kunden > 1) && !ist_superadmin(st, von).await? {
        return Err(StoreError::State(ANDERSWO.into()));
    }
    Ok(())
}

/// What the acting person may do at the customer; without one the operator acts at the server (CLI).
async fn actor_access(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    actor: Option<u64>,
) -> Result<Zugriff, StoreError> {
    match actor {
        None => Ok(Zugriff::alles()),
        Some(a) => rechte::load_access(conn, customer, a, false).await,
    }
}

/// Is `person` within what the actor may do? Superadmins only within a superadmin.
async fn person_within(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    actor: Option<u64>,
    person: u64,
) -> Result<bool, StoreError> {
    let Some(a) = actor else { return Ok(true) };
    if a == person || rechte::is_superadmin(conn, a, false).await? {
        return Ok(true);
    }
    if rechte::is_superadmin(conn, person, true).await? {
        return Ok(false);
    }
    let theirs = rechte::load_access(conn, customer, person, true).await?;
    Ok(actor_access(conn, customer, actor).await?.covers(&theirs))
}

pub(crate) async fn require_person(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    actor: Option<u64>,
    person: u64,
) -> Result<(), StoreError> {
    if person_within(conn, customer, actor, person).await? {
        Ok(())
    } else {
        Err(StoreError::Forbidden(PERSON_EXCEEDS.into()))
    }
}

/// Every one of these groups must be within `mine`.
async fn require_groups(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    mine: &Zugriff,
    ids: &[u64],
) -> Result<(), StoreError> {
    for id in ids {
        if !mine.covers(&rechte::group_access(conn, customer, *id).await?) {
            return Err(StoreError::Forbidden(GROUP_EXCEEDS.into()));
        }
    }
    Ok(())
}

async fn check_person_of(st: &Store, actor: Option<u64>, person: u64) -> Result<(), StoreError> {
    let mut conn = st.pool().acquire().await?;
    require_person(&mut conn, st.mandant(), actor, person).await
}

/// May `actor` change, lock, reset or remove this member of the customer? Also asked before a mail dialog
/// opens; every change checks again in its own transaction.
pub async fn check_person(st: &Store, actor: u64, person: u64) -> Result<(), StoreError> {
    check_person_of(st, Some(actor), person).await
}

/// May `actor` hand out these groups? At least one is needed.
pub async fn check_grant(st: &Store, actor: u64, names: &[&str]) -> Result<(), StoreError> {
    if names.is_empty() {
        return Err(StoreError::State(NEEDS_GROUP.into()));
    }
    let mut conn = st.pool().acquire().await?;
    let ids = gruppen_ids(&mut conn, st.mandant(), names).await?;
    let mine = actor_access(&mut conn, st.mandant(), Some(actor)).await?;
    require_groups(&mut conn, st.mandant(), &mine, &ids).await
}

/// Why a group cannot be handed out or changed, in the words of the permission boxes; `None`: it can.
fn locked_reason(mine: &Zugriff, group: &Zugriff) -> Option<String> {
    let beyond = mine.beyond(group);
    if beyond.is_empty() {
        return None;
    }
    // Rights not held at all come first; if all are held, the group reaches more newsletters.
    let missing: Vec<&str> = beyond.iter().filter(|r| !mine.hat(r)).copied().collect();
    let (lead, rights) = if missing.is_empty() {
        (
            "die Gruppe für mehr Newsletter gilt als Ihre Rechte",
            beyond,
        )
    } else {
        ("Sie das selbst nicht dürfen", missing)
    };
    let labels: Vec<&str> = RECHTE
        .iter()
        .filter(|(right, _)| rights.contains(right))
        .map(|(_, label)| *label)
        .collect();
    let shown = labels
        .iter()
        .take(2)
        .map(|l| format!("„{l}“"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = match labels.len() {
        0..=2 => String::new(),
        n => format!(" und {} weitere", n - 2),
    };
    Some(format!("Nicht änderbar, weil {lead}: {shown}{more}."))
}

/// Which people and groups of the customer the actor may touch, for the lists of the administration.
pub struct Reach {
    pub own: Zugriff,
    pub people: std::collections::BTreeSet<u64>,
    /// Groups the actor cannot hand out or change, each with the reason.
    pub locked: std::collections::BTreeMap<u64, String>,
}

pub async fn reach(
    st: &Store,
    actor: u64,
    people: &[u64],
    groups: &[u64],
) -> Result<Reach, StoreError> {
    let mut conn = st.pool().acquire().await?;
    let mut r = Reach {
        own: actor_access(&mut conn, st.mandant(), Some(actor)).await?,
        people: Default::default(),
        locked: Default::default(),
    };
    for id in people {
        if person_within(&mut conn, st.mandant(), Some(actor), *id).await? {
            r.people.insert(*id);
        }
    }
    for id in groups {
        let group = rechte::group_access(&mut conn, st.mandant(), *id).await?;
        if let Some(reason) = locked_reason(&r.own, &group) {
            r.locked.insert(*id, reason);
        }
    }
    Ok(r)
}

/// Removes a person from this customer. Who is nowhere else gets locked instead (an account always belongs to a
/// customer); the caller cannot tell the difference.
pub async fn remove_from_customer(
    st: &Store,
    id: u64,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if actor == Some(id) {
        return Err(StoreError::State(SELF_REMOVE.into()));
    }
    let (member, others): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(CASE WHEN mandant_id = ? THEN 1 END), COUNT(CASE WHEN mandant_id <> ? THEN 1 END) \
         FROM mandant_mitglieder WHERE user_id = ?",
    )
    .bind(st.mandant())
    .bind(st.mandant())
    .bind(id)
    .fetch_one(st.pool())
    .await?;
    if member == 0 {
        return Err(StoreError::NotFound);
    }
    let name = st.kunde().await?.name;
    if others > 0 {
        return crate::people::remove(st, st.mandant(), &name, id, actor, "web", now).await;
    }
    check_person_of(st, actor, id).await?;
    let reason = format!("Letzter Kunde entfernt: {name}");
    match sperren_als(st, id, actor, ("web", &reason), now).await {
        // Already locked.
        Ok(()) | Err(StoreError::NotFound) => {}
        Err(e) => return Err(e),
    }
    sqlx::query("UPDATE users SET removed_at = ? WHERE id = ? AND disabled_at IS NOT NULL")
        .bind(millis(now))
        .bind(id)
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Schreibt eine Zeile ins Protokoll. `details` darf keine Adressen enthalten.
#[allow(clippy::too_many_arguments)]
pub async fn protokollieren<'e, E: sqlx::MySqlExecutor<'e>>(
    ex: E,
    mandant: u64,
    user_id: Option<u64>,
    actor: &str,
    action: &str,
    object: (&str, Option<u64>),
    details: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO audit_log (mandant_id, at, user_id, actor, action, object_type, object_id, details) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(mandant)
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
    // nl-frei: Protokoll: Kundenrecht `benutzer.verwalten`, von Versänden nur die Bezeichnung
    let rows = sqlx::query(
        "SELECT a.at, a.user_id, u.name, a.actor, a.action, a.object_type, a.object_id, a.details, \
         CASE a.object_type WHEN 'user' THEN ou.name WHEN 'group' THEN og.name WHEN 'campaign' THEN oc.subject END \
         FROM audit_log a LEFT JOIN users u ON u.id = a.user_id \
         LEFT JOIN users ou ON a.object_type = 'user' AND ou.id = a.object_id \
         LEFT JOIN user_groups og ON a.object_type = 'group' AND og.id = a.object_id \
         LEFT JOIN campaigns oc ON a.object_type = 'campaign' AND oc.id = a.object_id \
         WHERE a.mandant_id = ? ORDER BY a.id DESC LIMIT ?",
    )
    .bind(st.mandant())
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
    tx: &mut sqlx::MySqlConnection,
    mandant: u64,
    namen: &[&str],
) -> Result<Vec<u64>, StoreError> {
    let mut ids = Vec::new();
    for n in namen {
        let id: Option<u64> =
            sqlx::query_scalar("SELECT id FROM user_groups WHERE mandant_id = ? AND name = ?")
                .bind(mandant)
                .bind(n)
                .fetch_optional(&mut *tx)
                .await?;
        ids.push(id.ok_or_else(|| StoreError::State(format!("Gruppe „{n}“ gibt es nicht.")))?);
    }
    Ok(ids)
}

/// Wer keinem Kunden angehört, stammt aus einem Rückweg: Das Abbild vor der Kundentrennung legt Personen ohne
/// Mitgliedschaft an. Sie gehören zum ersten Kunden (wie bei Migration 0020). Läuft bei jedem `migrate`.
pub async fn mitgliedschaften_nachziehen(st: &Store) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT IGNORE INTO mandant_mitglieder (mandant_id, user_id) \
         SELECT (SELECT MIN(id) FROM mandanten), u.id FROM users u \
         WHERE NOT EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id)",
    )
    .execute(st.pool())
    .await?;
    Ok(())
}

/// Setzt die Gruppen beim Kunden und macht die Person dort zum Mitglied.
pub(crate) async fn mitgliedschaft(
    tx: &mut sqlx::MySqlConnection,
    mandant: u64,
    user_id: u64,
    namen: &[&str],
) -> Result<(), StoreError> {
    let ids = gruppen_ids(tx, mandant, namen).await?;
    sqlx::query("INSERT IGNORE INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)")
        .bind(mandant)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE m FROM user_group_members m JOIN user_groups g ON g.id = m.group_id \
         WHERE m.user_id = ? AND g.mandant_id = ?",
    )
    .bind(user_id)
    .bind(mandant)
    .execute(&mut *tx)
    .await?;
    for g in ids {
        sqlx::query("INSERT IGNORE INTO user_group_members (user_id, group_id) VALUES (?, ?)")
            .bind(user_id)
            .bind(g)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

async fn link_eintragen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    ip: Option<&str>,
    ttl: Duration,
    now: DateTime<Utc>,
    replaces_access: bool,
) -> Result<String, StoreError> {
    let token = crate::links::new_token();
    sqlx::query(
        "INSERT INTO setup_links (user_id, token_hash, expires_at, requested_ip, replaces_access) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .bind(millis(now + ttl))
    .bind(ip)
    .bind(replaces_access)
    .execute(&mut **tx)
    .await?;
    Ok(token)
}

/// Was eine Einladung dieser Adresse bewirkt (für die Rückfrage vor der Mail).
#[derive(Debug, PartialEq, Eq)]
pub enum Einladung {
    /// Neues Konto, die Mail enthält einen Einrichtungslink.
    Neu,
    /// Konto bei einem anderen Kunden: es bekommt zusätzlich Zugang, die Mail ist nur ein Hinweis.
    Verbinden,
    /// Die Einladung scheitert (gehört schon zu diesem Kunden, gesperrt, oder fremdes Konto ohne das Recht,
    /// es zu verbinden): es geht keine Mail raus, also auch keine Rückfrage.
    Abgelehnt,
}

/// Sagt voraus, was [`anlegen`] mit dieser Adresse täte, ohne etwas zu ändern.
pub async fn einladung_fall(
    st: &Store,
    email: &str,
    darf_verbinden: bool,
) -> Result<Einladung, StoreError> {
    let r: Option<(i64, i64)> = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id AND k.mandant_id = ?), \
         u.disabled_at IS NOT NULL FROM users u WHERE u.email_norm = ?",
    )
    .bind(st.mandant())
    .bind(crate::store::norm_key(email))
    .fetch_optional(st.pool())
    .await?;
    Ok(match r {
        None => Einladung::Neu,
        Some((mitglied, gesperrt)) if mitglied != 0 || gesperrt != 0 => Einladung::Abgelehnt,
        Some(_) if darf_verbinden => Einladung::Verbinden,
        Some(_) => Einladung::Abgelehnt,
    })
}

/// Legt einen Benutzer beim Kunden an und liefert ID und das Token seines Einrichtungslinks (`ttl`:
/// [`link_ttl`] vom Server, [`einladung_ttl`] aus der Oberfläche). Über den Link registriert die Person ihren
/// Passkey. Gibt es die Adresse schon bei einem anderen Kunden, bekommt dasselbe Konto zusätzlich Zugang
/// (ohne neuen Link, `None`); das dürfen nur ein Superadmin und der Betreiber am Server.
pub async fn anlegen(
    st: &Store,
    email: &str,
    name: &str,
    gruppen: &[&str],
    von: Option<u64>,
    ttl: Duration,
    now: DateTime<Utc>,
) -> Result<(u64, Option<String>), StoreError> {
    let email = crate::web::normalize_email(email)
        .ok_or_else(|| StoreError::State("Bitte eine gültige E-Mail-Adresse eingeben.".into()))?;
    let name = name_ok(name)?;
    let darf_verbinden = match von {
        Some(v) => ist_superadmin(st, v).await?,
        None => true,
    };
    if von.is_some() && gruppen.is_empty() {
        return Err(StoreError::State(NEEDS_GROUP.into()));
    }
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let mine = actor_access(&mut tx, st.mandant(), von).await?;
    let ids = gruppen_ids(&mut tx, st.mandant(), gruppen).await?;
    require_groups(&mut tx, st.mandant(), &mine, &ids).await?;
    let vorhanden: Option<(u64, i64, i64, i64, String)> = sqlx::query_as(
        "SELECT u.id, EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id AND k.mandant_id = ?), \
         u.disabled_at IS NOT NULL, u.removed_at IS NOT NULL, u.name FROM users u WHERE u.email_norm = ? FOR UPDATE",
    )
    .bind(st.mandant())
    .bind(crate::store::norm_key(&email))
    .fetch_optional(&mut *tx)
    .await?;
    let (id, token) = match vorhanden {
        // A locked person of this customer is in the list: name the state shown there and the way back.
        Some((_, mitglied, gesperrt, removed, known)) if mitglied != 0 && gesperrt != 0 => {
            let state = if removed != 0 {
                "wurde entfernt"
            } else {
                "ist gesperrt"
            };
            return Err(StoreError::State(format!(
                "{known} {state} und steht noch in der Liste. Nicht neu einladen, sondern dort bei {known} „Entsperren“ wählen."
            )));
        }
        Some((_, mitglied, gesperrt, ..)) if mitglied != 0 || gesperrt != 0 => {
            return Err(StoreError::State(SCHON_DA.into()));
        }
        Some(_) if !darf_verbinden => {
            return Err(StoreError::State(
                "Diese Adresse hat schon einen Zugang bei einem anderen Kunden. Den zusätzlichen Zugang richtet ein, wer alle Kunden verwaltet.".into(),
            ));
        }
        Some((id, ..)) => {
            mitgliedschaft(&mut tx, st.mandant(), id, gruppen).await?;
            (id, None)
        }
        None => {
            let id = sqlx::query(
                "INSERT INTO users (email, name, created_by, created_at) VALUES (?, ?, ?, ?)",
            )
            .bind(&email)
            .bind(name)
            .bind(von)
            .bind(millis(now))
            .execute(&mut *tx)
            .await?
            .last_insert_id();
            mitgliedschaft(&mut tx, st.mandant(), id, gruppen).await?;
            // Wer die Instanz vom Server aus einrichtet, wird Superadmin, solange es keinen aktiven gibt.
            if von.is_none() {
                sqlx::query(
                    "UPDATE users SET superadmin = 1 WHERE id = ? \
                     AND EXISTS (SELECT 1 FROM user_group_members m JOIN user_group_rights r ON r.group_id = m.group_id \
                       WHERE m.user_id = ? AND r.`right` = 'benutzer.verwalten') \
                     AND NOT EXISTS (SELECT 1 FROM (SELECT id FROM users WHERE superadmin <> 0 AND disabled_at IS NULL) s)",
                )
                .bind(id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
            let token = link_eintragen(&mut tx, id, None, ttl, now, false).await?;
            (id, Some(token))
        }
    };
    let det = format!("Gruppen: {}", gruppen.join(", "));
    protokollieren(
        &mut *tx,
        st.mandant(),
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
    sperren_als(st, id, von, ("web", ""), now).await
}

/// [`sperren`] mit Weg (`web`, `mcp`) und Grund fürs Protokoll.
pub(crate) async fn sperren_als(
    st: &Store,
    id: u64,
    von: Option<u64>,
    (actor, details): (&str, &str),
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if von == Some(id) {
        return Err(StoreError::State(SELBST.into()));
    }
    konto_pruefen(st, id, von).await?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    require_person(&mut tx, st.mandant(), von, id).await?;
    let kunden: Vec<u64> =
        sqlx::query_scalar("SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ?")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    let mut vorher = Vec::new();
    for m in kunden {
        vorher.push((m, verwalter_zahl(&mut tx, m).await?));
    }
    let n = sqlx::query(
        "UPDATE users SET disabled_at = ?, removed_at = NULL WHERE id = ? AND disabled_at IS NULL",
    )
    .bind(millis(now))
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(StoreError::NotFound);
    }
    sitzungen_loeschen(&mut *tx, Sitzungen::alle(id)).await?;
    crate::anmeldung::alles_vergessen(&mut tx, id).await?;
    crate::anmeldung::assistenten_trennen(&mut tx, id, now).await?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        actor,
        "benutzer.sperren",
        ("user", Some(id)),
        details,
        now,
    )
    .await?;
    mit_verwalter(tx, &vorher).await
}

/// Notweg `newsletter benutzer zweistufig-aus`: zweite Stufe weg, alle Anmeldungen und Geräte beendet.
pub async fn zweite_stufe_vom_server_aus(
    st: &Store,
    user_id: u64,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    crate::anmeldung::zweite_stufe_aus(st, user_id).await?;
    let mut tx = st.pool().begin().await?;
    sitzungen_loeschen(&mut *tx, Sitzungen::alle(user_id)).await?;
    crate::anmeldung::alles_vergessen(&mut tx, user_id).await?;
    let mandant = konto_mandant(&mut *tx, user_id).await?;
    protokollieren(
        &mut *tx,
        mandant,
        None,
        "cli",
        "benutzer.zweistufig",
        ("user", Some(user_id)),
        "aus",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Hebt die Sperre auf.
pub async fn entsperren(
    st: &Store,
    id: u64,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    entsperren_als(st, id, von, "web", now).await
}

pub(crate) async fn entsperren_als(
    st: &Store,
    id: u64,
    von: Option<u64>,
    actor: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    konto_pruefen(st, id, von).await?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    require_person(&mut tx, st.mandant(), von, id).await?;
    let n =
        sqlx::query("UPDATE users SET disabled_at = NULL, removed_at = NULL WHERE id = ? AND disabled_at IS NOT NULL")
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if n == 0 {
        return Err(StoreError::NotFound);
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        actor,
        "benutzer.entsperren",
        ("user", Some(id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Setzt die Gruppen eines Benutzers beim Kunden, mindestens eine ([`remove_from_customer`] entfernt).
pub async fn gruppen_setzen(
    st: &Store,
    id: u64,
    gruppen: &[&str],
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    gruppen_setzen_als(st, id, gruppen, von, "web", now).await
}

pub(crate) async fn gruppen_setzen_als(
    st: &Store,
    id: u64,
    gruppen: &[&str],
    von: Option<u64>,
    actor: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let da: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mandant_mitglieder WHERE user_id = ? AND mandant_id = ?",
    )
    .bind(id)
    .bind(st.mandant())
    .fetch_one(&mut *tx)
    .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    // After the membership check: who is not a member here stays "not found".
    if gruppen.is_empty() {
        return Err(StoreError::State(NEEDS_GROUP.into()));
    }
    require_person(&mut tx, st.mandant(), von, id).await?;
    let mine = actor_access(&mut tx, st.mandant(), von).await?;
    let ids = gruppen_ids(&mut tx, st.mandant(), gruppen).await?;
    require_groups(&mut tx, st.mandant(), &mine, &ids).await?;
    let vorher = [(st.mandant(), verwalter_zahl(&mut tx, st.mandant()).await?)];
    mitgliedschaft(&mut tx, st.mandant(), id, gruppen).await?;
    let det = format!("Gruppen: {}", gruppen.join(", "));
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        actor,
        "benutzer.gruppen",
        ("user", Some(id)),
        &det,
        now,
    )
    .await?;
    mit_verwalter(tx, &vorher).await
}

/// Alle Gruppen mit Rechten und Mitgliederzahl, nach Name.
pub async fn gruppen(st: &Store) -> Result<Vec<Gruppe>, StoreError> {
    let rows: Vec<(u64, String, String, i64, i64)> = sqlx::query_as(
        "SELECT g.id, g.name, g.description, (SELECT COUNT(*) FROM user_group_members m WHERE m.group_id = g.id), \
         g.alle_newsletter \
         FROM user_groups g WHERE g.mandant_id = ? ORDER BY g.name",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    let rechte: Vec<(u64, String)> =
        sqlx::query_as("SELECT group_id, `right` FROM user_group_rights ORDER BY `right`")
            .fetch_all(st.pool())
            .await?;
    let zuordnung: Vec<(u64, u64)> = sqlx::query_as(
        "SELECT gn.group_id, gn.newsletter_id FROM gruppe_newsletter gn \
         JOIN user_groups g ON g.id = gn.group_id WHERE g.mandant_id = ? ORDER BY gn.newsletter_id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, beschreibung, n, alle)| Gruppe {
            id,
            name,
            beschreibung,
            rechte: rechte
                .iter()
                .filter(|(g, _)| *g == id)
                .map(|(_, r)| r.clone())
                .collect(),
            mitglieder: n as u64,
            alle_newsletter: alle != 0,
            newsletter: zuordnung
                .iter()
                .filter(|(g, _)| *g == id)
                .map(|(_, n)| *n)
                .collect(),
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
    create_group_with_scope(st, name, beschreibung, rechte, None, von, now).await
}

/// Creates a group with its rights and, if given, its newsletter choice in one transaction.
pub async fn create_group_with_scope(
    st: &Store,
    name: &str,
    beschreibung: &str,
    rechte: &[&str],
    newsletter: Option<(bool, &[u64])>,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    rechte_pruefen(rechte)?;
    let name = group_name(name)?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let mine = actor_access(&mut tx, st.mandant(), von).await?;
    let gid =
        sqlx::query("INSERT INTO user_groups (mandant_id, name, description) VALUES (?, ?, ?)")
            .bind(st.mandant())
            .bind(name)
            .bind(beschreibung.trim())
            .execute(&mut *tx)
            .await
            .map_err(taken_group_name)?
            .last_insert_id();
    rechte_schreiben(&mut tx, gid, rechte).await?;
    if let Some((alle, ids)) = newsletter {
        set_newsletter_scope(&mut tx, st.mandant(), gid, alle, ids, von, now).await?;
    }
    // Checked as written; dropping the transaction takes everything back.
    require_groups(&mut tx, st.mandant(), &mine, &[gid]).await?;
    let det = rechte_text(rechte);
    protokollieren(
        &mut *tx,
        st.mandant(),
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

/// Rechte und, wenn angegeben, die Newsletter-Auswahl einer Gruppe in **einer** Transaktion: entweder gilt beides
/// oder nichts (kein Zwischenstand, in dem neue Rechte für alle Newsletter gelten).
pub async fn gruppe_setzen(
    st: &Store,
    gid: u64,
    rechte: &[&str],
    newsletter: Option<(bool, &[u64])>,
    way: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    rechte_pruefen(rechte)?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let da: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE id = ? AND mandant_id = ?")
            .bind(gid)
            .bind(st.mandant())
            .fetch_one(&mut *tx)
            .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    let mine = actor_access(&mut tx, st.mandant(), von).await?;
    require_groups(&mut tx, st.mandant(), &mine, &[gid]).await?;
    let vorher = [(st.mandant(), verwalter_zahl(&mut tx, st.mandant()).await?)];
    rechte_schreiben(&mut tx, gid, rechte).await?;
    if let Some((alle, ids)) = newsletter {
        set_newsletter_scope(&mut tx, st.mandant(), gid, alle, ids, von, now).await?;
    }
    require_groups(&mut tx, st.mandant(), &mine, &[gid]).await?;
    let det = rechte_text(rechte);
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        way,
        "gruppe.rechte",
        ("group", Some(gid)),
        &det,
        now,
    )
    .await?;
    mit_verwalter(tx, &vorher).await
}

/// Changes the name and description of a group. Its rights and members stay; who may not change the rights may not
/// rename it either.
pub async fn edit_group(
    st: &Store,
    gid: u64,
    name: &str,
    description: &str,
    way: &str,
    by: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = group_name(name)?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let found: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE id = ? AND mandant_id = ?")
            .bind(gid)
            .bind(st.mandant())
            .fetch_one(&mut *tx)
            .await?;
    if found == 0 {
        return Err(StoreError::NotFound);
    }
    let mine = actor_access(&mut tx, st.mandant(), by).await?;
    require_groups(&mut tx, st.mandant(), &mine, &[gid]).await?;
    sqlx::query("UPDATE user_groups SET name = ?, description = ? WHERE id = ? AND mandant_id = ?")
        .bind(name)
        .bind(description.trim())
        .bind(gid)
        .bind(st.mandant())
        .execute(&mut *tx)
        .await
        .map_err(taken_group_name)?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        by,
        way,
        "group.edit",
        ("group", Some(gid)),
        name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn group_name(name: &str) -> Result<&str, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 64 Zeichen) eingeben.".into(),
        ));
    }
    Ok(name)
}

fn taken_group_name(e: sqlx::Error) -> StoreError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            StoreError::State("Diese Gruppe gibt es schon.".into())
        }
        _ => StoreError::Db(e),
    }
}

/// Text der Protokollzeile zur Newsletter-Auswahl einer Gruppe.
fn newsletter_text(alle: bool, newsletter: &[u64]) -> String {
    if alle {
        "alle Newsletter".to_string()
    } else {
        format!("{} Newsletter", newsletter.len())
    }
}

/// Writes a group's newsletter choice and its log line inside a running transaction.
async fn set_newsletter_scope(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mandant: u64,
    gid: u64,
    alle: bool,
    ids: &[u64],
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    newsletter_schreiben(tx, mandant, gid, alle, ids).await?;
    // Logged on its own: limiting or widening the newsletters stays traceable.
    protokollieren(
        &mut **tx,
        mandant,
        von,
        "web",
        "gruppe.newsletter",
        ("group", Some(gid)),
        &newsletter_text(alle, ids),
        now,
    )
    .await
}

/// Checks and writes which newsletters a group's newsletter rights apply to (all, also later ones, or at least
/// one of this customer).
async fn newsletter_schreiben(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mandant: u64,
    gid: u64,
    alle: bool,
    newsletter: &[u64],
) -> Result<(), StoreError> {
    if !alle && newsletter.is_empty() {
        return Err(StoreError::State(
            "Bitte mindestens einen Newsletter wählen oder „alle Newsletter“.".into(),
        ));
    }
    let da: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE id = ? AND mandant_id = ?")
            .bind(gid)
            .bind(mandant)
            .fetch_one(&mut **tx)
            .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    for n in newsletter {
        let gehoert: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM newsletters WHERE id = ? AND mandant_id = ?")
                .bind(n)
                .bind(mandant)
                .fetch_one(&mut **tx)
                .await?;
        if gehoert == 0 {
            return Err(StoreError::State(
                "Diesen Newsletter gibt es bei diesem Kunden nicht.".into(),
            ));
        }
    }
    sqlx::query("UPDATE user_groups SET alle_newsletter = ? WHERE id = ?")
        .bind(i64::from(alle))
        .bind(gid)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM gruppe_newsletter WHERE group_id = ?")
        .bind(gid)
        .execute(&mut **tx)
        .await?;
    if !alle {
        for n in newsletter {
            sqlx::query(
                "INSERT IGNORE INTO gruppe_newsletter (group_id, newsletter_id) VALUES (?, ?)",
            )
            .bind(gid)
            .bind(n)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

/// Welche Sitzungen enden.
pub(crate) enum Sitzungen<'a> {
    /// Alle der Person, außer `behalten`.
    Person { user_id: u64, behalten: Option<u64> },
    /// Eine bestimmte, nur wenn sie der Person gehört.
    Eine { user_id: u64, sid: u64 },
    /// Die zu diesem Cookie-Token.
    Token(&'a str),
    /// Zum Zeitpunkt abgelaufene (auch nur im Leerlauf), höchstens 100 je Aufruf.
    Abgelaufen(DateTime<Utc>),
}

impl Sitzungen<'_> {
    pub(crate) fn alle(user_id: u64) -> Self {
        Self::Person {
            user_id,
            behalten: None,
        }
    }
}

/// Die einzige Stelle, die Sitzungen löscht. Liefert die Anzahl.
pub(crate) async fn sitzungen_loeschen(
    db: impl sqlx::Executor<'_, Database = sqlx::MySql>,
    welche: Sitzungen<'_>,
) -> sqlx::Result<u64> {
    let abfrage = match welche {
        // Ids beginnen bei 1: `id <> 0` behält keine.
        Sitzungen::Person { user_id, behalten } => {
            sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id <> ?")
                .bind(user_id)
                .bind(behalten.unwrap_or(0))
        }
        Sitzungen::Eine { user_id, sid } => {
            sqlx::query("DELETE FROM sessions WHERE id = ? AND user_id = ?")
                .bind(sid)
                .bind(user_id)
        }
        Sitzungen::Token(token) => sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(crate::hilfe::sha256_hex(token.as_bytes())),
        Sitzungen::Abgelaufen(now) => {
            sqlx::query("DELETE FROM sessions WHERE expires_at < ? OR last_seen < ? LIMIT 100")
                .bind(millis(now))
                .bind(millis(now - sitzung_leerlauf()))
        }
    };
    Ok(abfrage.execute(db).await?.rows_affected())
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
    // Abgelaufene Sitzungen nebenbei entfernen, auch die, die nur im Leerlauf abgelaufen sind.
    sitzungen_loeschen(&mut *tx, Sitzungen::Abgelaufen(now)).await?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, csrf, created_at, last_seen, expires_at, ip, confirmed_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .bind(&csrf)
    .bind(millis(now))
    .bind(millis(now))
    .bind(millis(now + sitzung_hoechstens()))
    .bind(ip)
    // Die Anmeldung hat gerade den Passkey geprüft.
    .bind(millis(now))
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

/// id, Benutzer, CSRF, zuletzt benutzt, Ende, zuletzt bestätigt.
type SitzungsZeile = (
    u64,
    u64,
    String,
    NaiveDateTime,
    NaiveDateTime,
    Option<NaiveDateTime>,
);

/// Liest eine Sitzung und verlängert den Leerlauf. `None`, wenn unbekannt, abgelaufen oder gesperrt.
pub async fn sitzung(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<Option<Sitzung>, StoreError> {
    if token.is_empty() {
        return Ok(None);
    }
    let row: Option<SitzungsZeile> = sqlx::query_as(
        "SELECT s.id, s.user_id, s.csrf, s.last_seen, s.expires_at, s.confirmed_at FROM sessions s \
         JOIN users u ON u.id = s.user_id WHERE s.token_hash = ? AND u.disabled_at IS NULL",
    )
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .fetch_optional(st.pool())
    .await?;
    let Some((sid, uid, csrf, last, exp, bestaetigt)) = row else {
        return Ok(None);
    };
    let jetzt = millis(now);
    if jetzt > exp || jetzt - last > sitzung_leerlauf() {
        sitzungen_loeschen(st.pool(), Sitzungen::Eine { user_id: uid, sid }).await?;
        return Ok(None);
    }
    sqlx::query("UPDATE sessions SET last_seen = ? WHERE id = ?")
        .bind(jetzt)
        .bind(sid)
        .execute(st.pool())
        .await?;
    let mandanten = mandanten_von(st, uid).await?;
    let mandant = mandanten.first().map_or(0, |m| m.0);
    let (paused, operator) = paused_of(st, uid).await?;
    let st = st.fuer(mandant);
    let zugriff = crate::rechte::zugriff(&st, uid).await?;
    Ok(Some(Sitzung {
        id: sid,
        bestaetigt,
        benutzer: benutzer(&st, uid).await?,
        rechte: zugriff.rechte(),
        zugriff,
        csrf,
        mandant,
        mandanten,
        paused,
        operator,
    }))
}

/// Deactivated customers of a member, and who to ask about them.
async fn paused_of(st: &Store, user_id: u64) -> Result<(Vec<String>, String), StoreError> {
    let paused: Vec<String> = sqlx::query_scalar(
        "SELECT m.name FROM mandanten m JOIN mandant_mitglieder k ON k.mandant_id = m.id AND k.user_id = ? \
         WHERE m.archived_at IS NOT NULL ORDER BY m.id",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?;
    let operator = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = ?")
        .bind(crate::mailserver::MANDANT)
        .fetch_one(st.pool())
        .await?;
    Ok((paused, operator))
}

pub async fn sitzung_beenden(st: &Store, token: &str) -> Result<(), StoreError> {
    sitzungen_loeschen(st.pool(), Sitzungen::Token(token)).await?;
    Ok(())
}

/// So lange gilt eine Prüfung des Passkeys für sensible Änderungen.
pub fn bestaetigung_gilt() -> Duration {
    Duration::minutes(5)
}

pub fn frisch_bestaetigt(s: &Sitzung, now: DateTime<Utc>) -> bool {
    s.bestaetigt
        .is_some_and(|t| millis(now) - t <= bestaetigung_gilt())
}

pub async fn sitzung_bestaetigen(
    st: &Store,
    sid: u64,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE sessions SET confirmed_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(sid)
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Kurzer Name des Geräts aus der Browser-Kennung (`User-Agent`).
pub fn geraet_aus(kennung: &str) -> &'static str {
    // Reihenfolge zählt: iPhones nennen auch „Mac OS X“, Android auch „Linux“.
    [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android-Gerät"),
        ("Macintosh", "Mac"),
        ("Windows", "Windows-PC"),
        ("Linux", "Linux-PC"),
    ]
    .iter()
    .find(|(teil, _)| kennung.contains(teil))
    .map_or(UNBEKANNTES_GERAET, |(_, name)| name)
}

const UNBEKANNTES_GERAET: &str = "Unbekanntes Gerät";

/// Merkt zur neuen Sitzung, von welchem Gerät sie kommt.
pub async fn sitzung_geraet(st: &Store, token: &str, geraet: &str) -> Result<(), StoreError> {
    sqlx::query("UPDATE sessions SET device = ? WHERE token_hash = ?")
        .bind(geraet)
        .bind(crate::hilfe::sha256_hex(token.as_bytes()))
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Ein angemeldetes Gerät.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Angemeldet {
    pub id: u64,
    pub geraet: String,
    pub aktuell: bool,
    pub zuletzt: NaiveDateTime,
}

/// Die noch gültigen Sitzungen der Person, die eigene (`aktuell`) zuerst.
pub async fn angemeldete_geraete(
    st: &Store,
    user_id: u64,
    aktuell: u64,
    now: DateTime<Utc>,
) -> Result<Vec<Angemeldet>, StoreError> {
    let zeilen: Vec<(u64, Option<String>, NaiveDateTime)> = sqlx::query_as(
        "SELECT id, device, last_seen FROM sessions WHERE user_id = ? AND expires_at >= ? AND last_seen >= ? \
         ORDER BY id = ? DESC, last_seen DESC, id DESC",
    )
    .bind(user_id)
    .bind(millis(now))
    .bind(millis(now - sitzung_leerlauf()))
    .bind(aktuell)
    .fetch_all(st.pool())
    .await?;
    Ok(zeilen
        .into_iter()
        .map(|(id, geraet, zuletzt)| Angemeldet {
            id,
            geraet: geraet.unwrap_or_else(|| UNBEKANNTES_GERAET.into()),
            aktuell: id == aktuell,
            zuletzt,
        })
        .collect())
}

/// Meldet eine eigene Sitzung ab.
pub async fn geraet_abmelden(st: &Store, user_id: u64, sid: u64) -> Result<(), StoreError> {
    let n = sitzungen_loeschen(st.pool(), Sitzungen::Eine { user_id, sid }).await?;
    (n == 1).then_some(()).ok_or(StoreError::NotFound)
}

/// Meldet alle Sitzungen der Person außer `behalten` ab.
pub async fn andere_abmelden(st: &Store, user_id: u64, behalten: u64) -> Result<(), StoreError> {
    let alle_anderen = Sitzungen::Person {
        user_id,
        behalten: Some(behalten),
    };
    sitzungen_loeschen(st.pool(), alle_anderen).await?;
    Ok(())
}

pub(crate) fn name_ok(name: &str) -> Result<&str, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    Ok(name)
}

/// Eigenen Namen ändern.
pub async fn name_setzen(
    st: &Store,
    user_id: u64,
    name: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = name_ok(name)?;
    let mut tx = st.pool().begin().await?;
    sqlx::query("UPDATE users SET name = ? WHERE id = ?")
        .bind(name)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let mandant = konto_mandant(&mut *tx, user_id).await?;
    protokollieren(
        &mut *tx,
        mandant,
        Some(user_id),
        "web",
        "konto.name",
        ("user", Some(user_id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Merkt eine neue Anmelde-Adresse vor und liefert das Token für den Link an sie. `None`, wenn die Adresse
/// schon zu einem anderen Zugang gehört (die Oberfläche antwortet trotzdem gleich).
pub async fn adresswechsel_anfordern(
    st: &Store,
    user_id: u64,
    email: &str,
    now: DateTime<Utc>,
) -> Result<Option<String>, StoreError> {
    let vergeben: Option<u64> = sqlx::query_scalar("SELECT id FROM users WHERE email_norm = ?")
        .bind(crate::store::norm_key(email))
        .fetch_optional(st.pool())
        .await?;
    match vergeben {
        Some(id) if id == user_id => {
            return Err(StoreError::State("Das ist schon Ihre Adresse.".into()));
        }
        Some(_) => return Ok(None),
        None => {}
    }
    let token = crate::links::new_token();
    let mut tx = st.pool().begin().await?;
    // Nur der neueste Link gilt.
    sqlx::query("DELETE FROM login_email_changes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO login_email_changes (user_id, token_hash, email, expires_at) VALUES (?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(crate::hilfe::sha256_hex(token.as_bytes()))
    .bind(email)
    .bind(millis(now + link_ttl()))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(token))
}

const ADRESSLINK: &str = "SELECT c.id, c.user_id, c.email, c.expires_at FROM login_email_changes c \
     JOIN users u ON u.id = c.user_id WHERE c.token_hash = ? AND c.used_at IS NULL AND u.disabled_at IS NULL";

/// Die neue Adresse hinter einem Bestätigungslink, ohne ihn zu verbrauchen.
pub async fn adresswechsel_pruefen(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let row: Option<(u64, u64, String, NaiveDateTime)> = sqlx::query_as(ADRESSLINK)
        .bind(crate::hilfe::sha256_hex(token.as_bytes()))
        .fetch_optional(st.pool())
        .await?;
    match row {
        None => Err(StoreError::NotFound),
        Some((_, _, _, ende)) if millis(now) > ende => Err(StoreError::Expired),
        Some((_, _, email, _)) => Ok(email),
    }
}

/// Löst den Bestätigungslink ein; offene Einrichtungslinks an die alte Adresse gelten danach nicht mehr.
/// Liefert Benutzer-ID, alte und neue Adresse.
pub async fn adresswechsel_bestaetigen(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<(u64, String, String), StoreError> {
    let mut tx = st.pool().begin().await?;
    let row: Option<(u64, u64, String, NaiveDateTime)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{ADRESSLINK} FOR UPDATE")))
            .bind(crate::hilfe::sha256_hex(token.as_bytes()))
            .fetch_optional(&mut *tx)
            .await?;
    let (id, uid, neu, ende) = row.ok_or(StoreError::NotFound)?;
    if millis(now) > ende {
        return Err(StoreError::Expired);
    }
    let alt: String = sqlx::query_scalar("SELECT email FROM users WHERE id = ?")
        .bind(uid)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE users SET email = ? WHERE id = ?")
        .bind(&neu)
        .bind(uid)
        .execute(&mut *tx)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => StoreError::State(SCHON_DA.into()),
            _ => e.into(),
        })?;
    sqlx::query("UPDATE login_email_changes SET used_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE setup_links SET used_at = ? WHERE user_id = ? AND used_at IS NULL")
        .bind(millis(now))
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    let mandant = konto_mandant(&mut *tx, uid).await?;
    protokollieren(
        &mut *tx,
        mandant,
        Some(uid),
        "web",
        "konto.adresse",
        ("user", Some(uid)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok((uid, alt, neu))
}

/// When a setup link expires, and whether using it replaces the access that exists.
pub async fn link_info(st: &Store, link_id: u64) -> Result<(NaiveDateTime, bool), StoreError> {
    Ok(
        sqlx::query_as("SELECT expires_at, replaces_access FROM setup_links WHERE id = ?")
            .bind(link_id)
            .fetch_one(st.pool())
            .await?,
    )
}

/// A setup link for the administration to pass on, without a mail. Only while the access was never set up: afterwards
/// it would let somebody sign in as another person.
pub async fn hand_over_link(
    st: &Store,
    user_id: u64,
    actor: u64,
    way: &str,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    konto_pruefen(st, user_id, Some(actor)).await?;
    let person = benutzer(st, user_id).await?;
    if user_id == actor {
        return Err(StoreError::State(OWN_LINK.into()));
    }
    if person.gesperrt {
        return Err(StoreError::State(
            "Der Zugang ist gesperrt. Bitte erst entsperren.".into(),
        ));
    }
    if person.eingerichtet || person.letzte_anmeldung.is_some() {
        return Err(StoreError::State(
            "Der Zugang ist schon eingerichtet. Zum Neueinrichten „Zugang zurücksetzen“ wählen."
                .into(),
        ));
    }
    // With one customer every administration may edit every account, but not take over one that may do more.
    if ist_superadmin(st, user_id).await? && !ist_superadmin(st, actor).await? {
        return Err(StoreError::Forbidden(PERSON_EXCEEDS.into()));
    }
    let mut tx = st.pool().begin().await?;
    require_person(&mut tx, st.mandant(), Some(actor), user_id).await?;
    let token = link_eintragen(&mut tx, user_id, None, einladung_ttl(), now, false).await?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        Some(actor),
        way,
        "benutzer.link_shown",
        ("user", Some(user_id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(token)
}

/// A link by mail from the administration: the invitation again while the access was never set up, afterwards a reset
/// (using the link removes the old password and passkeys).
pub async fn link_neu(
    st: &Store,
    user_id: u64,
    von: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(Benutzer, String), StoreError> {
    konto_pruefen(st, user_id, von).await?;
    let b = benutzer(st, user_id).await?;
    if b.gesperrt {
        return Err(StoreError::State(
            "Der Zugang ist gesperrt. Bitte erst entsperren.".into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    require_person(&mut tx, st.mandant(), von, user_id).await?;
    let reset = b.eingerichtet;
    if reset && von == Some(user_id) {
        return Err(StoreError::State(OWN_LINK.into()));
    }
    let token = link_eintragen(&mut tx, user_id, None, einladung_ttl(), now, reset).await?;
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        way,
        if reset {
            "benutzer.reset"
        } else {
            "benutzer.link"
        },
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
    let token = link_eintragen(&mut tx, id, Some(ip), link_ttl(), now, false).await?;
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
    crate::anmeldung::replace_access(&mut tx, lid, uid, Some(pid)).await?;
    // Einrichten meldet gleich an: Das ist die erste Benutzung dieses Passkeys.
    sqlx::query("UPDATE passkeys SET last_used_at = ? WHERE id = ?")
        .bind(millis(now))
        .bind(pid)
        .execute(&mut *tx)
        .await?;
    sitzungen_loeschen(&mut *tx, Sitzungen::alle(uid)).await?;
    crate::anmeldung::alles_vergessen(&mut tx, uid).await?;
    // Ein neuer Passkey über den Link ist auch eine Wiederherstellung.
    crate::anmeldung::offene_wege_schliessen(&mut tx, uid).await?;
    crate::anmeldung::assistenten_trennen(&mut tx, uid, now).await?;
    let mandant = konto_mandant(&mut *tx, uid).await?;
    protokollieren(
        &mut *tx,
        mandant,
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
        "versand" | "newsletter" => "Newsletter",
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

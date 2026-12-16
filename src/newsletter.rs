//! Mehrere Newsletter je Kunde (Konzept `docs/konzept/mehrfach-newsletter.md`), Stufe B: Datenmodell.
//!
//! Ab Stufe C arbeiten die öffentlichen Wege auf `abos` (`abos.rs`), `contacts` spiegelt die Person. Bei nur
//! einem Newsletter sind beide eins zu eins: Was die Verwaltung an `contacts` ändert, folgt in derselben
//! Transaktion nach `abos` (`abo_abgleichen`), ebenso nach jeder Migration (`abgleichen`).
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};
use sqlx::MySqlConnection;

/// Werte der Umgebung, die einmalig in „Newsletter 1“ des ersten Kunden wandern.
#[derive(Debug, Clone)]
pub struct EnvWerte {
    pub ueberschrift: String,
    pub einleitung: String,
    pub knopf: String,
    pub thema: String,
    pub akzentfarbe: String,
    pub einwilligung_version: String,
    pub rueckmeldung_an: Vec<String>,
    pub pruefadressen: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Pruefung {
    pub zeilen: Vec<String>,
    pub abweichungen: Vec<String>,
}

/// Legt „Newsletter 1“ für einen Kunden an, wenn er noch keinen Newsletter hat; Texte und Website-Anbindung
/// des Kunden werden kopiert (der Kunde behält sie als Vorgabe).
pub async fn newsletter_1_anlegen(
    conn: &mut MySqlConnection,
    mandant: u64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name, standard, akzentfarbe, ueberschrift, einleitung, knopf, \
           thema, rueckmeldung_an, pruefadressen, website_schluessel, turnstile_secret) \
         SELECT m.id, 'newsletter-1', 'Newsletter 1', 1, m.akzentfarbe, m.ueberschrift, m.einleitung, m.knopf, m.thema, \
           m.rueckmeldung_an, m.pruefadressen, m.website_schluessel, m.turnstile_secret \
         FROM mandanten m WHERE m.id = ? AND NOT EXISTS (SELECT 1 FROM newsletters n WHERE n.mandant_id = m.id)",
    )
    .bind(mandant)
    .execute(conn)
    .await?;
    Ok(())
}

/// Spalten, die von `contacts` nach `abos` laufen. „bereinigt“ steht im Abo als abgemeldet.
// nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
const KOPIE: &str = "INSERT INTO abos (contact_id, newsletter_id, status, source, consent_text_version, signup_at, \
       signup_ip, confirmed_at, confirm_ip, unsubscribed_at, confirm_token, confirm_expires_at, unsubscribe_token, \
       request_at, request_ip, request_source, request_consent_version, created_at) \
     SELECT c.id, n.id, IF(c.status = 'cleaned', 'unsubscribed', c.status), c.source, c.consent_text_version, \
       c.signup_at, c.signup_ip, c.confirmed_at, c.confirm_ip, c.unsubscribed_at, c.confirm_token, \
       c.confirm_expires_at, c.unsubscribe_token, c.request_at, c.request_ip, c.request_source, \
       c.request_consent_version, c.created_at \
     FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.standard = 1 \
     WHERE (SELECT COUNT(*) FROM newsletters x WHERE x.mandant_id = c.mandant_id) = 1";
const AKTUALISIERT: &str = " ON DUPLICATE KEY UPDATE status = VALUES(status), source = VALUES(source), \
       consent_text_version = VALUES(consent_text_version), signup_at = VALUES(signup_at), \
       signup_ip = VALUES(signup_ip), confirmed_at = VALUES(confirmed_at), confirm_ip = VALUES(confirm_ip), \
       unsubscribed_at = VALUES(unsubscribed_at), confirm_token = VALUES(confirm_token), \
       confirm_expires_at = VALUES(confirm_expires_at), unsubscribe_token = VALUES(unsubscribe_token), \
       request_at = VALUES(request_at), request_ip = VALUES(request_ip), request_source = VALUES(request_source), \
       request_consent_version = VALUES(request_consent_version)";

/// Zieht das Abo einer Person nach (Spiegel, solange ein Kunde genau einen Newsletter hat).
pub async fn abo_abgleichen(conn: &mut MySqlConnection, contact: u64) -> Result<(), sqlx::Error> {
    let q = format!("{KOPIE} AND c.id = ?{AKTUALISIERT}");
    sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(contact)
        .execute(conn)
        .await?;
    Ok(())
}

/// Zieht alle Abos eines Kunden nach (Import).
pub async fn kunde_abgleichen(conn: &mut MySqlConnection, mandant: u64) -> Result<(), sqlx::Error> {
    let q = format!("{KOPIE} AND c.mandant_id = ?{AKTUALISIERT}");
    sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(mandant)
        .execute(conn)
        .await?;
    Ok(())
}

/// Nach jeder Migration (auch nach einem Rückweg und erneutem Update): jeder Kunde hat einen Newsletter,
/// jede Ausgabe gehört zu einem, jede Person hat ihr Abo.
pub async fn abgleichen(st: &Store) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let kunden: Vec<u64> = sqlx::query_scalar("SELECT id FROM mandanten ORDER BY id")
        .fetch_all(&mut *tx)
        .await?;
    for k in kunden {
        newsletter_1_anlegen(&mut tx, k).await?;
    }
    // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
    sqlx::query(
        "UPDATE campaigns k JOIN newsletters n ON n.mandant_id = k.mandant_id AND n.standard = 1 \
         SET k.newsletter_id = n.id WHERE k.newsletter_id IS NULL",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!("{KOPIE}{AKTUALISIERT}")))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Prüfzahlen je Kunde (Kontakte gegen Abos, Status, Tokens) und Waisen. Leere `abweichungen`: in Ordnung.
pub async fn pruefen(st: &Store) -> Result<Pruefung, StoreError> {
    let mut p = Pruefung::default();
    let kunden: Vec<(u64,)> = sqlx::query_as("SELECT id FROM mandanten ORDER BY id")
        .fetch_all(st.pool())
        .await?;
    for (k,) in kunden {
        // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
        let (nl, kontakte, abos, angem, wartend, abgem): (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM newsletters WHERE mandant_id = ?), \
               COUNT(c.id), COUNT(a.id), COUNT(CASE WHEN a.status = 'subscribed' THEN 1 END), \
               COUNT(CASE WHEN a.status = 'pending' THEN 1 END), COUNT(CASE WHEN a.status = 'unsubscribed' THEN 1 END) \
             FROM contacts c LEFT JOIN abos a ON a.contact_id = c.id WHERE c.mandant_id = ?",
        )
        .bind(k)
        .bind(k)
        .fetch_one(st.pool())
        .await?;
        p.zeilen.push(format!(
            "Kunde {k}: {nl} Newsletter, {kontakte} Kontakte, {abos} Abos (angemeldet {angem}, wartend {wartend}, abgemeldet {abgem})"
        ));
        if nl == 0 {
            p.abweichungen.push(format!("Kunde {k}: kein Newsletter"));
        }
        if nl != 1 {
            continue; // ab dem zweiten Newsletter ist der Spiegel nicht mehr eins zu eins
        }
        if kontakte != abos {
            p.abweichungen
                .push(format!("Kunde {k}: {kontakte} Kontakte, aber {abos} Abos"));
        }
        // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
        let status: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id WHERE c.mandant_id = ? \
             AND a.status <> IF(c.status = 'cleaned', 'unsubscribed', c.status)",
        )
        .bind(k)
        .fetch_one(st.pool())
        .await?;
        if status > 0 {
            p.abweichungen
                .push(format!("Kunde {k}: bei {status} Abos weicht der Status ab"));
        }
        // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
        let tokens: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id WHERE c.mandant_id = ? \
             AND NOT (a.confirm_token <=> c.confirm_token AND a.unsubscribe_token <=> c.unsubscribe_token)",
        )
        .bind(k)
        .fetch_one(st.pool())
        .await?;
        if tokens > 0 {
            p.abweichungen.push(format!(
                "Kunde {k}: bei {tokens} Abos weichen Bestätigungs- oder Abmelde-Token ab"
            ));
        }
    }
    let ohne: Vec<u64> =
        // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
        sqlx::query_scalar("SELECT id FROM campaigns WHERE newsletter_id IS NULL ORDER BY id")
            .fetch_all(st.pool())
            .await?;
    for id in ohne {
        p.abweichungen
            .push(format!("Versand {id} gehört zu keinem Newsletter"));
    }
    // nl-frei: Systemlauf: Umzug und Prüfzahlen von Stufe B (Kundenebene)
    let waisen: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
         JOIN contacts c ON c.id = a.contact_id WHERE n.mandant_id <> c.mandant_id",
    )
    .fetch_one(st.pool())
    .await?;
    if waisen > 0 {
        p.abweichungen.push(format!(
            "{waisen} Abos verbinden Person und Newsletter verschiedener Kunden"
        ));
    }
    Ok(p)
}

/// Einwilligungsversion, wenn der Newsletter keine eigene hat.
pub const STANDARD_EINWILLIGUNG: &str = "2026-12";

/// Einwilligungsversion des Standard-Newsletters dieses Kunden; sie steht bei den Anmeldungen als Nachweis.
pub async fn einwilligung_version(st: &Store) -> Result<String, StoreError> {
    let v: Option<Option<String>> = sqlx::query_scalar(
        "SELECT einwilligung_version FROM newsletters WHERE mandant_id = ? AND standard = 1",
    )
    .bind(st.mandant())
    .fetch_optional(st.pool())
    .await?;
    Ok(v.flatten().unwrap_or_else(|| STANDARD_EINWILLIGUNG.into()))
}

/// Übernimmt Werte der Umgebung einmalig in „Newsletter 1“ und in die Angaben des ersten Kunden (seine Vorgabe
/// für alle Newsletter); leere Felder werden gefüllt, gesetzte bleiben. Danach gilt nur noch die Verwaltung,
/// auch wenn die Umgebung noch Werte trägt. Zwei Marker, weil Installationen nach Stufe B Newsletter 1 schon
/// gefüllt haben, der Kunde aber bis jetzt dauerhaft auf die Umgebung zurückfiel; er bekommt dann die Werte von
/// Newsletter 1. `true`: es wurde etwas übernommen.
pub async fn env_uebernehmen(
    st: &Store,
    env: &EnvWerte,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let mut tx = st.pool().begin().await?;
    newsletter_1_anlegen(&mut tx, crate::mailserver::MANDANT).await?;
    let (id, schon): (u64, Option<chrono::NaiveDateTime>) = sqlx::query_as(
        "SELECT id, env_uebernommen FROM newsletters WHERE mandant_id = ? AND standard = 1 FOR UPDATE",
    )
    .bind(crate::mailserver::MANDANT)
    .fetch_one(&mut *tx)
    .await?;
    let kunde_schon: Option<chrono::NaiveDateTime> =
        sqlx::query_scalar("SELECT angaben_uebernommen FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(crate::mailserver::MANDANT)
            .fetch_one(&mut *tx)
            .await?;
    if schon.is_some() && kunde_schon.is_some() {
        return Ok(false);
    }
    if schon.is_none() {
        let fuellen = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        sqlx::query(
            "UPDATE newsletters SET ueberschrift = COALESCE(ueberschrift, ?), einleitung = COALESCE(einleitung, ?), \
               knopf = COALESCE(knopf, ?), thema = COALESCE(thema, ?), akzentfarbe = COALESCE(akzentfarbe, ?), \
               einwilligung_version = COALESCE(einwilligung_version, ?), \
               rueckmeldung_an = COALESCE(rueckmeldung_an, ?), pruefadressen = COALESCE(pruefadressen, ?), \
               env_uebernommen = ? WHERE id = ?",
        )
        .bind(fuellen(&env.ueberschrift))
        .bind(fuellen(&env.einleitung))
        .bind(fuellen(&env.knopf))
        .bind(fuellen(&env.thema))
        .bind(fuellen(&env.akzentfarbe))
        .bind(fuellen(&env.einwilligung_version))
        .bind(fuellen(&env.rueckmeldung_an.join(", ")))
        .bind(fuellen(&env.pruefadressen.join(", ")))
        .bind(millis(now))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    if kunde_schon.is_none() {
        sqlx::query(
            "UPDATE mandanten m JOIN newsletters n ON n.id = ? SET \
               m.ueberschrift = COALESCE(m.ueberschrift, n.ueberschrift), \
               m.einleitung = COALESCE(m.einleitung, n.einleitung), m.knopf = COALESCE(m.knopf, n.knopf), \
               m.thema = COALESCE(m.thema, n.thema), m.akzentfarbe = COALESCE(m.akzentfarbe, n.akzentfarbe), \
               m.rueckmeldung_an = COALESCE(m.rueckmeldung_an, n.rueckmeldung_an), \
               m.pruefadressen = COALESCE(m.pruefadressen, n.pruefadressen), m.angaben_uebernommen = ? \
             WHERE m.id = ?",
        )
        .bind(id)
        .bind(millis(now))
        .bind(crate::mailserver::MANDANT)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

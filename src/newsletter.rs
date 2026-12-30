//! Several newsletters per customer (concept `docs/konzept/mehrfach-newsletter.md`), stage B: data model.
//!
//! From stage C on the public ways work on `abos` (`abos.rs`), `contacts` mirrors the person. With only one newsletter
//! both are one to one: what the administration changes in `contacts` follows into `abos` in the same transaction
//! (`abo_abgleichen`), and also after every migration (`abgleichen`).
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};
use sqlx::MySqlConnection;

#[derive(Debug, Default)]
pub struct Pruefung {
    pub zeilen: Vec<String>,
    pub abweichungen: Vec<String>,
}

/// Creates „Newsletter 1“ for a customer that has no newsletter yet; texts and website connection of the customer are
/// copied (the customer keeps them as the default).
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

/// Columns that flow from `contacts` to `abos`. „bereinigt“ is stored as unsubscribed in the subscription.
// nl-frei: Systemlauf: migration and check figures of stage B (customer level)
macro_rules! kopie_kopf {
    () => {
        // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
        "INSERT INTO abos (contact_id, newsletter_id, status, source, consent_text_version, signup_at, \
       signup_ip, confirmed_at, confirm_ip, unsubscribed_at, confirm_token, confirm_expires_at, unsubscribe_token, \
       request_at, request_ip, request_source, request_consent_version, created_at, ohne_bestaetigung) \
     SELECT c.id, n.id, IF(c.status = 'cleaned', 'unsubscribed', c.status), c.source, c.consent_text_version, \
       c.signup_at, c.signup_ip, c.confirmed_at, c.confirm_ip, c.unsubscribed_at, c.confirm_token, \
       c.confirm_expires_at, c.unsubscribe_token, c.request_at, c.request_ip, c.request_source, \
       c.request_consent_version, c.created_at, c.ohne_bestaetigung "
    };
}
const KOPIE: &str = concat!(
    kopie_kopf!(),
    // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
    "FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.standard = 1 \
     WHERE (SELECT COUNT(*) FROM newsletters x WHERE x.mandant_id = c.mandant_id) = 1"
);
// `confirm_method` comes before `confirmed_at`: MariaDB assigns from left to right, and only a new confirmation
// makes the recorded way of confirming obsolete.
const AKTUALISIERT: &str = " ON DUPLICATE KEY UPDATE status = VALUES(status), source = VALUES(source), \
       consent_text_version = VALUES(consent_text_version), signup_at = VALUES(signup_at), \
       signup_ip = VALUES(signup_ip), \
       confirm_method = IF(abos.confirmed_at <=> VALUES(confirmed_at), abos.confirm_method, NULL), \
       confirmed_at = VALUES(confirmed_at), confirm_ip = VALUES(confirm_ip), \
       unsubscribed_at = VALUES(unsubscribed_at), confirm_token = VALUES(confirm_token), \
       confirm_expires_at = VALUES(confirm_expires_at), unsubscribe_token = VALUES(unsubscribe_token), \
       request_at = VALUES(request_at), request_ip = VALUES(request_ip), request_source = VALUES(request_source), \
       request_consent_version = VALUES(request_consent_version), ohne_bestaetigung = VALUES(ohne_bestaetigung)";

/// Updates a person's subscription (mirror, as long as a customer has exactly one newsletter).
pub async fn abo_abgleichen(conn: &mut MySqlConnection, contact: u64) -> Result<(), sqlx::Error> {
    let q = format!("{KOPIE} AND c.id = ?{AKTUALISIERT}");
    sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(contact)
        .execute(conn)
        .await?;
    Ok(())
}

/// Does the customer have more than one newsletter? Only then does „gewählter Newsletter“ separate people; with one,
/// every person of the customer belongs to it (the mirror of stage B).
pub async fn hat_mehrere(conn: &mut MySqlConnection, mandant: u64) -> Result<bool, sqlx::Error> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM newsletters WHERE mandant_id = ?")
        .bind(mandant)
        .fetch_one(conn)
        .await?;
    Ok(n > 1)
}

/// Creates the subscription of a new person in the chosen newsletter (state of the person, no subscriptions yet). For a
/// customer with exactly one newsletter this is the same as `abo_abgleichen`; with several, only this way creates the
/// subscription, and only in the chosen one.
pub async fn abo_anlegen(
    conn: &mut MySqlConnection,
    contact: u64,
    newsletter: u64,
) -> Result<(), sqlx::Error> {
    // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`),
    // others count as „fremd“
    let q = format!(
        "{}FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.id = ? WHERE c.id = ?{AKTUALISIERT}",
        kopie_kopf!()
    );
    sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(newsletter)
        .bind(contact)
        .execute(conn)
        .await?;
    Ok(())
}

/// Updates all subscriptions of a customer (import).
pub async fn kunde_abgleichen(conn: &mut MySqlConnection, mandant: u64) -> Result<(), sqlx::Error> {
    let q = format!("{KOPIE} AND c.mandant_id = ?{AKTUALISIERT}");
    sqlx::query(sqlx::AssertSqlSafe(q))
        .bind(mandant)
        .execute(conn)
        .await?;
    Ok(())
}

/// After every migration (also after a rollback and renewed update): every customer has a newsletter, every issue
/// belongs to one, every person has their subscription.
pub async fn abgleichen(st: &Store) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let kunden: Vec<u64> = sqlx::query_scalar("SELECT id FROM mandanten ORDER BY id")
        .fetch_all(&mut *tx)
        .await?;
    for k in kunden {
        newsletter_1_anlegen(&mut tx, k).await?;
    }
    // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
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

/// Check figures per customer (contacts against subscriptions, status, tokens) and orphans. Empty `abweichungen`: all
/// right.
pub async fn pruefen(st: &Store) -> Result<Pruefung, StoreError> {
    let mut p = Pruefung::default();
    let kunden: Vec<(u64,)> = sqlx::query_as("SELECT id FROM mandanten ORDER BY id")
        .fetch_all(st.pool())
        .await?;
    for (k,) in kunden {
        // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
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
            "Newsletter {k}: {nl} Listen, {kontakte} Kontakte, {abos} Abos (angemeldet {angem}, wartend {wartend}, abgemeldet {abgem})"
        ));
        if nl == 0 {
            p.abweichungen.push(format!("Newsletter {k}: keine Liste"));
        }
        if nl != 1 {
            continue; // from the second newsletter on the mirror is no longer one to one
        }
        if kontakte != abos {
            p.abweichungen.push(format!(
                "Newsletter {k}: {kontakte} Kontakte, aber {abos} Abos"
            ));
        }
        // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
        let status: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id WHERE c.mandant_id = ? \
             AND a.status <> IF(c.status = 'cleaned', 'unsubscribed', c.status)",
        )
        .bind(k)
        .fetch_one(st.pool())
        .await?;
        if status > 0 {
            p.abweichungen.push(format!(
                "Newsletter {k}: bei {status} Abos weicht der Status ab"
            ));
        }
        // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
        let tokens: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id WHERE c.mandant_id = ? \
             AND NOT (a.confirm_token <=> c.confirm_token AND a.unsubscribe_token <=> c.unsubscribe_token)",
        )
        .bind(k)
        .fetch_one(st.pool())
        .await?;
        if tokens > 0 {
            p.abweichungen.push(format!(
                "Newsletter {k}: bei {tokens} Abos weichen Bestätigungs- oder Abmelde-Token ab"
            ));
        }
    }
    let ohne: Vec<u64> =
        // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
        sqlx::query_scalar("SELECT id FROM campaigns WHERE newsletter_id IS NULL ORDER BY id")
            .fetch_all(st.pool())
            .await?;
    for id in ohne {
        p.abweichungen
            .push(format!("Versand {id} gehört zu keinem Newsletter"));
    }
    // nl-frei: Systemlauf: migration and check figures of stage B (customer level)
    let waisen: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
         JOIN contacts c ON c.id = a.contact_id WHERE n.mandant_id <> c.mandant_id",
    )
    .fetch_one(st.pool())
    .await?;
    if waisen > 0 {
        p.abweichungen.push(format!(
            "{waisen} Abos verbinden Person und Liste verschiedener Newsletter"
        ));
    }
    Ok(p)
}

/// Wording for the log.
pub fn mail_wort(an: bool) -> &'static str {
    if an {
        "Bestätigungs-Mail an"
    } else {
        "Bestätigungs-Mail aus"
    }
}

/// Changes name, identifier and confirmation mail of a newsletter of this customer; `None` leaves the value as it is.
/// The caller checks the rights (`newsletter.bearbeiten` for the name, `newsletter.verwalten` for the identifier). Both
/// values stay unique within the customer, also against each other: the assistant finds a newsletter by name or
/// identifier.
#[allow(clippy::too_many_arguments)]
pub async fn aendern(
    st: &Store,
    id: u64,
    name: Option<&str>,
    kennung: Option<&str>,
    bestaetigungsmail: Option<bool>,
    von: Option<u64>,
    kanal: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = name.map(str::trim);
    if name
        .is_some_and(|n| n.is_empty() || n.chars().count() > 200 || n.chars().any(char::is_control))
    {
        return Err(StoreError::State(
            "Bitte einen Namen mit 1 bis 200 Zeichen ohne Zeilenumbruch eingeben.".into(),
        ));
    }
    if kennung.is_some_and(|k| {
        k.is_empty()
            || k.len() > 40
            || k.starts_with('-')
            || k.ends_with('-')
            || !k
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    }) {
        return Err(StoreError::State(
            "Die Kennung darf 1 bis 40 Kleinbuchstaben, Ziffern und Bindestriche enthalten, \
             nicht am Anfang oder Ende einen Bindestrich."
                .into(),
        ));
    }
    let mut tx = st.pool().begin().await?;
    // Lock all rows of the customer: this way two changes cannot assign the same name.
    let alle: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kennung, name FROM newsletters WHERE mandant_id = ? ORDER BY id FOR UPDATE",
    )
    .bind(st.mandant())
    .fetch_all(&mut *tx)
    .await?;
    let (_, alte_kennung, alter_name) = alle
        .iter()
        .find(|(n, _, _)| *n == id)
        .ok_or(StoreError::NotFound)?;
    let vergeben = |wert: &str| {
        let wert = wert.to_lowercase();
        alle.iter()
            .any(|(n, k, nm)| *n != id && (k.to_lowercase() == wert || nm.to_lowercase() == wert))
    };
    if let Some(w) = [name, kennung].into_iter().flatten().find(|w| vergeben(w)) {
        return Err(StoreError::State(format!(
            "„{w}“ gehört schon zu einem anderen Newsletter."
        )));
    }
    let neuer_name = name.unwrap_or(alter_name);
    let neue_kennung = kennung.unwrap_or(alte_kennung);
    sqlx::query(
        "UPDATE newsletters SET name = ?, kennung = ?, bestaetigungsmail = COALESCE(?, bestaetigungsmail) \
         WHERE id = ?",
    )
        .bind(neuer_name)
        .bind(neue_kennung)
        .bind(bestaetigungsmail)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // The one list is the newsletter: its name is the newsletter's name.
    if name.is_some() && alle.len() == 1 {
        let unit = crate::customer::check_name(&mut tx, neuer_name, st.mandant()).await?;
        sqlx::query("UPDATE mandanten SET name = ? WHERE id = ?")
            .bind(unit)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
    }
    crate::benutzer::protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        kanal,
        "newsletter.aendern",
        ("newsletter", Some(id)),
        &format!(
            "Name: {neuer_name}; Kennung: {neue_kennung}{}",
            bestaetigungsmail.map_or(String::new(), |an| format!("; {}", mail_wort(an)))
        ),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Consent version if the newsletter has none of its own.
pub const STANDARD_EINWILLIGUNG: &str = "2026-12";

/// The sentence next to the checkbox of the signup page, shown read-only in the administration and to the assistant.
/// The page itself writes it in `App.svelte`; the browser test holds both together.
pub fn consent_sentence(sender: &str) -> String {
    let newsletter = if sender.is_empty() {
        "unseren Newsletter".to_string()
    } else {
        format!("den Newsletter von {sender}")
    };
    format!(
        "Ich möchte {newsletter} per E-Mail erhalten. Die Abmeldung ist jederzeit über den Link in jeder E-Mail \
         möglich."
    )
}

/// Consent version of the standard newsletter of this customer; it is stored with the signups as proof.
pub async fn einwilligung_version(st: &Store) -> Result<String, StoreError> {
    let v: Option<Option<String>> = sqlx::query_scalar(
        "SELECT einwilligung_version FROM newsletters WHERE mandant_id = ? AND standard = 1",
    )
    .bind(st.mandant())
    .fetch_optional(st.pool())
    .await?;
    Ok(v.flatten().unwrap_or_else(|| STANDARD_EINWILLIGUNG.into()))
}

/// Whether the signup form of the standard newsletter requires a confirmation mail (default yes).
pub async fn bestaetigungsmail(st: &Store) -> Result<bool, StoreError> {
    let v: Option<bool> = sqlx::query_scalar(
        "SELECT bestaetigungsmail FROM newsletters WHERE mandant_id = ? AND standard = 1",
    )
    .bind(st.mandant())
    .fetch_optional(st.pool())
    .await?;
    Ok(v.unwrap_or(true))
}

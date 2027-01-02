//! Sign-in with e-mail and password (card CE6D8F74): password rules, Argon2id, codes from the authenticator app (RFC
//! 6238), mail code and remembered devices. Lockout and mails are in `verwaltung`.

use crate::encryption::EncryptionKey;
use crate::store::{Store, StoreError, millis};
use crate::util::sha256_hex;
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use std::sync::LazyLock;

pub const PASSWORT_MIN: usize = 12;
const PASSWORT_MAX: usize = 128;
/// How long a mail code or the second step is valid, with at most this many attempts.
pub const VORGANG_MIN: i64 = 10;
const VORGANG_VERSUCHE: u32 = 5;
pub const GERAET_TAGE: i64 = 90;
const WIEDERHERSTELLUNG: usize = 10;

// ------------------------------------------------------------------------------------- Password rules

/// Common words; a password made only of them (plus digits and symbols) is rejected.
const HAEUFIG: &str = "passwort password kennwort hallo willkommen welcome sommer winter herbst fruehling \
    praxis zahnarzt arzt doktor team buero computer internet newsletter verwaltung admin administrator \
    geheim sicher test testtest letmein monkey dragon master login user iloveyou ichliebedich liebe \
    schatz mausi sonne sonnenschein fussball bayern dortmund schalke berlin hamburg muenchen koeln \
    januar februar maerz april mai juni juli august september oktober november dezember montag freitag \
    sonntag mein meine dein der die das und neu alt qwertz qwerty qwertzuiop asdfghjkl yxcvbnm abc abcd \
    abcdef aaa xxx";

/// Common passwords of 12 characters or more that the word list does not catch.
const BEKANNT: &str = "1q2w3e4r5t6z 1q2w3e4r5t6y q1w2e3r4t5z6 q1w2e3r4t5y6 1qaz2wsx3edc qazwsxedcrfv \
    1a2b3c4d5e6f 123qweasdyxc 123qwe123qwe zaq12wsxcde3 147258369147 112233445566 121212121212 \
    123123123123 654321654321 passw0rd1234 p@ssw0rd1234 p4ssw0rd1234";

const REIHEN: [&str; 3] = [
    "01234567890123456789012345678901234567890",
    "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
    "qwertzuiopasdfghjklyxcvbnmqwertzuiopasdfghjklyxcvbnm",
];

fn einfach(s: &str) -> String {
    s.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

/// Can `s` be composed entirely of common words?
fn nur_haeufige_woerter(s: &str) -> bool {
    let mut geht = vec![false; s.len() + 1];
    geht[0] = true;
    for i in 0..s.len() {
        if geht[i] {
            for w in HAEUFIG.split_whitespace() {
                if s.as_bytes()[i..].starts_with(w.as_bytes()) {
                    geht[i + w.len()] = true;
                }
            }
        }
    }
    geht[s.len()]
}

/// Checks a new password. `kontext`: name, address, customer name (none of them may appear in it).
pub fn passwort_pruefen(passwort: &str, kontext: &[&str]) -> Result<(), &'static str> {
    let n = passwort.chars().count();
    if n < PASSWORT_MIN {
        return Err("Das Passwort braucht mindestens 12 Zeichen.");
    }
    if n > PASSWORT_MAX {
        return Err("Das Passwort darf höchstens 128 Zeichen haben.");
    }
    const ZU_EINFACH: &str = "Dieses Passwort ist zu leicht zu erraten. Nehmen Sie zum Beispiel vier Wörter, die nichts miteinander zu tun haben.";
    let p = einfach(passwort);
    let mut verschieden: Vec<char> = p.chars().collect();
    verschieden.sort_unstable();
    verschieden.dedup();
    let buchstaben: String = p.chars().filter(char::is_ascii_lowercase).collect();
    if verschieden.len() < 5
        || REIHEN.iter().any(|r| r.contains(&p))
        || BEKANNT.split_whitespace().any(|b| b == p)
        || (!buchstaben.is_empty() && nur_haeufige_woerter(&buchstaben))
    {
        return Err(ZU_EINFACH);
    }
    let nah: String = p.chars().filter(|c| c.is_alphanumeric()).collect();
    for k in kontext {
        let k = einfach(k);
        let teile = k.split(|c: char| !c.is_alphanumeric());
        if teile
            .filter(|t| t.chars().count() >= 4)
            .any(|t| nah.contains(t))
        {
            return Err(
                "Bitte ohne Ihren Namen, Ihre Adresse und den Namen der Praxis oder Firma.",
            );
        }
    }
    Ok(())
}

/// Words for „Passwort vorschlagen“ (without umlauts, so they work on every keyboard).
const WOERTER: &str = include_str!("woerter.txt");

/// Four random words joined with hyphens.
pub fn vorschlag() -> String {
    let liste: Vec<&str> = WOERTER.split_whitespace().collect();
    loop {
        let p: Vec<&str> = (0..4)
            .map(|_| liste[rand::random_range(0..liste.len())])
            .collect();
        let p = p.join("-");
        if passwort_pruefen(&p, &[]).is_ok() {
            return p;
        }
    }
}

/// At most four Argon2 computations at once (19 MiB each), so that many requests do not fill up memory.
static RECHNEN: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

pub async fn hashen(passwort: &str) -> Result<String, StoreError> {
    let p = passwort.to_string();
    let _platz = RECHNEN.acquire().await;
    tokio::task::spawn_blocking(move || {
        let salz = SaltString::encode_b64(&rand::random::<[u8; 16]>())
            .map_err(|e| StoreError::State(e.to_string()))?;
        Argon2::default()
            .hash_password(p.as_bytes(), &salz)
            .map(|h| h.to_string())
            .map_err(|e| StoreError::State(e.to_string()))
    })
    .await
    .map_err(|e| StoreError::State(e.to_string()))?
}

/// Comparison value for unknown addresses: the same computing time as for a real account.
static ATTRAPPE: LazyLock<String> = LazyLock::new(|| {
    let salz = SaltString::encode_b64(&rand::random::<[u8; 16]>()).expect("Salz");
    Argon2::default()
        .hash_password(b"niemand", &salz)
        .expect("Argon2")
        .to_string()
});

pub async fn stimmt(passwort: &str, hash: Option<String>) -> bool {
    if passwort.len() > PASSWORT_MAX * 4 {
        return false;
    }
    let p = passwort.to_string();
    let _platz = RECHNEN.acquire().await;
    tokio::task::spawn_blocking(move || {
        let echt = hash.is_some();
        let h = hash.unwrap_or_else(|| ATTRAPPE.clone());
        let ok = PasswordHash::new(&h)
            .is_ok_and(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok());
        ok && echt
    })
    .await
    .unwrap_or(false)
}

// ------------------------------------------------------------------------------------- Authenticator app

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32(daten: &[u8]) -> String {
    let (mut bits, mut n, mut s) = (0u32, 0, String::new());
    for b in daten {
        bits = (bits << 8) | u32::from(*b);
        n += 8;
        while n >= 5 {
            n -= 5;
            s.push(char::from(BASE32[((bits >> n) & 31) as usize]));
        }
    }
    if n > 0 {
        s.push(char::from(BASE32[((bits << (5 - n)) & 31) as usize]));
    }
    s
}

fn base32_lesen(s: &str) -> Option<Vec<u8>> {
    let (mut bits, mut n, mut v) = (0u32, 0, Vec::new());
    for c in s.bytes() {
        bits = (bits << 5) | BASE32.iter().position(|x| *x == c)? as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            v.push((bits >> n) as u8);
        }
    }
    Some(v)
}

pub fn totp_neu() -> String {
    base32(&rand::random::<[u8; 20]>())
}

fn totp_code(schluessel: &[u8], schritt: i64) -> String {
    let mut mac = <Hmac<sha1::Sha1>>::new_from_slice(schluessel).expect("HMAC nimmt jede Länge");
    mac.update(&(schritt as u64).to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[19] & 15) as usize;
    let z = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    format!("{:06}", z % 1_000_000)
}

/// Time step that `code` matches (one step before or after now, never one already used).
fn totp_passt(
    geheimnis: &str,
    code: &str,
    now: DateTime<Utc>,
    letzter: Option<i64>,
) -> Option<i64> {
    let key = base32_lesen(geheimnis)?;
    let jetzt = now.timestamp() / 30;
    (jetzt - 1..=jetzt + 1)
        .filter(|s| letzter.is_none_or(|l| *s > l))
        .find(|s| totp_code(&key, *s) == code)
}

fn url_teil(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub fn otpauth_uri(wer: &str, email: &str, geheimnis: &str) -> String {
    format!(
        "otpauth://totp/{}:{}?secret={geheimnis}&issuer={}",
        url_teil(wer),
        url_teil(email),
        url_teil(wer)
    )
}

/// QR code to scan with the authenticator app (always dark on white, so every camera reads it).
pub fn qr_svg(text: &str) -> Result<String, StoreError> {
    let code = qrcode::QrCode::new(text).map_err(|e| StoreError::State(e.to_string()))?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(200, 200)
        .build())
}

// ------------------------------------------------------------------------------------- Account

#[derive(sqlx::FromRow)]
pub struct Zugang {
    pub id: u64,
    pub email: String,
    pub passwort_hash: Option<String>,
    pub superadmin: bool,
    pub zweistufig: bool,
}

const ZUGANG: &str = "SELECT id, email, passwort_hash, superadmin <> 0 AS superadmin, \
     totp_seit IS NOT NULL AS zweistufig FROM users WHERE disabled_at IS NULL AND ";

pub async fn zugang_nach_email(st: &Store, email: &str) -> Result<Option<Zugang>, StoreError> {
    let q = format!("{ZUGANG} email_norm = ?");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
        .bind(crate::store::norm_key(email.trim()))
        .fetch_optional(st.pool())
        .await?)
}

pub async fn zugang(st: &Store, user_id: u64) -> Result<Option<Zugang>, StoreError> {
    let q = format!("{ZUGANG} id = ?");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
        .bind(user_id)
        .fetch_optional(st.pool())
        .await?)
}

/// A reset link replaces the access: the passkeys from before go, and the password too unless one is set right now.
pub async fn replace_access(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    link_id: u64,
    user_id: u64,
    new_passkey: Option<u64>,
) -> Result<(), StoreError> {
    let replaces: bool = sqlx::query_scalar("SELECT replaces_access FROM setup_links WHERE id = ?")
        .bind(link_id)
        .fetch_one(&mut **tx)
        .await?;
    if !replaces {
        return Ok(());
    }
    sqlx::query("DELETE FROM passkeys WHERE user_id = ? AND id <> ?")
        .bind(user_id)
        .bind(new_passkey.unwrap_or(0))
        .execute(&mut **tx)
        .await?;
    if new_passkey.is_some() {
        sqlx::query("UPDATE users SET passwort_hash = NULL WHERE id = ?")
            .bind(user_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// New or removed password: all sessions except `behalten`, all devices, open sign-ins, open links and connected
/// assistants are dropped.
pub async fn passwort_speichern(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    hash: Option<&str>,
    behalten: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE users SET passwort_hash = ? WHERE id = ?")
        .bind(hash)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    let sitzungen = crate::benutzer::Sitzungen::Person { user_id, behalten };
    crate::benutzer::sitzungen_loeschen(&mut **tx, sitzungen).await?;
    offene_wege_schliessen(tx, user_id).await?;
    assistenten_trennen(tx, user_id, now).await?;
    alles_vergessen(tx, user_id).await
}

/// A pending address change and unused setup links would otherwise be a way back into the account.
pub async fn offene_wege_schliessen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM login_email_changes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM setup_links WHERE user_id = ? AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Names of the connected assistants.
pub async fn connected_assistants(
    st: &Store,
    user_id: u64,
    now: DateTime<Utc>,
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT c.name FROM oauth_tokens t JOIN oauth_clients c ON c.id = t.client_id \
         WHERE t.user_id = ? AND t.revoked_at IS NULL AND t.expires_at >= ? ORDER BY c.name",
    )
    .bind(user_id)
    .bind(millis(now))
    .fetch_all(st.pool())
    .await?)
}

/// Disconnects connected assistants: whoever had access before is to keep nothing. Holds the row of the person, as
/// issuing tokens does (`oauth::ausstellen`), so the two never run at the same time.
pub async fn assistenten_trennen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query("SELECT id FROM users WHERE id = ? FOR UPDATE")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("UPDATE oauth_tokens SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL")
        .bind(millis(now))
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM oauth_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn alles_vergessen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM geraete WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM anmelde_vorgaenge WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Redeems a setup link with a password (like [`crate::benutzer::einrichten`] with a passkey).
pub async fn passwort_per_link(
    st: &Store,
    link_id: u64,
    user_id: u64,
    hash: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let n = sqlx::query(
        "UPDATE setup_links SET used_at = ? WHERE id = ? AND user_id = ? AND used_at IS NULL",
    )
    .bind(millis(now))
    .bind(link_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n != 1 {
        return Err(StoreError::NotFound);
    }
    replace_access(&mut tx, link_id, user_id, None).await?;
    passwort_speichern(&mut tx, user_id, Some(hash), None, now).await?;
    let mandant = crate::benutzer::konto_mandant(&mut *tx, user_id).await?;
    crate::benutzer::protokollieren(
        &mut *tx,
        mandant,
        Some(user_id),
        "web",
        "benutzer.passwort",
        ("user", Some(user_id)),
        "über Link",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

// ------------------------------------------------------------------------------------- Second factor

/// Creates a new (not yet active) secret. `None` if the second factor is already active.
pub async fn zweite_stufe_beginnen(
    st: &Store,
    s: &EncryptionKey,
    user_id: u64,
) -> Result<Option<String>, StoreError> {
    let geheimnis = totp_neu();
    let n = sqlx::query("UPDATE users SET totp_geheimnis = ? WHERE id = ? AND totp_seit IS NULL")
        .bind(s.encrypt(&geheimnis))
        .bind(user_id)
        .execute(st.pool())
        .await?
        .rows_affected();
    Ok((n == 1).then_some(geheimnis))
}

async fn geheimnis(
    st: &Store,
    s: &EncryptionKey,
    user_id: u64,
) -> Result<Option<(String, Option<i64>, bool)>, StoreError> {
    let r: Option<(Option<String>, Option<i64>, Option<NaiveDateTime>)> =
        sqlx::query_as("SELECT totp_geheimnis, totp_schritt, totp_seit FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(st.pool())
            .await?;
    let Some((Some(g), schritt, seit)) = r else {
        return Ok(None);
    };
    let g = s
        .decrypt(&g)
        .map_err(|_| StoreError::State("Geheimnis der zweiten Stufe nicht lesbar".into()))?;
    Ok(Some((g, schritt, seit.is_some())))
}

/// Remembers the time step only if it is newer (two requests at once: one wins).
async fn schritt_verbrauchen(st: &Store, user_id: u64, schritt: i64) -> Result<bool, StoreError> {
    Ok(sqlx::query(
        "UPDATE users SET totp_schritt = ? WHERE id = ? AND (totp_schritt IS NULL OR totp_schritt < ?)",
    )
    .bind(schritt)
    .bind(user_id)
    .bind(schritt)
    .execute(st.pool())
    .await?
    .rows_affected()
        == 1)
}

/// Activates the second factor with the first code of the app; returns the recovery codes (visible only now).
pub async fn zweite_stufe_aktivieren(
    st: &Store,
    s: &EncryptionKey,
    user_id: u64,
    code: &str,
    now: DateTime<Utc>,
) -> Result<Option<Vec<String>>, StoreError> {
    let Some((g, letzter, false)) = geheimnis(st, s, user_id).await? else {
        return Ok(None);
    };
    let Some(schritt) = totp_passt(&g, code_bereinigt(code).as_str(), now, letzter) else {
        return Ok(None);
    };
    if !schritt_verbrauchen(st, user_id, schritt).await? {
        return Ok(None);
    }
    let codes: Vec<String> = (0..WIEDERHERSTELLUNG)
        .map(|_| {
            let c = base32(&rand::random::<[u8; 7]>());
            format!("{}-{}", &c[..5], &c[5..10])
        })
        .collect();
    let mut tx = st.pool().begin().await?;
    sqlx::query("UPDATE users SET totp_seit = ? WHERE id = ?")
        .bind(millis(now))
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM totp_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for c in &codes {
        sqlx::query("INSERT INTO totp_codes (user_id, code_hash) VALUES (?, ?)")
            .bind(user_id)
            .bind(sha256_hex(code_bereinigt(c).as_bytes()))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Some(codes))
}

/// Digits and letters without spaces and dashes (apps show „123 456“).
fn code_bereinigt(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase()
}

/// Checks a code of the app or a recovery code and consumes it.
pub async fn zweite_stufe_pruefen(
    st: &Store,
    s: &EncryptionKey,
    user_id: u64,
    code: &str,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let code = code_bereinigt(code);
    if code.len() == 10 {
        return Ok(sqlx::query(
            "UPDATE totp_codes SET used_at = ? WHERE user_id = ? AND code_hash = ? AND used_at IS NULL LIMIT 1",
        )
        .bind(millis(now))
        .bind(user_id)
        .bind(sha256_hex(code.as_bytes()))
        .execute(st.pool())
        .await?
        .rows_affected()
            == 1);
    }
    let Some((g, letzter, true)) = geheimnis(st, s, user_id).await? else {
        return Ok(false);
    };
    match totp_passt(&g, &code, now, letzter) {
        Some(schritt) => schritt_verbrauchen(st, user_id, schritt).await,
        None => Ok(false),
    }
}

pub async fn zweite_stufe_aus(st: &Store, user_id: u64) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE users SET totp_geheimnis = NULL, totp_seit = NULL, totp_schritt = NULL WHERE id = ?",
    )
    .bind(user_id)
    .execute(st.pool())
    .await?;
    sqlx::query("DELETE FROM totp_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(st.pool())
        .await?;
    Ok(())
}

/// Remembered devices stay known (no notice mail), but need the code again.
pub async fn geraete_vergessen_merken(st: &Store, user_id: u64) -> Result<(), StoreError> {
    sqlx::query("UPDATE geraete SET merken = 0 WHERE user_id = ?")
        .bind(user_id)
        .execute(st.pool())
        .await?;
    Ok(())
}

pub async fn codes_uebrig(st: &Store, user_id: u64) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM totp_codes WHERE user_id = ? AND used_at IS NULL")
            .bind(user_id)
            .fetch_one(st.pool())
            .await?,
    )
}

// ------------------------------------------------------------------------------------- Second step

/// Starts the second step. `mail`: additionally returns the code for the mail.
/// Result: (identifier of this sign-in, mail code).
pub async fn vorgang_anlegen(
    st: &Store,
    user_id: u64,
    mail: bool,
    now: DateTime<Utc>,
) -> Result<(String, Option<String>), StoreError> {
    let token = crate::links::new_token();
    let code = mail.then(|| format!("{:06}", rand::random_range(0..1_000_000u32)));
    sqlx::query("DELETE FROM anmelde_vorgaenge WHERE expires_at < ? LIMIT 100")
        .bind(millis(now))
        .execute(st.pool())
        .await?;
    sqlx::query(
        "INSERT INTO anmelde_vorgaenge (token_hash, user_id, code_hash, expires_at) VALUES (?, ?, ?, ?)",
    )
    .bind(sha256_hex(token.as_bytes()))
    .bind(user_id)
    // Together with the identifier: the code cannot be brute-forced from the database alone.
    .bind(code.as_ref().map(|c| sha256_hex(format!("{token}{c}").as_bytes())))
    .bind(millis(now + Duration::minutes(VORGANG_MIN)))
    .execute(st.pool())
    .await?;
    Ok((token, code))
}

/// Open second step: (ID, user, hash of the mail code).
pub async fn vorgang(
    st: &Store,
    token: &str,
    now: DateTime<Utc>,
) -> Result<Option<(u64, u64, Option<String>)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT v.id, v.user_id, v.code_hash FROM anmelde_vorgaenge v JOIN users u ON u.id = v.user_id \
         WHERE v.token_hash = ? AND v.used_at IS NULL AND v.expires_at > ? AND v.fehlversuche < ? \
         AND u.disabled_at IS NULL",
    )
    .bind(sha256_hex(token.as_bytes()))
    .bind(millis(now))
    .bind(VORGANG_VERSUCHE)
    .fetch_optional(st.pool())
    .await?)
}

/// Counts an attempt before the code is checked; `false` if none is left.
pub async fn versuch_zaehlen(st: &Store, id: u64) -> Result<bool, StoreError> {
    Ok(sqlx::query(
        "UPDATE anmelde_vorgaenge SET fehlversuche = fehlversuche + 1 \
         WHERE id = ? AND used_at IS NULL AND fehlversuche < ?",
    )
    .bind(id)
    .bind(VORGANG_VERSUCHE)
    .execute(st.pool())
    .await?
    .rows_affected()
        == 1)
}

pub fn mail_code_passt(token: &str, code: &str, hash: &str) -> bool {
    sha256_hex(format!("{token}{}", code_bereinigt(code)).as_bytes()) == hash
}

/// Consumes the process; `false` if someone has already redeemed it.
pub async fn vorgang_einloesen(
    st: &Store,
    id: u64,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    Ok(
        sqlx::query("UPDATE anmelde_vorgaenge SET used_at = ? WHERE id = ? AND used_at IS NULL")
            .bind(millis(now))
            .bind(id)
            .execute(st.pool())
            .await?
            .rows_affected()
            == 1,
    )
}

// ------------------------------------------------------------------------------------- Devices

/// Is one of the presented devices known? `Some(true)`: remembered, no mail code needed.
pub async fn geraet_bekannt(
    st: &Store,
    user_id: u64,
    tokens: &[String],
    now: DateTime<Utc>,
) -> Result<Option<bool>, StoreError> {
    let mut bekannt = None;
    for t in tokens {
        let r: Option<(u64, i8)> = sqlx::query_as(
            "SELECT id, merken FROM geraete WHERE user_id = ? AND token_hash = ? AND expires_at > ?",
        )
        .bind(user_id)
        .bind(sha256_hex(t.as_bytes()))
        .bind(millis(now))
        .fetch_optional(st.pool())
        .await?;
        if let Some((id, merken)) = r {
            sqlx::query("UPDATE geraete SET last_used_at = ? WHERE id = ?")
                .bind(millis(now))
                .bind(id)
                .execute(st.pool())
                .await?;
            bekannt = Some(merken != 0 || bekannt == Some(true));
        }
    }
    Ok(bekannt)
}

/// New device; returns the value for its cookie.
pub async fn geraet_anlegen(
    st: &Store,
    user_id: u64,
    art: &str,
    merken: bool,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let token = crate::links::new_token();
    sqlx::query("DELETE FROM geraete WHERE expires_at < ? LIMIT 100")
        .bind(millis(now))
        .execute(st.pool())
        .await?;
    sqlx::query(
        "INSERT INTO geraete (user_id, token_hash, art, merken, created_at, last_used_at, expires_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(sha256_hex(token.as_bytes()))
    .bind(art)
    .bind(merken)
    .bind(millis(now))
    .bind(millis(now))
    .bind(millis(now + Duration::days(GERAET_TAGE)))
    .execute(st.pool())
    .await?;
    Ok(token)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Geraet {
    pub id: u64,
    pub art: String,
    pub angelegt: NaiveDateTime,
    pub zuletzt: NaiveDateTime,
    pub bis: NaiveDateTime,
    pub dieses: bool,
}

/// The person's remembered devices; `tokens`: what the asking browser presents.
pub async fn geraete(
    st: &Store,
    user_id: u64,
    tokens: &[String],
    now: DateTime<Utc>,
) -> Result<Vec<Geraet>, StoreError> {
    let hashes: Vec<String> = tokens.iter().map(|t| sha256_hex(t.as_bytes())).collect();
    let q = "SELECT id, art, created_at AS angelegt, last_used_at AS zuletzt, expires_at AS bis, \
             FIND_IN_SET(token_hash, ?) > 0 AS dieses FROM geraete \
             WHERE user_id = ? AND merken <> 0 AND expires_at > ? ORDER BY last_used_at DESC, id DESC";
    Ok(sqlx::query_as(q)
        .bind(hashes.join(","))
        .bind(user_id)
        .bind(millis(now))
        .fetch_all(st.pool())
        .await?)
}

pub async fn geraet_entfernen(st: &Store, user_id: u64, id: u64) -> Result<(), StoreError> {
    let n = sqlx::query("DELETE FROM geraete WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(st.pool())
        .await?
        .rows_affected();
    if n == 0 {
        return Err(StoreError::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_wie_rfc_6238() {
        // Appendix B, SHA-1, truncated to six digits.
        let key = b"12345678901234567890";
        for (zeit, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(totp_code(key, zeit / 30), code);
        }
        assert_eq!(base32(key), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32_lesen(&base32(key)).as_deref(), Some(&key[..]));
    }

    #[test]
    fn passwortregeln() {
        for gut in [
            "Blauer-Kranich-am-Teich-7",
            "korrekt pferd batterie klammer",
            "x9!Lm2#qRt8vB",
        ] {
            assert_eq!(passwort_pruefen(gut, &["Kim Beispiel"]), Ok(()), "{gut}");
        }
        for schlecht in [
            "Passwort123!",
            "HalloWillkommen2026",
            "qwertzuiopas",
            "abababababab",
            "1q2w3e4r5t6z",
            "Ärztehaus-Süd-2026",
        ] {
            assert!(
                passwort_pruefen(schlecht, &["Ärztehaus Süd"]).is_err(),
                "{schlecht}"
            );
        }
    }

    #[test]
    fn vorschlag_hat_vier_woerter_und_genug_auswahl() {
        let n = WOERTER.split_whitespace().count();
        assert!(n >= 400, "{n}");
        let mut einmalig: Vec<&str> = WOERTER.split_whitespace().collect();
        einmalig.sort_unstable();
        einmalig.dedup();
        assert_eq!(einmalig.len(), n, "doppelte Wörter");
        assert_eq!(vorschlag().split('-').count(), 4);
    }
}

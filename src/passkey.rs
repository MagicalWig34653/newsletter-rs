//! Passkeys (WebAuthn) für die Verwalter-Oberfläche und die OAuth-Anmeldung des Remote-MCP.
//!
//! Bauart wie thermoctl (`thermoctl/domain/passkey.py`): wiederauffindbare Passkeys (`residentKey:
//! required`), Benutzerprüfung am Gerät ist Pflicht (`userVerification: required`), jede Challenge liegt
//! in der Datenbank, gilt 5 Minuten und lässt sich genau einmal einlösen. Ein zurückfallender Zähler
//! (geklonter Schlüssel) wird abgelehnt. Nach außen sieht jede gescheiterte Anmeldung gleich aus; der
//! Grund steht nur im Log.
//!
//! Geprüft wird selbst statt mit `webauthn-rs`, weil dieses OpenSSL braucht und der Image-Build für
//! amd64 und arm64 ohne Emulation quer übersetzt. Unterstützt wird ES256 (P-256), das alle gängigen
//! Plattform-Authenticatoren und Sicherheitsschlüssel können. Attestierung wird nicht verlangt
//! (`attestation: none`), wie bei Passkeys üblich.
//!
//! RP-ID und Origin müssen zur öffentlichen Adresse passen: Standard ist der Host und Ursprung von
//! `NEWSLETTER_PUBLIC_URL`, abweichend `NEWSLETTER_PASSKEY_RP_ID` und `NEWSLETTER_PASSKEY_ORIGIN`.

use crate::store::{Store, StoreError, millis};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Gültigkeit einer Challenge.
pub fn challenge_ttl() -> Duration {
    Duration::minutes(5)
}

/// Höchstlänge des Namens eines Passkeys.
pub const NAME_MAX: usize = 64;

/// Relying Party: wofür die Passkeys gelten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rp {
    /// Domain, an die die Passkeys gebunden sind (ohne Schema und Port).
    pub id: String,
    /// Ursprung, den der Browser in `clientDataJSON` meldet, z. B. `https://news.example.test`.
    pub origin: String,
    /// Anzeigename im Dialog des Geräts.
    pub name: String,
}

impl Rp {
    /// Aus der öffentlichen Adresse; `rp_id` und `origin` überschreiben (leer = Standard).
    pub fn neu(
        public_url: &str,
        rp_id: Option<&str>,
        origin: Option<&str>,
        name: &str,
    ) -> Result<Rp, String> {
        let pu = url::Url::parse(public_url)
            .map_err(|_| format!("NEWSLETTER_PUBLIC_URL ungültig: {public_url:?}"))?;
        let origin = match origin.map(str::trim).filter(|s| !s.is_empty()) {
            Some(o) => url::Url::parse(o)
                .map_err(|_| format!("NEWSLETTER_PASSKEY_ORIGIN ungültig: {o:?}"))?,
            None => pu,
        };
        let host = origin
            .host_str()
            .ok_or("NEWSLETTER_PASSKEY_ORIGIN braucht einen Host")?
            .to_ascii_lowercase();
        let id = rp_id
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| host.clone());
        if id.parse::<std::net::IpAddr>().is_ok() || id.starts_with('[') {
            return Err(format!(
                "Passkeys brauchen einen Namen statt einer IP-Adresse (RP-ID {id:?}); lokal http://localhost:PORT verwenden"
            ));
        }
        if !(host == id || host.ends_with(&format!(".{id}"))) {
            return Err(format!(
                "NEWSLETTER_PASSKEY_RP_ID {id:?} passt nicht zur Adresse {host:?}: sie muss gleich sein oder eine übergeordnete Domain"
            ));
        }
        let o = origin.origin().ascii_serialization();
        if !(o.starts_with("https://") || host == "localhost") {
            return Err(format!(
                "Passkeys brauchen https (nur localhost darf http): {o:?}"
            ));
        }
        Ok(Rp {
            id,
            origin: o,
            name: name.to_string(),
        })
    }
}

/// Zeile aus `passkey_challenges`: id, Zweck, Benutzer, Link, Ablauf.
type ChallengeZeile = (u64, String, Option<u64>, Option<u64>, NaiveDateTime);
/// Passkey mit Benutzer: id, Benutzer, Schlüssel, Zähler, gesperrt seit, WebAuthn-Handle.
type PasskeyZeile = (
    u64,
    u64,
    Vec<u8>,
    u32,
    Option<NaiveDateTime>,
    Option<String>,
);

/// Fehler einer Zeremonie. `Abgelehnt` trägt den Grund nur fürs Log.
#[derive(Debug)]
pub enum Fehler {
    Abgelehnt(String),
    Store(StoreError),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fehler::Abgelehnt(g) => write!(f, "abgelehnt: {g}"),
            Fehler::Store(e) => write!(f, "{e}"),
        }
    }
}

impl From<StoreError> for Fehler {
    fn from(e: StoreError) -> Self {
        Fehler::Store(e)
    }
}

impl From<sqlx::Error> for Fehler {
    fn from(e: sqlx::Error) -> Self {
        Fehler::Store(StoreError::Db(e))
    }
}

fn nein<T>(grund: impl Into<String>) -> Result<T, Fehler> {
    Err(Fehler::Abgelehnt(grund.into()))
}

fn b64(v: &Value, feld: &str) -> Result<Vec<u8>, Fehler> {
    let s = v
        .get(feld)
        .and_then(Value::as_str)
        .ok_or_else(|| Fehler::Abgelehnt(format!("{feld} fehlt")))?;
    B64.decode(s.trim_end_matches('='))
        .map_err(|_| Fehler::Abgelehnt(format!("{feld} kein base64url")))
}

// ------------------------------------------------------------------------------------- Challenges

/// Zweck einer Challenge; eine Challenge gilt nur für ihren Zweck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zweck {
    Anmelden,
    Registrieren,
    /// Erneute Bestätigung vor einer sensiblen Änderung (an die Person gebunden).
    Bestaetigen,
}

impl Zweck {
    fn name(self) -> &'static str {
        match self {
            Zweck::Anmelden => "anmelden",
            Zweck::Registrieren => "registrieren",
            Zweck::Bestaetigen => "bestaetigen",
        }
    }
}

async fn challenge_merken(
    st: &Store,
    zweck: Zweck,
    user_id: Option<u64>,
    link_id: Option<u64>,
    now: DateTime<Utc>,
) -> Result<String, StoreError> {
    let bytes: [u8; 32] = rand::random();
    // Abgelaufene nebenbei entfernen: sie sind wertlos, sammeln sich aber an.
    sqlx::query("DELETE FROM passkey_challenges WHERE expires_at < ? LIMIT 200")
        .bind(millis(now))
        .execute(st.pool())
        .await?;
    sqlx::query(
        "INSERT INTO passkey_challenges (challenge_hash, purpose, user_id, link_id, expires_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(crate::hilfe::sha256_hex(&bytes))
    .bind(zweck.name())
    .bind(user_id)
    .bind(link_id)
    .bind(millis(now + challenge_ttl()))
    .execute(st.pool())
    .await?;
    Ok(B64.encode(bytes))
}

/// Löst die Challenge genau einmal ein; liefert `(user_id, link_id)`, mit denen sie ausgestellt wurde.
async fn challenge_einloesen(
    st: &Store,
    zweck: Zweck,
    challenge: &[u8],
    now: DateTime<Utc>,
) -> Result<(Option<u64>, Option<u64>), Fehler> {
    let h = crate::hilfe::sha256_hex(challenge);
    let mut tx = st.pool().begin().await?;
    let row: Option<ChallengeZeile> = sqlx::query_as(
        "SELECT id, purpose, user_id, link_id, expires_at FROM passkey_challenges WHERE challenge_hash = ? FOR UPDATE",
    )
    .bind(&h)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, purpose, uid, lid, exp)) = row else {
        return nein("Challenge unbekannt oder schon verwendet");
    };
    sqlx::query("DELETE FROM passkey_challenges WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if purpose != zweck.name() {
        return nein(format!("Challenge für {purpose}, nicht {}", zweck.name()));
    }
    if millis(now) > exp {
        return nein("Challenge abgelaufen");
    }
    Ok((uid, lid))
}

// ------------------------------------------------------------------------------------- Prüfungen

/// Challenge aus `clientDataJSON`, noch ungeprüft.
fn challenge_aus(roh: &[u8]) -> Result<Vec<u8>, Fehler> {
    let cd: Value = serde_json::from_slice(roh)
        .map_err(|_| Fehler::Abgelehnt("clientDataJSON unlesbar".into()))?;
    b64(&cd, "challenge")
}

/// Prüft `clientDataJSON`: Typ, Ursprung, kein fremder Rahmen; liefert die Challenge.
fn client_data(rp: &Rp, roh: &[u8], typ: &str) -> Result<Vec<u8>, Fehler> {
    let cd: Value = serde_json::from_slice(roh)
        .map_err(|_| Fehler::Abgelehnt("clientDataJSON unlesbar".into()))?;
    if cd.get("type").and_then(Value::as_str) != Some(typ) {
        return nein(format!("Typ {:?} statt {typ}", cd.get("type")));
    }
    let origin = cd.get("origin").and_then(Value::as_str).unwrap_or_default();
    if origin != rp.origin {
        return nein(format!("fremder Ursprung {origin:?}"));
    }
    if cd.get("crossOrigin").and_then(Value::as_bool) == Some(true) {
        return nein("crossOrigin");
    }
    b64(&cd, "challenge")
}

const UP: u8 = 0x01;
const UV: u8 = 0x04;
const AT: u8 = 0x40;

/// Geprüfte Authenticator-Daten.
struct AuthData {
    zaehler: u32,
    /// Bei der Registrierung: Credential-ID und öffentlicher Schlüssel (SEC1, unkomprimiert).
    neu: Option<(Vec<u8>, Vec<u8>)>,
}

fn auth_data(rp: &Rp, d: &[u8]) -> Result<AuthData, Fehler> {
    if d.len() < 37 {
        return nein("authenticatorData zu kurz");
    }
    if d[..32] != Sha256::digest(rp.id.as_bytes())[..] {
        return nein("RP-ID-Hash passt nicht");
    }
    let flags = d[32];
    if flags & UP == 0 {
        return nein("Benutzer nicht anwesend");
    }
    if flags & UV == 0 {
        return nein("Benutzer nicht geprüft");
    }
    let zaehler = u32::from_be_bytes([d[33], d[34], d[35], d[36]]);
    let neu = if flags & AT != 0 {
        let r = &d[37..];
        if r.len() < 18 {
            return nein("attestedCredentialData zu kurz");
        }
        let n = u16::from_be_bytes([r[16], r[17]]) as usize;
        if n == 0 || n > 1023 || r.len() < 18 + n {
            return nein("Credential-ID ungültig");
        }
        let id = r[18..18 + n].to_vec();
        let key: ciborium::Value = ciborium::from_reader(&r[18 + n..])
            .map_err(|_| Fehler::Abgelehnt("COSE-Schlüssel unlesbar".into()))?;
        Some((id, cose_es256(&key)?))
    } else {
        None
    };
    Ok(AuthData { zaehler, neu })
}

/// COSE-Schlüssel (EC2, P-256, ES256) als SEC1-Punkt `04 || x || y`.
fn cose_es256(k: &ciborium::Value) -> Result<Vec<u8>, Fehler> {
    let map = k
        .as_map()
        .ok_or_else(|| Fehler::Abgelehnt("COSE kein Map".into()))?;
    let feld = |n: i64| {
        map.iter()
            .find(|(k, _)| {
                k.as_integer()
                    .is_some_and(|i| i128::from(i) == i128::from(n))
            })
            .map(|(_, v)| v)
    };
    let int = |n: i64| feld(n).and_then(|v| v.as_integer()).map(i128::from);
    if int(1) != Some(2) || int(3) != Some(-7) || int(-1) != Some(1) {
        return nein("nur ES256 (EC2, P-256) wird unterstützt");
    }
    let x = feld(-2).and_then(|v| v.as_bytes());
    let y = feld(-3).and_then(|v| v.as_bytes());
    let (Some(x), Some(y)) = (x, y) else {
        return nein("COSE x/y fehlen");
    };
    if x.len() != 32 || y.len() != 32 {
        return nein("COSE x/y Länge");
    }
    let mut p = vec![4u8];
    p.extend_from_slice(x);
    p.extend_from_slice(y);
    p256::ecdsa::VerifyingKey::from_sec1_bytes(&p)
        .map_err(|_| Fehler::Abgelehnt("kein Punkt auf P-256".into()))?;
    Ok(p)
}

fn signatur_passt(public_key: &[u8], daten: &[u8], client_data: &[u8], sig: &[u8]) -> bool {
    use p256::ecdsa::signature::Verifier;
    let Ok(vk) = p256::ecdsa::VerifyingKey::from_sec1_bytes(public_key) else {
        return false;
    };
    let Ok(sig) = p256::ecdsa::Signature::from_der(sig) else {
        return false;
    };
    let mut msg = daten.to_vec();
    msg.extend_from_slice(&Sha256::digest(client_data));
    vk.verify(&msg, &sig).is_ok()
}

// ------------------------------------------------------------------------------------- Anmeldung

/// Argumente für `navigator.credentials.get()` (JSON-Form, Binärfelder base64url).
pub async fn anmeldung_beginnen(
    st: &Store,
    rp: &Rp,
    now: DateTime<Utc>,
) -> Result<Value, StoreError> {
    let challenge = challenge_merken(st, Zweck::Anmelden, None, None, now).await?;
    Ok(json!({
        "challenge": challenge,
        "rpId": rp.id,
        "timeout": challenge_ttl().num_milliseconds(),
        "userVerification": "required",
        "allowCredentials": [],
    }))
}

/// Prüft die Antwort des Geräts (JSON-Form wie `PublicKeyCredential.toJSON()`); liefert die Benutzer-ID.
/// Gesperrte Benutzer werden abgelehnt.
pub async fn anmeldung_pruefen(
    st: &Store,
    rp: &Rp,
    cred: &Value,
    now: DateTime<Utc>,
) -> Result<u64, Fehler> {
    pruefen(st, rp, Zweck::Anmelden, None, cred, now).await
}

/// Wie [`anmeldung_beginnen`], aber nur mit den Passkeys der angemeldeten Person.
pub async fn bestaetigung_beginnen(
    st: &Store,
    rp: &Rp,
    user_id: u64,
    now: DateTime<Utc>,
) -> Result<Value, StoreError> {
    let eigene: Vec<String> =
        sqlx::query_scalar("SELECT credential_id FROM passkeys WHERE user_id = ?")
            .bind(user_id)
            .fetch_all(st.pool())
            .await?;
    let challenge = challenge_merken(st, Zweck::Bestaetigen, Some(user_id), None, now).await?;
    Ok(json!({
        "challenge": challenge,
        "rpId": rp.id,
        "timeout": challenge_ttl().num_milliseconds(),
        "userVerification": "required",
        "allowCredentials": eigene.iter()
            .map(|c| json!({"type": "public-key", "id": c}))
            .collect::<Vec<_>>(),
    }))
}

/// Prüft die erneute Bestätigung: Challenge und Passkey müssen zu `user_id` gehören.
pub async fn bestaetigung_pruefen(
    st: &Store,
    rp: &Rp,
    user_id: u64,
    cred: &Value,
    now: DateTime<Utc>,
) -> Result<(), Fehler> {
    pruefen(st, rp, Zweck::Bestaetigen, Some(user_id), cred, now)
        .await
        .map(|_| ())
}

/// Wem der Passkey gehört, den das Gerät vorgezeigt hat (für die Sperre je Konto). Ungeprüft.
pub async fn besitzer(st: &Store, cred: &Value) -> Result<Option<u64>, StoreError> {
    let Ok(raw) = b64(cred, "rawId").or_else(|_| b64(cred, "id")) else {
        return Ok(None);
    };
    Ok(
        sqlx::query_scalar("SELECT user_id FROM passkeys WHERE credential_id = ?")
            .bind(B64.encode(&raw))
            .fetch_optional(st.pool())
            .await?,
    )
}

/// `nur`: Challenge und Passkey müssen zu dieser Person gehören (`None`: Anmeldung, jede aktive Person).
async fn pruefen(
    st: &Store,
    rp: &Rp,
    zweck: Zweck,
    nur: Option<u64>,
    cred: &Value,
    now: DateTime<Utc>,
) -> Result<u64, Fehler> {
    let r = cred
        .get("response")
        .ok_or_else(|| Fehler::Abgelehnt("response fehlt".into()))?;
    let cd_roh = b64(r, "clientDataJSON")?;
    // Die Challenge wird in jedem Fall verbraucht, auch wenn die weitere Prüfung scheitert.
    let eingeloest = challenge_einloesen(st, zweck, &challenge_aus(&cd_roh)?, now).await;
    client_data(rp, &cd_roh, "webauthn.get")?;
    if eingeloest?.0 != nur {
        return nein("Challenge für einen anderen Benutzer");
    }
    let raw_id = b64(cred, "rawId").or_else(|_| b64(cred, "id"))?;
    let cid = B64.encode(&raw_id);
    let row: Option<PasskeyZeile> = sqlx::query_as(
        "SELECT p.id, p.user_id, p.public_key, p.sign_count, u.disabled_at, u.webauthn_handle \
             FROM passkeys p JOIN users u ON u.id = p.user_id WHERE p.credential_id = ?",
    )
    .bind(&cid)
    .fetch_optional(st.pool())
    .await?;
    let Some((pid, uid, pk, alt, gesperrt, handle)) = row else {
        return nein("Passkey unbekannt");
    };
    if gesperrt.is_some() {
        return nein(format!("Benutzer {uid} gesperrt"));
    }
    if nur.is_some_and(|n| n != uid) {
        return nein("Passkey einer anderen Person");
    }
    if let Ok(uh) = b64(r, "userHandle")
        && !uh.is_empty()
        && Some(uh.as_slice()) != handle.as_deref().map(str::as_bytes)
    {
        return nein("userHandle passt nicht");
    }
    let daten = b64(r, "authenticatorData")?;
    let ad = auth_data(rp, &daten)?;
    let sig = b64(r, "signature")?;
    if !signatur_passt(&pk, &daten, &cd_roh, &sig) {
        return nein("Signatur falsch");
    }
    if (ad.zaehler != 0 || alt != 0) && ad.zaehler <= alt {
        return nein(format!(
            "Zähler zurückgefallen ({} <= {alt}), Passkey {pid}",
            ad.zaehler
        ));
    }
    sqlx::query("UPDATE passkeys SET sign_count = ?, last_used_at = ? WHERE id = ?")
        .bind(ad.zaehler)
        .bind(millis(now))
        .bind(pid)
        .execute(st.pool())
        .await?;
    Ok(uid)
}

// ------------------------------------------------------------------------------------- Registrierung

/// Benutzerkennung für WebAuthn (zufällig, verrät keine ID); wird beim ersten Bedarf angelegt.
async fn handle(st: &Store, user_id: u64) -> Result<String, StoreError> {
    let h: Option<Option<String>> =
        sqlx::query_scalar("SELECT webauthn_handle FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(st.pool())
            .await?;
    match h {
        None => Err(StoreError::NotFound),
        Some(Some(h)) => Ok(h),
        Some(None) => {
            let neu = crate::hilfe::hex(&rand::random::<[u8; 16]>());
            sqlx::query(
                "UPDATE users SET webauthn_handle = ? WHERE id = ? AND webauthn_handle IS NULL",
            )
            .bind(&neu)
            .bind(user_id)
            .execute(st.pool())
            .await?;
            Ok(
                sqlx::query_scalar("SELECT webauthn_handle FROM users WHERE id = ?")
                    .bind(user_id)
                    .fetch_one(st.pool())
                    .await?,
            )
        }
    }
}

/// Argumente für `navigator.credentials.create()`. `link_id` bindet die Challenge an einen
/// Einrichtungslink (sonst an eine Sitzung des Benutzers).
pub async fn registrierung_beginnen(
    st: &Store,
    rp: &Rp,
    user_id: u64,
    link_id: Option<u64>,
    now: DateTime<Utc>,
) -> Result<Value, StoreError> {
    let (email, name): (String, String) =
        sqlx::query_as("SELECT email, name FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(st.pool())
            .await?
            .ok_or(StoreError::NotFound)?;
    let h = handle(st, user_id).await?;
    let vorhanden: Vec<String> =
        sqlx::query_scalar("SELECT credential_id FROM passkeys WHERE user_id = ?")
            .bind(user_id)
            .fetch_all(st.pool())
            .await?;
    let challenge = challenge_merken(st, Zweck::Registrieren, Some(user_id), link_id, now).await?;
    Ok(json!({
        "challenge": challenge,
        "rp": {"id": rp.id, "name": rp.name},
        "user": {"id": B64.encode(h.as_bytes()), "name": email, "displayName": name},
        "pubKeyCredParams": [{"type": "public-key", "alg": -7}],
        "timeout": challenge_ttl().num_milliseconds(),
        "attestation": "none",
        "authenticatorSelection": {
            "residentKey": "required",
            "requireResidentKey": true,
            "userVerification": "required",
        },
        "excludeCredentials": vorhanden.iter()
            .map(|c| json!({"type": "public-key", "id": c}))
            .collect::<Vec<_>>(),
    }))
}

/// Geprüfter, noch nicht gespeicherter Passkey.
#[derive(Debug, Clone)]
pub struct Neu {
    pub user_id: u64,
    pub credential_id: String,
    pub public_key: Vec<u8>,
    pub zaehler: u32,
}

/// Prüft die Antwort auf `create()` gegen eine Challenge für genau diesen Benutzer und Link.
pub async fn registrierung_pruefen(
    st: &Store,
    rp: &Rp,
    user_id: u64,
    link_id: Option<u64>,
    cred: &Value,
    now: DateTime<Utc>,
) -> Result<Neu, Fehler> {
    let r = cred
        .get("response")
        .ok_or_else(|| Fehler::Abgelehnt("response fehlt".into()))?;
    let cd_roh = b64(r, "clientDataJSON")?;
    let eingeloest =
        challenge_einloesen(st, Zweck::Registrieren, &challenge_aus(&cd_roh)?, now).await;
    client_data(rp, &cd_roh, "webauthn.create")?;
    let (uid, lid) = eingeloest?;
    if uid != Some(user_id) || lid != link_id {
        return nein("Challenge für einen anderen Benutzer oder Link");
    }
    let att: ciborium::Value = ciborium::from_reader(b64(r, "attestationObject")?.as_slice())
        .map_err(|_| Fehler::Abgelehnt("attestationObject unlesbar".into()))?;
    let daten = att
        .as_map()
        .and_then(|m| {
            m.iter()
                .find(|(k, _)| k.as_text() == Some("authData"))
                .and_then(|(_, v)| v.as_bytes())
        })
        .ok_or_else(|| Fehler::Abgelehnt("authData fehlt".into()))?;
    let ad = auth_data(rp, daten)?;
    let Some((id, public_key)) = ad.neu else {
        return nein("keine Schlüsseldaten");
    };
    if let Ok(raw) = b64(cred, "rawId")
        && raw != id
    {
        return nein("rawId passt nicht zur Credential-ID");
    }
    Ok(Neu {
        user_id,
        credential_id: B64.encode(&id),
        public_key,
        zaehler: ad.zaehler,
    })
}

fn name_pruefen(name: &str) -> Result<String, StoreError> {
    let n = name.trim();
    let n = if n.is_empty() { "Passkey" } else { n };
    if n.chars().count() > NAME_MAX || n.chars().any(char::is_control) {
        return Err(StoreError::State(format!(
            "Bitte einen Namen mit höchstens {NAME_MAX} Zeichen eingeben."
        )));
    }
    Ok(n.to_string())
}

/// Speichert einen geprüften Passkey in einer laufenden Transaktion; liefert seine ID.
pub async fn speichern(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    neu: &Neu,
    name: &str,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let name = name_pruefen(name)?;
    let r = sqlx::query(
        "INSERT INTO passkeys (user_id, credential_id, public_key, sign_count, name, created_at) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(neu.user_id)
    .bind(&neu.credential_id)
    .bind(&neu.public_key)
    .bind(neu.zaehler)
    .bind(&name)
    .bind(millis(now))
    .execute(&mut **tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            StoreError::State("Dieser Passkey ist schon eingetragen.".into())
        }
        _ => StoreError::Db(e),
    })?;
    let mandant = crate::benutzer::konto_mandant(&mut **tx, neu.user_id).await?;
    crate::benutzer::protokollieren(
        &mut **tx,
        mandant,
        Some(neu.user_id),
        "web",
        "passkey.anlegen",
        ("passkey", Some(r.last_insert_id())),
        "",
        now,
    )
    .await?;
    Ok(r.last_insert_id())
}

/// Weiterer Passkey für einen angemeldeten Benutzer.
pub async fn hinzufuegen(
    st: &Store,
    neu: &Neu,
    name: &str,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let id = speichern(&mut tx, neu, name, now).await?;
    tx.commit().await?;
    Ok(id)
}

/// Ein Passkey in der Kontoansicht.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Eintrag {
    pub id: u64,
    pub name: String,
    pub angelegt: NaiveDateTime,
    pub zuletzt: Option<NaiveDateTime>,
}

/// Passkeys eines Benutzers, älteste zuerst.
pub async fn liste(st: &Store, user_id: u64) -> Result<Vec<Eintrag>, StoreError> {
    let rows: Vec<(u64, String, NaiveDateTime, Option<NaiveDateTime>)> = sqlx::query_as(
        "SELECT id, name, created_at, last_used_at FROM passkeys WHERE user_id = ? ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, angelegt, zuletzt)| Eintrag {
            id,
            name,
            angelegt,
            zuletzt,
        })
        .collect())
}

/// Benennt einen eigenen Passkey um.
pub async fn umbenennen(
    st: &Store,
    user_id: u64,
    id: u64,
    name: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = name_pruefen(name)?;
    let n = sqlx::query("UPDATE passkeys SET name = ? WHERE id = ? AND user_id = ?")
        .bind(&name)
        .bind(id)
        .bind(user_id)
        .execute(st.pool())
        .await?
        .rows_affected();
    let da: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM passkeys WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_one(st.pool())
        .await?;
    if n == 0 && da == 0 {
        return Err(StoreError::NotFound);
    }
    let mandant = crate::benutzer::konto_mandant(st.pool(), user_id).await?;
    crate::benutzer::protokollieren(
        st.pool(),
        mandant,
        Some(user_id),
        "web",
        "passkey.umbenennen",
        ("passkey", Some(id)),
        "",
        now,
    )
    .await
}

/// Text, wenn jemand seinen letzten Passkey entfernen will.
pub const LETZTER: &str = "Das ist Ihr letzter Passkey. Legen Sie erst einen weiteren an oder setzen Sie ein Passwort, sonst können Sie sich nicht mehr anmelden.";

/// Entfernt einen eigenen Passkey; der letzte bleibt.
pub async fn entfernen(
    st: &Store,
    user_id: u64,
    id: u64,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let ids: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM passkeys WHERE user_id = ? ORDER BY id FOR UPDATE")
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await?;
    if !ids.contains(&id) {
        return Err(StoreError::NotFound);
    }
    // Ohne weiteren Passkey bleibt nur das Passwort (mit Rechten über alle Kunden: samt zweiter Stufe).
    let passwort: bool = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM users WHERE id = ? AND passwort_hash IS NOT NULL \
         AND (superadmin = 0 OR totp_seit IS NOT NULL)",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?
        > 0;
    if ids.len() < 2 && !passwort {
        return Err(StoreError::State(LETZTER.into()));
    }
    sqlx::query("DELETE FROM passkeys WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let mandant = crate::benutzer::konto_mandant(&mut *tx, user_id).await?;
    crate::benutzer::protokollieren(
        &mut *tx,
        mandant,
        Some(user_id),
        "web",
        "passkey.entfernen",
        ("passkey", Some(id)),
        "",
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Virtueller Authenticator in Software für Tests (wie `testdb` nur mit dem Feature `testhilfen`, das die
/// Tests einschalten). Er antwortet wie ein echtes Gerät auf `create()` und `get()`: ES256,
/// Benutzer anwesend und geprüft, Zähler zählt hoch. Nur für Tests; kein Produktionspfad ruft ihn auf.
#[cfg(any(test, feature = "testhilfen"))]
pub mod testgeraet {
    use super::{B64, Value, json};
    use base64::Engine;
    use p256::ecdsa::SigningKey;
    use sha2::{Digest, Sha256};

    /// Ein gespeicherter Schlüssel des Geräts.
    pub struct Schluessel {
        pub credential_id: Vec<u8>,
        pub user_handle: Vec<u8>,
        pub zaehler: u32,
        key: SigningKey,
    }

    /// Ein Gerät mit beliebig vielen Passkeys für einen Ursprung.
    pub struct Geraet {
        pub origin: String,
        pub schluessel: Vec<Schluessel>,
    }

    fn neuer_key() -> SigningKey {
        loop {
            if let Ok(k) = SigningKey::from_slice(&rand::random::<[u8; 32]>()) {
                return k;
            }
        }
    }

    fn rp_hash(rp_id: &str) -> Vec<u8> {
        Sha256::digest(rp_id.as_bytes()).to_vec()
    }

    fn feld<'a>(v: &'a Value, f: &str) -> &'a str {
        v.get(f).and_then(Value::as_str).unwrap_or_default()
    }

    impl Geraet {
        pub fn neu(origin: &str) -> Geraet {
            Geraet {
                origin: origin.to_string(),
                schluessel: vec![],
            }
        }

        fn client_data(&self, typ: &str, challenge: &str) -> Vec<u8> {
            serde_json::to_vec(&json!({
                "type": typ, "challenge": challenge, "origin": self.origin, "crossOrigin": false,
            }))
            .unwrap_or_default()
        }

        /// Antwort auf `navigator.credentials.create()` mit den Optionen des Servers.
        pub fn erzeugen(&mut self, o: &Value) -> Value {
            let key = neuer_key();
            let id: [u8; 16] = rand::random();
            let user_handle = B64.decode(feld(&o["user"], "id")).unwrap_or_default();
            let punkt = key.verifying_key().to_sec1_bytes();
            let cose = ciborium::Value::Map(vec![
                (1.into(), 2.into()),
                (3.into(), (-7).into()),
                ((-1).into(), 1.into()),
                ((-2).into(), ciborium::Value::Bytes(punkt[1..33].to_vec())),
                ((-3).into(), ciborium::Value::Bytes(punkt[33..65].to_vec())),
            ]);
            let mut daten = rp_hash(feld(&o["rp"], "id"));
            daten.push(super::UP | super::UV | super::AT);
            daten.extend_from_slice(&0u32.to_be_bytes());
            daten.extend_from_slice(&[0u8; 16]);
            daten.extend_from_slice(&(id.len() as u16).to_be_bytes());
            daten.extend_from_slice(&id);
            let mut c = vec![];
            let _ = ciborium::into_writer(&cose, &mut c);
            daten.extend_from_slice(&c);
            let att = ciborium::Value::Map(vec![
                ("fmt".into(), "none".into()),
                ("attStmt".into(), ciborium::Value::Map(vec![])),
                ("authData".into(), ciborium::Value::Bytes(daten)),
            ]);
            let mut a = vec![];
            let _ = ciborium::into_writer(&att, &mut a);
            let cd = self.client_data("webauthn.create", feld(o, "challenge"));
            self.schluessel.push(Schluessel {
                credential_id: id.to_vec(),
                user_handle,
                zaehler: 0,
                key,
            });
            json!({
                "id": B64.encode(id), "rawId": B64.encode(id), "type": "public-key",
                "response": {"clientDataJSON": B64.encode(cd), "attestationObject": B64.encode(a)},
            })
        }

        /// Antwort auf `navigator.credentials.get()` mit dem Schlüssel Nummer `nr` (älteste zuerst).
        pub fn holen_mit(&mut self, nr: usize, o: &Value) -> Value {
            use p256::ecdsa::signature::Signer;
            let cd = self.client_data("webauthn.get", feld(o, "challenge"));
            let rp_id = feld(o, "rpId").to_string();
            let s = &mut self.schluessel[nr];
            s.zaehler += 1;
            let mut daten = rp_hash(&rp_id);
            daten.push(super::UP | super::UV);
            daten.extend_from_slice(&s.zaehler.to_be_bytes());
            let mut msg = daten.clone();
            msg.extend_from_slice(&Sha256::digest(&cd));
            let sig: p256::ecdsa::Signature = s.key.sign(&msg);
            json!({
                "id": B64.encode(&s.credential_id), "rawId": B64.encode(&s.credential_id),
                "type": "public-key",
                "response": {
                    "clientDataJSON": B64.encode(&cd),
                    "authenticatorData": B64.encode(&daten),
                    "signature": B64.encode(sig.to_der().as_bytes()),
                    "userHandle": B64.encode(&s.user_handle),
                },
            })
        }

        /// Antwort auf `get()` mit dem zuletzt angelegten Schlüssel.
        pub fn holen(&mut self, o: &Value) -> Value {
            let nr = self.schluessel.len().saturating_sub(1);
            self.holen_mit(nr, o)
        }
    }

    /// Legt einen Benutzer an und richtet über seinen Einrichtungslink einen Passkey auf einem neuen
    /// Gerät ein, genau wie die Oberfläche (`benutzer::anlegen`, `registrierung_*`, `benutzer::einrichten`).
    pub async fn person(
        st: &crate::store::Store,
        rp: &super::Rp,
        email: &str,
        name: &str,
        gruppen: &[&str],
        now: chrono::DateTime<chrono::Utc>,
    ) -> (u64, Geraet) {
        let (id, token) = crate::benutzer::anlegen(
            st,
            email,
            name,
            gruppen,
            None,
            crate::benutzer::link_ttl(),
            now,
        )
        .await
        .expect("Benutzer anlegen");
        let token = token.expect("neues Konto mit Einrichtungslink");
        let mut g = Geraet::neu(&rp.origin);
        einrichten(st, rp, &mut g, &token, now).await;
        (id, g)
    }

    /// Registriert über einen Einrichtungslink einen weiteren Passkey auf `g`.
    pub async fn einrichten(
        st: &crate::store::Store,
        rp: &super::Rp,
        g: &mut Geraet,
        token: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> u64 {
        let (lid, b) = crate::benutzer::link_pruefen(st, token, now)
            .await
            .expect("Link gültig");
        let o = super::registrierung_beginnen(st, rp, b.id, Some(lid), now)
            .await
            .expect("Optionen");
        let c = g.erzeugen(&o);
        let neu = super::registrierung_pruefen(st, rp, b.id, Some(lid), &c, now)
            .await
            .expect("Registrierung geprüft");
        crate::benutzer::einrichten(st, token, &neu, "Testgerät", now)
            .await
            .expect("eingerichtet")
    }

    /// Meldet sich mit dem zuletzt angelegten Passkey von `g` an.
    pub async fn anmelden(
        st: &crate::store::Store,
        rp: &super::Rp,
        g: &mut Geraet,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<u64, super::Fehler> {
        let o = super::anmeldung_beginnen(st, rp, now).await?;
        let c = g.holen(&o);
        super::anmeldung_pruefen(st, rp, &c, now).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rp_aus_der_oeffentlichen_adresse() {
        let rp = Rp::neu("https://news.example.test/", None, None, "X").unwrap();
        assert_eq!(rp.id, "news.example.test");
        assert_eq!(rp.origin, "https://news.example.test");
        let rp = Rp::neu("https://news.example.test", Some("example.test"), None, "X").unwrap();
        assert_eq!(rp.id, "example.test");
        let rp = Rp::neu("http://localhost:8080", None, None, "X").unwrap();
        assert_eq!(
            (rp.id.as_str(), rp.origin.as_str()),
            ("localhost", "http://localhost:8080")
        );
    }

    #[test]
    fn rp_passt_nicht_zur_adresse() {
        for (url, id, o) in [
            ("https://news.example.test", Some("anderes.test"), None),
            (
                "https://news.example.test",
                Some("xnews.example.test"),
                None,
            ),
            ("http://127.0.0.1:8080", None, None),
            ("http://news.example.test", None, None),
            (
                "https://news.example.test",
                None,
                Some("http://news.example.test"),
            ),
        ] {
            assert!(Rp::neu(url, id, o, "X").is_err(), "{url} {id:?} {o:?}");
        }
        // Eigener Ursprung (z. B. hinter einem Proxy), RP-ID passend dazu.
        let rp = Rp::neu(
            "http://intern:8080",
            Some("example.test"),
            Some("https://news.example.test"),
            "X",
        )
        .unwrap();
        assert_eq!(rp.origin, "https://news.example.test");
    }

    #[test]
    fn auth_data_verlangt_rp_hash_und_flags() {
        let rp = Rp::neu("https://news.example.test", None, None, "X").unwrap();
        let mut d = Sha256::digest(b"news.example.test").to_vec();
        d.push(UP | UV);
        d.extend_from_slice(&7u32.to_be_bytes());
        assert_eq!(auth_data(&rp, &d).map(|a| a.zaehler).ok(), Some(7));
        let mut ohne_uv = d.clone();
        ohne_uv[32] = UP;
        assert!(auth_data(&rp, &ohne_uv).is_err());
        let mut fremd = d.clone();
        fremd[0] ^= 1;
        assert!(auth_data(&rp, &fremd).is_err());
        assert!(auth_data(&rp, &d[..20]).is_err());
    }

    #[test]
    fn client_data_prueft_typ_und_ursprung() {
        let rp = Rp::neu("https://news.example.test", None, None, "X").unwrap();
        let cd = |t: &str, o: &str| {
            serde_json::to_vec(&json!({"type": t, "origin": o, "challenge": "AAAA"})).unwrap()
        };
        assert!(
            client_data(
                &rp,
                &cd("webauthn.get", "https://news.example.test"),
                "webauthn.get"
            )
            .is_ok()
        );
        assert!(
            client_data(
                &rp,
                &cd("webauthn.create", "https://news.example.test"),
                "webauthn.get"
            )
            .is_err()
        );
        assert!(
            client_data(
                &rp,
                &cd("webauthn.get", "https://boese.test"),
                "webauthn.get"
            )
            .is_err()
        );
        assert!(
            client_data(
                &rp,
                &cd("webauthn.get", "https://news.example.test:444"),
                "webauthn.get"
            )
            .is_err()
        );
    }
}

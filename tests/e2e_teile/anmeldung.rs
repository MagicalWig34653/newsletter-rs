//! Login with e-mail and password, mail code, authenticator app, remembered devices, assistant (card CE6D8F74).

use super::*;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

const PASSWORT: &str = "Blauer-Kranich-am-Teich-7";
const NEUES_PASSWORT: &str = "Gruene-Wiese-hinterm-Haus-9";

/// A browser: own address (behind the registered proxy) and own cookies.
pub(super) struct Browser<'a> {
    app: &'a App,
    ip: String,
    cookies: std::collections::BTreeMap<String, String>,
    csrf: String,
}

pub(super) struct Antwort {
    pub(super) status: u16,
    pub(super) v: Value,
    set_cookie: Vec<String>,
}

pub(super) fn browser<'a>(app: &'a App, ip: &str) -> Browser<'a> {
    Browser {
        app,
        ip: ip.into(),
        cookies: Default::default(),
        csrf: String::new(),
    }
}

impl Browser<'_> {
    fn kopf(&self, mut b: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        b = b.header("x-forwarded-for", &self.ip);
        if !self.cookies.is_empty() {
            let c: Vec<String> = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            b = b.header("cookie", c.join("; "));
        }
        b
    }

    async fn antwort(&mut self, r: reqwest::Response) -> Antwort {
        let status = r.status().as_u16();
        let set_cookie: Vec<String> = r
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect();
        for c in &set_cookie {
            let (k, v) = c.split(';').next().unwrap().split_once('=').unwrap();
            if v.is_empty() {
                self.cookies.remove(k);
            } else {
                self.cookies.insert(k.into(), v.into());
            }
        }
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if let Some(c) = v["csrf"].as_str() {
            self.csrf = c.into();
        }
        Antwort {
            status,
            v,
            set_cookie,
        }
    }

    pub(super) async fn post(&mut self, pfad: &str, koerper: Value) -> Antwort {
        let b = self
            .app
            .http
            .post(format!("{}/admin/api/{pfad}", self.app.base))
            .header("x-csrf-token", &self.csrf)
            .header("x-mail-bestaetigt", "ja")
            .json(&koerper);
        let r = self.kopf(b).send().await.unwrap();
        self.antwort(r).await
    }

    pub(super) async fn get(&mut self, pfad: &str) -> Antwort {
        let b = self
            .app
            .http
            .get(format!("{}/admin/api/{pfad}", self.app.base));
        let r = self.kopf(b).send().await.unwrap();
        self.antwort(r).await
    }

    pub(super) async fn anmelden(&mut self, email: &str, passwort: &str) -> Antwort {
        self.post(
            "sign-in/password",
            json!({"email": email, "passwort": passwort}),
        )
        .await
    }

    async fn angemeldet(&mut self) -> bool {
        self.get("session").await.status == 200
    }
}

async fn start_anmeldung(extra: &[(&str, &str)]) -> App {
    let mut e = vec![("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")];
    e.extend_from_slice(extra);
    start_with(None, None, &e).await
}

/// `newsletter benutzer …` with the same database as the running server.
fn cli(app: &App, args: &[&str]) -> (bool, String) {
    let mut all = vec!["benutzer"];
    all.extend_from_slice(args);
    let (ok, stdout, _) = app.befehl(&all);
    (ok, stdout.trim().to_string())
}

/// Creates a person and returns the token of their setup link.
fn einladen(app: &App, email: &str, name: &str) -> String {
    let (ok, link) = cli(app, &["anlegen", "--email", email, "--name", name]);
    assert!(ok, "{link}");
    token(&link)
}

/// The operator (first access from the server, rights over all customers) and a staff member without these.
/// Returns the staff member's address with a password set.
async fn mitarbeiterin(app: &App) -> String {
    einladen(app, &unique("betrieb"), "Betrieb");
    let email = unique("kim");
    let t = einladen(app, &email, "Kim Beispiel");
    let r = browser(app, "10.9.0.1")
        .post("setup/password", json!({"token": t, "passwort": PASSWORT}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    email
}

async fn mail_code(app: &App, email: &str, nr: u64) -> String {
    let betreff = "Ihr Anmelde-Code";
    for _ in 0..200 {
        if app.mail_count(email).await >= nr {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let text = app.mail_text(&app.mail_id(email, betreff).await).await;
    let i = text
        .find("Anmelde-Code: ")
        .unwrap_or_else(|| panic!("kein Anmelde-Code in\n{text}"))
        + "Anmelde-Code: ".len();
    text[i..].chars().take_while(char::is_ascii_digit).collect()
}

fn falsch(code: &str) -> String {
    if code == "000000" {
        "000001".into()
    } else {
        "000000".into()
    }
}

/// RFC 6238, independent of the implementation in the program.
fn totp(geheimnis: &str, schritt: i64) -> String {
    let mut bits = 0u32;
    let mut n = 0;
    let mut key = Vec::new();
    for c in geheimnis.bytes() {
        let v = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
            .iter()
            .position(|x| *x == c)
            .unwrap() as u32;
        bits = (bits << 5) | v;
        n += 5;
        if n >= 8 {
            n -= 8;
            key.push((bits >> n) as u8);
        }
    }
    let mut mac = <Hmac<sha1::Sha1>>::new_from_slice(&key).unwrap();
    mac.update(&(schritt as u64).to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[19] & 15) as usize;
    let z = u32::from_be_bytes(h[o..o + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", z % 1_000_000)
}

fn jetzt_schritt() -> i64 {
    chrono::Utc::now().timestamp() / 30
}

/// Switches the second factor on for the logged-in person; returns secret and recovery codes.
async fn zweite_stufe_an(b: &mut Browser<'_>) -> (String, Vec<String>) {
    let r = b.post("account/two-factor/begin", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    let geheimnis = r.v["geheimnis"].as_str().unwrap().to_string();
    assert!(r.v["qr"].as_str().unwrap().contains("<svg"), "{}", r.v);
    assert!(
        r.v["uri"].as_str().unwrap().starts_with("otpauth://totp/"),
        "{}",
        r.v
    );
    let r = b
        .post(
            "account/two-factor/activate",
            json!({"code": totp(&geheimnis, jetzt_schritt())}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    let codes: Vec<String> = serde_json::from_value(r.v["codes"].clone()).unwrap();
    assert_eq!(codes.len(), 10);
    (geheimnis, codes)
}

/// Login with mail code up to the session.
async fn anmelden_mit_code(app: &App, b: &mut Browser<'_>, email: &str, merken: bool) {
    let vorher = app.mail_count(email).await;
    let r = b.anmelden(email, PASSWORT).await;
    assert_eq!(r.v["schritt"], "code", "{}", r.v);
    let code = mail_code(app, email, vorher + 1).await;
    let r = b
        .post(
            "sign-in/code",
            json!({"vorgang": r.v["vorgang"], "code": code, "merken": merken}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
}

#[tokio::test]
async fn x_passwort_regeln_und_vorschlag() {
    let app = start_anmeldung(&[]).await;
    einladen(&app, &unique("betrieb"), "Betrieb");
    let email = unique("kim");
    let t = einladen(&app, &email, "Kim Beispiel");
    let mut b = browser(&app, "10.1.0.1");
    for (nr, schwach) in [
        "kurz-12345",
        "passwort1234",
        "aaaaaaaaaaaaaa",
        "123456789012",
        "Kim-Beispiel-2026",
        "beispielpraxis!1",
    ]
    .iter()
    .enumerate()
    {
        b.ip = format!("10.1.1.{nr}");
        let r = b
            .post("setup/password", json!({"token": t, "passwort": schwach}))
            .await;
        assert_eq!(r.status, 422, "{schwach}: {}", r.v);
        assert!(!r.v["fehler"].as_str().unwrap().is_empty());
    }
    let v = b.get("password-suggestion").await;
    let vorschlag = v.v["passwort"].as_str().unwrap().to_string();
    assert_eq!(vorschlag.split('-').count(), 4, "{vorschlag}");
    let r = b
        .post("setup/password", json!({"token": t, "passwort": vorschlag}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert!(b.angemeldet().await);
    // The link is used up.
    let r = browser(&app, "10.1.0.2")
        .post(
            "setup/password",
            json!({"token": t, "passwort": NEUES_PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 404, "{}", r.v);
}

#[tokio::test]
async fn x_neues_geraet_mail_code_dann_gemerktes_geraet() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.2.0.1");
    let r = b.anmelden(&email, PASSWORT).await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert_eq!(r.v["schritt"], "code", "{}", r.v);
    assert!(r.set_cookie.is_empty(), "noch keine Sitzung");
    assert!(!b.angemeldet().await);
    let vorgang = r.v["vorgang"].clone();
    let code = mail_code(&app, &email, 1).await;

    // Wrong code, and the code is valid only for this login.
    let r = b
        .post(
            "sign-in/code",
            json!({"vorgang": vorgang, "code": falsch(&code)}),
        )
        .await;
    assert_eq!(r.status, 401, "{}", r.v);
    let r = b
        .post("sign-in/code", json!({"vorgang": "erfunden", "code": code}))
        .await;
    assert_eq!(r.status, 401, "{}", r.v);

    let r = b
        .post(
            "sign-in/code",
            json!({"vorgang": vorgang, "code": code, "merken": true}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert!(b.angemeldet().await);
    let geraet = r
        .set_cookie
        .iter()
        .find(|c| c.starts_with("nl_geraet="))
        .expect("Geräte-Cookie");
    for teil in ["HttpOnly", "SameSite=Strict", "Max-Age=7776000"] {
        assert!(geraet.contains(teil), "{geraet}");
    }
    // Notice mail about the new device.
    app.mail_id(&email, "Neue Anmeldung").await;
    // Single use.
    let r = browser(&app, "10.2.0.2")
        .post("sign-in/code", json!({"vorgang": vorgang, "code": code}))
        .await;
    assert_eq!(r.status, 401, "{}", r.v);

    // Log out, log in again: no code any more.
    assert_eq!(b.post("sign-out", json!({})).await.status, 200);
    let mails = app.mail_count(&email).await;
    let r = b.anmelden(&email, PASSWORT).await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert_eq!(r.v["benutzer"]["email"], email.as_str(), "{}", r.v);
    app.wait_for_outbox().await;
    assert_eq!(app.mail_count(&email).await, mails, "keine neue Mail");

    // In the list and removable again; after that a code again.
    let k = b.get("account/sign-in").await;
    let geraete = k.v["geraete"].as_array().unwrap();
    assert_eq!(geraete.len(), 1, "{}", k.v);
    assert_eq!(geraete[0]["dieses"], true);
    let r = b
        .post(
            &format!("account/devices/{}/remove", geraete[0]["id"]),
            json!({}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    b.post("sign-out", json!({})).await;
    let r = b.anmelden(&email, PASSWORT).await;
    assert_eq!(r.v["schritt"], "code", "{}", r.v);
}

#[tokio::test]
async fn x_code_ist_nach_fuenf_versuchen_und_zehn_minuten_tot() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.3.0.1");
    let r = b.anmelden(&email, PASSWORT).await;
    let vorgang = r.v["vorgang"].clone();
    let code = mail_code(&app, &email, 1).await;
    for i in 0..5 {
        b.ip = format!("10.3.1.{i}");
        let r = b
            .post(
                "sign-in/code",
                json!({"vorgang": vorgang, "code": falsch(&code)}),
            )
            .await;
        assert_eq!(r.status, 401, "{}", r.v);
    }
    b.ip = "10.3.2.1".into();
    let r = b
        .post("sign-in/code", json!({"vorgang": vorgang, "code": code}))
        .await;
    assert_eq!(r.status, 401, "{}", r.v);

    // Expired: turn back the time in the database.
    let r = b.anmelden(&email, PASSWORT).await;
    let vorgang = r.v["vorgang"].clone();
    let code = mail_code(&app, &email, 2).await;
    sqlx::query("UPDATE anmelde_vorgaenge SET expires_at = expires_at - INTERVAL 11 MINUTE")
        .execute(app.store.pool())
        .await
        .unwrap();
    let r = b
        .post("sign-in/code", json!({"vorgang": vorgang, "code": code}))
        .await;
    assert_eq!(r.status, 401, "{}", r.v);
}

#[tokio::test]
async fn x_zweite_stufe_ersetzt_den_mail_code() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.4.0.1");
    anmelden_mit_code(&app, &mut b, &email, true).await;
    let (geheimnis, codes) = zweite_stufe_an(&mut b).await;
    b.post("sign-out", json!({})).await;
    let mails = app.mail_count(&email).await;

    // On the remembered device too the app's code is demanded, and no mail comes.
    let r = b.anmelden(&email, PASSWORT).await;
    assert_eq!(r.v["schritt"], "zweitfaktor", "{}", r.v);
    let vorgang = r.v["vorgang"].clone();
    let r = b
        .post(
            "sign-in/code",
            json!({"vorgang": vorgang, "code": "000000x"}),
        )
        .await;
    assert_eq!(r.status, 401, "{}", r.v);
    let jetzt = totp(&geheimnis, jetzt_schritt() + 1);
    let r = b
        .post("sign-in/code", json!({"vorgang": vorgang, "code": jetzt}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert_eq!(app.mail_count(&email).await, mails);

    // The same app code is not valid a second time.
    let mut c = browser(&app, "10.4.0.2");
    let r = c.anmelden(&email, PASSWORT).await;
    let vorgang = r.v["vorgang"].clone();
    let r = c
        .post("sign-in/code", json!({"vorgang": vorgang, "code": jetzt}))
        .await;
    assert_eq!(r.status, 401, "{}", r.v);
    // A recovery code is valid exactly once.
    let r = c
        .post(
            "sign-in/code",
            json!({"vorgang": vorgang, "code": codes[0]}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    app.mail_id(&email, "Neue Anmeldung").await;
    let mut d = browser(&app, "10.4.0.3");
    let r = d.anmelden(&email, PASSWORT).await;
    let r = d
        .post(
            "sign-in/code",
            json!({"vorgang": r.v["vorgang"], "code": codes[0]}),
        )
        .await;
    assert_eq!(r.status, 401, "{}", r.v);

    // Switch off: mail code on new devices again.
    let r = c.post("account/two-factor/disable", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    let r = browser(&app, "10.4.0.4").anmelden(&email, PASSWORT).await;
    assert_eq!(r.v["schritt"], "code", "{}", r.v);
}

#[tokio::test]
async fn x_passwort_vergessen_beendet_sitzungen_und_vergisst_geraete() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let mut alt = browser(&app, "10.5.0.1");
    anmelden_mit_code(&app, &mut alt, &email, true).await;
    let (geheimnis, _) = zweite_stufe_an(&mut alt).await;

    let mut neu = browser(&app, "10.5.0.2");
    let r = neu.post("request-link", json!({"email": email})).await;
    assert_eq!(r.status, 200);
    let mail = app
        .mail_text(
            &app.mail_id(&email, "Zugang zur Newsletter-Verwaltung")
                .await,
        )
        .await;
    let t = token(&link(&mail, "/admin/setup"));
    let p = neu.get(&format!("setup?token={t}")).await;
    assert_eq!(p.v["zweistufig"], true, "{}", p.v);
    // The second factor stays necessary: the mailbox alone is not enough.
    let r = neu
        .post(
            "setup/password",
            json!({"token": t, "passwort": NEUES_PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 422, "{}", r.v);
    // The answer says which field is meant, otherwise the page marks the password.
    assert_eq!(r.v["feld"], "code", "{}", r.v);
    let r = neu
        .post(
            "setup/password",
            json!({"token": t, "passwort": NEUES_PASSWORT, "code": totp(&geheimnis, jetzt_schritt() + 1)}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert!(neu.angemeldet().await);
    assert!(!alt.angemeldet().await, "alte Sitzung beendet");
    let geraete: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM geraete WHERE merken <> 0")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(geraete, 0);
    assert_eq!(alt.anmelden(&email, PASSWORT).await.status, 401);
    assert_eq!(
        alt.anmelden(&email, NEUES_PASSWORT).await.v["schritt"],
        "zweitfaktor"
    );
}

#[tokio::test]
async fn x_gesperrt_und_keine_antwort_verraet_ein_konto() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let fremd = unique("niemand");
    // Wrong password, unknown address, locked person: the same answer.
    let a = browser(&app, "10.6.0.1")
        .anmelden(&email, NEUES_PASSWORT)
        .await;
    let b = browser(&app, "10.6.0.2").anmelden(&fremd, PASSWORT).await;
    assert_eq!((a.status, &a.v), (401, &b.v));
    assert_eq!(b.status, 401);
    // The lockout per address comes on the fifth attempt for both.
    for (ip, wer) in [("10.6.1.1", &email), ("10.6.1.2", &fremd)] {
        let mut x = browser(&app, ip);
        for _ in 0..4 {
            assert_eq!(x.anmelden(wer, NEUES_PASSWORT).await.status, 401);
        }
        let r = x.anmelden(wer, NEUES_PASSWORT).await;
        assert_eq!(r.status, 429, "{}", r.v);
        assert!(r.v["gesperrt_bis"].is_string(), "{}", r.v);
        // Now the right password does not get through either.
        assert_eq!(x.anmelden(wer, PASSWORT).await.status, 429);
    }
    // Locked access: like a wrong password.
    sqlx::query("UPDATE users SET disabled_at = UTC_TIMESTAMP() WHERE email = ?")
        .bind(&email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let r = browser(&app, "10.6.0.3").anmelden(&email, PASSWORT).await;
    assert_eq!((r.status, &r.v), (401, &b.v));
}

/// Card 6187D96D: administration and the assistant's login page name a lockout with the same sentence, with its end.
#[tokio::test]
async fn x_sperre_gleicher_text_in_verwaltung_und_beim_assistenten() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let ip = "10.12.0.1";
    let mut b = browser(&app, ip);
    for _ in 0..4 {
        assert_eq!(b.anmelden(&email, NEUES_PASSWORT).await.status, 401);
    }
    let r = b.anmelden(&email, NEUES_PASSWORT).await;
    assert_eq!(r.status, 429, "{}", r.v);
    // Rounded up to the full minute, in German time, like the administration interface.
    let bis = chrono::DateTime::parse_from_rfc3339(r.v["gesperrt_bis"].as_str().unwrap()).unwrap();
    let bis = (bis + chrono::Duration::seconds(59))
        .with_timezone(&chrono_tz::Europe::Berlin)
        .format("%H:%M");
    let text = format!("Zu viele Versuche. Die Anmeldung ist bis {bis} Uhr gesperrt.");
    assert_eq!(r.v["fehler"], text);

    let redirect = "https://claude.example.test/api/mcp/auth_callback";
    let client: Value = app
        .http
        .post(format!("{}/oauth/register", app.base))
        .json(&json!({"client_name": "Assistent", "redirect_uris": [redirect]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let resource = format!("{}/mcp", app.base);
    let challenge = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        Sha256::digest(b"dieser-verifier-ist-lang-genug-fuer-pkce-1234567890"),
    );
    let r = app
        .http
        .post(format!("{}/oauth/authorize", app.base))
        .header("x-forwarded-for", ip)
        .form(&[
            ("response_type", "code"),
            ("client_id", client["client_id"].as_str().unwrap()),
            ("redirect_uri", redirect),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("resource", resource.as_str()),
            ("entscheidung", "zulassen"),
            ("email", email.as_str()),
            ("passwort", PASSWORT),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 429);
    let seite = r.text().await.unwrap();
    assert!(seite.contains(&text), "{text} fehlt: {seite}");
}

#[tokio::test]
async fn x_sperre_je_konto_nach_fuenfzig_versuchen() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let fremd = unique("niemand");
    for (netz, wer) in [(7, &email), (8, &fremd)] {
        for i in 0..50 {
            let r = browser(&app, &format!("10.{netz}.1.{i}"))
                .anmelden(wer, NEUES_PASSWORT)
                .await;
            assert_eq!(r.status, if i < 49 { 401 } else { 429 }, "{i}: {}", r.v);
        }
        let r = browser(&app, &format!("10.{netz}.2.1"))
            .anmelden(wer, PASSWORT)
            .await;
        assert_eq!(r.status, 429, "{}", r.v);
        assert_eq!(r.v["konto"], true, "{}", r.v);
    }
}

#[tokio::test]
async fn x_betreiber_nur_mit_zweiter_stufe_und_bestaetigen_mit_passwort() {
    let app = start_anmeldung(&[]).await;
    // The operator (rights over all customers) cannot set a password without the second factor.
    let chef = unique("betrieb");
    let t = einladen(&app, &chef, "Betrieb");
    let r = browser(&app, "10.9.1.1")
        .post("setup/password", json!({"token": t, "passwort": PASSWORT}))
        .await;
    assert_eq!(r.status, 422, "{}", r.v);

    // The staff member confirms sensitive changes with the password.
    let email = unique("kim");
    let t = einladen(&app, &email, "Kim Beispiel");
    let mut b = browser(&app, "10.9.1.2");
    let r = b
        .post("setup/password", json!({"token": t, "passwort": PASSWORT}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    sqlx::query("UPDATE sessions SET confirmed_at = confirmed_at - INTERVAL 10 MINUTE")
        .execute(app.store.pool())
        .await
        .unwrap();
    let r = b.post("account/two-factor/begin", json!({})).await;
    assert_eq!(r.v["fehler"], "bestaetigung", "{}", r.v);
    let r = b
        .post("confirmation", json!({"passwort": NEUES_PASSWORT}))
        .await;
    assert_eq!(r.status, 422, "{}", r.v);
    let r = b.post("confirmation", json!({"passwort": PASSWORT})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    assert_eq!(
        b.post("account/two-factor/begin", json!({})).await.status,
        200
    );
    // If the person becomes an operator, the password alone no longer works.
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let r = browser(&app, "10.9.1.3").anmelden(&email, PASSWORT).await;
    assert_eq!(r.status, 403, "{}", r.v);
}

#[tokio::test]
async fn x_mailserver_gestoert_notweg_am_server() {
    let kaputt = ablehnender_smtp().await;
    let app = start_with(
        None,
        Some(kaputt),
        &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")],
    )
    .await;
    let email = mitarbeiterin(&app).await;
    let r = browser(&app, "10.10.0.1").anmelden(&email, PASSWORT).await;
    assert_eq!(r.status, 503, "{}", r.v);
    assert!(
        r.v["fehler"].as_str().unwrap().contains("Passkey"),
        "{}",
        r.v
    );
    // Emergency way: a link from the server.
    let (ok, ausgabe) = cli(&app, &["link", "--email", &email]);
    assert!(ok);
    let mut b = browser(&app, "10.10.0.2");
    let r = b
        .post(
            "setup/password",
            json!({"token": token(&ausgabe), "passwort": NEUES_PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    // And the second factor can be switched off on the server (lost phone without codes).
    zweite_stufe_an(&mut b).await;
    assert!(cli(&app, &["zweistufig-aus", "--email", &email]).0);
    let an: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email = ? AND totp_seit IS NOT NULL")
            .bind(&email)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    assert_eq!(an, 0);
}

#[tokio::test]
async fn x_assistent_verbinden_mit_passwort() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let redirect = "https://claude.example.test/api/mcp/auth_callback";
    let resource = format!("{}/mcp", app.base);
    let client: Value = app
        .http
        .post(format!("{}/oauth/register", app.base))
        .json(&json!({"client_name": "Assistent", "redirect_uris": [redirect]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let client = client["client_id"].as_str().unwrap().to_string();
    let verifier = "dieser-verifier-ist-lang-genug-fuer-pkce-1234567890";
    let challenge = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        Sha256::digest(verifier.as_bytes()),
    );
    let grund = [
        ("response_type", "code"),
        ("client_id", client.as_str()),
        ("redirect_uri", redirect),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", "xyz"),
        ("resource", resource.as_str()),
        ("entscheidung", "zulassen"),
    ];
    let seite = app
        .http
        .get(format!("{}/oauth/authorize", app.base))
        .query(&grund[..7])
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let stelle = |s: &str| seite.find(s).unwrap_or_else(|| panic!("{s}: {seite}"));
    assert!(stelle("name=\"passwort\"") < stelle("id=\"passkey-knopf\""));
    assert!(seite.contains("id=\"passkey-knopf\" class=\"zweitrangig\""));
    let senden = |extra: Vec<(&str, String)>| {
        let mut f: Vec<(String, String)> = grund
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        f.extend(extra.into_iter().map(|(k, v)| (k.to_string(), v)));
        app.http
            .post(format!("{}/oauth/authorize", app.base))
            .header("x-forwarded-for", "10.11.0.1")
            .form(&f)
            .send()
    };
    let r = senden(vec![
        ("email", email.clone()),
        ("passwort", NEUES_PASSWORT.into()),
    ])
    .await
    .unwrap();
    assert_eq!(r.status(), 401);
    let r = senden(vec![
        ("email", email.clone()),
        ("passwort", PASSWORT.into()),
    ])
    .await
    .unwrap();
    assert_eq!(r.status(), 200);
    let seite = r.text().await.unwrap();
    for satz in [
        "Keine E-Mail?",
        "Nur an Ihrem eigenen Gerät",
        "Zurück zur Anmeldung",
    ] {
        assert!(seite.contains(satz), "{satz}: {seite}");
    }
    let vorgang = seite
        .split("name=\"vorgang\" value=\"")
        .nth(1)
        .expect("zweiter Schritt")
        .split('"')
        .next()
        .unwrap()
        .to_string();
    let code = mail_code(&app, &email, 1).await;
    let r = senden(vec![("vorgang", vorgang.clone()), ("code", falsch(&code))])
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    let r = senden(vec![
        ("vorgang", vorgang),
        ("code", code),
        ("merken", "1".into()),
    ])
    .await
    .unwrap();
    assert_eq!(r.status(), 303);
    assert!(
        r.headers()
            .get_all("set-cookie")
            .iter()
            .any(|c| c.to_str().unwrap().starts_with("nl_geraet=")),
        "Gerät gemerkt"
    );
    let ziel = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
    let auth = ziel
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let tokens: Value = app
        .http
        .post(format!("{}/oauth/token", app.base))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", auth.as_str()),
            ("redirect_uri", redirect),
            ("client_id", client.as_str()),
            ("code_verifier", verifier),
            ("resource", resource.as_str()),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(tokens["access_token"].is_string(), "{tokens}");
}

/// The token from the link of the newest mail with this subject.
async fn mail_token(app: &App, email: &str, betreff: &str, nr: u64) -> String {
    for _ in 0..200 {
        if app.mail_count(email).await >= nr {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let text = app.mail_text(&app.mail_id(email, betreff).await).await;
    text.split("token=")
        .nth(1)
        .unwrap_or_else(|| panic!("kein Link in\n{text}"))
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

#[tokio::test]
async fn x_gleichzeitige_versuche_kommen_nicht_an_der_sperre_vorbei() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let mut versuche = tokio::task::JoinSet::new();
    for _ in 0..10 {
        versuche.spawn(
            app.http
                .post(format!("{}/admin/api/sign-in/password", app.base))
                .header("x-forwarded-for", "10.12.0.1")
                .json(&json!({"email": email, "passwort": "falsch-aber-lang-genug"}))
                .send(),
        );
    }
    let mut geprueft = 0;
    while let Some(r) = versuche.join_next().await {
        if r.unwrap().unwrap().status() == 401 {
            geprueft += 1;
        }
    }
    assert!(
        geprueft <= 5,
        "{geprueft} Passwörter geprüft, erlaubt sind 5"
    );
}

#[tokio::test]
async fn x_zuruecksetzen_beendet_adresswechsel_und_alte_links() {
    let app = start_anmeldung(&[]).await;
    let email = mitarbeiterin(&app).await;
    let fremd = unique("fremd");
    let mut b = browser(&app, "10.13.0.1");
    anmelden_mit_code(&app, &mut b, &email, false).await;
    let r = b.post("account/address", json!({"email": fremd})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    let wechsel = mail_token(&app, &fremd, "Bitte bestätigen", 1).await;
    let (ok, alt) = cli(&app, &["link", "--email", &email]);
    assert!(ok, "{alt}");
    let (ok, neu) = cli(&app, &["link", "--email", &email]);
    assert!(ok, "{neu}");

    let r = browser(&app, "10.13.0.2")
        .post(
            "setup/password",
            json!({"token": token(&neu), "passwort": NEUES_PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.v);

    let r = browser(&app, "10.13.0.3")
        .post("address", json!({"token": wechsel}))
        .await;
    assert_eq!(r.status, 404, "Adresswechsel gilt nicht mehr: {}", r.v);
    let r = browser(&app, "10.13.0.4")
        .post(
            "setup/password",
            json!({"token": token(&alt), "passwort": PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 404, "der ältere Link ist verbraucht: {}", r.v);
}

/// The administration of one customer cannot lock out the person who manages all customers, and so cannot take over
/// those rights.
#[tokio::test]
async fn x_administration_cannot_lock_out_the_superadmin() {
    let app = start_anmeldung(&[]).await;
    let owner = unique("owner");
    einladen(&app, &owner, "Owner");
    let email = unique("kim");
    let t = einladen(&app, &email, "Kim Beispiel");
    let mut b = browser(&app, "10.14.0.1");
    let r = b
        .post("setup/password", json!({"token": t, "passwort": PASSWORT}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);

    let list = b.get("users").await;
    let entry = list.v["benutzer"]
        .as_array()
        .unwrap_or_else(|| panic!("{}", list.v))
        .iter()
        .find(|u| u["email"] == owner.as_str())
        .unwrap();
    assert_eq!(entry["changeable"], false, "{entry}");
    let id = entry["id"].as_u64().unwrap();
    for action in ["block", "remove"] {
        let r = b.post(&format!("users/{id}/{action}"), json!({})).await;
        assert_eq!(r.status, 403, "{action}: {}", r.v);
    }
    assert!(b.angemeldet().await);
    let superadmins: Vec<String> =
        sqlx::query_scalar("SELECT email FROM users WHERE superadmin <> 0 AND disabled_at IS NULL")
            .fetch_all(app.store.pool())
            .await
            .unwrap();
    assert_eq!(superadmins, [owner]);
}

const REDIRECT: &str = "https://claude.example.test/api/mcp/auth_callback";
const VERIFIER: &str = "dieser-verifier-ist-lang-genug-fuer-pkce-1234567890";

/// An assistant connected through the whole OAuth flow, with its tokens.
struct Assistant<'a> {
    app: &'a App,
    client: String,
    access: String,
    refresh: String,
}

impl Assistant<'_> {
    /// Status of a tool list over `/mcp`.
    async fn mcp(&self) -> u16 {
        let r = self
            .app
            .http
            .post(format!("{}/mcp", self.app.base))
            .bearer_auth(&self.access)
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .send()
            .await
            .unwrap();
        r.status().as_u16()
    }

    async fn renew(&self) -> u16 {
        let r = self
            .app
            .http
            .post(format!("{}/oauth/token", self.app.base))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", self.refresh.as_str()),
                ("client_id", self.client.as_str()),
            ])
            .send()
            .await
            .unwrap();
        r.status().as_u16()
    }

    async fn assert_disconnected(&self, occasion: &str) {
        assert_eq!(self.mcp().await, 401, "{occasion}: /mcp");
        assert_eq!(self.renew().await, 400, "{occasion}: renewal");
    }
}

/// Connects an assistant with the password; `b` must be a remembered device, so no mail code is asked for.
async fn connect_assistant<'a>(
    app: &'a App,
    b: &Browser<'_>,
    email: &str,
    password: &str,
) -> Assistant<'a> {
    let client: Value = app
        .http
        .post(format!("{}/oauth/register", app.base))
        .json(&json!({"client_name": "Beispiel-Assistent", "redirect_uris": [REDIRECT]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let client = client["client_id"].as_str().unwrap().to_string();
    let resource = format!("{}/mcp", app.base);
    let challenge = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        Sha256::digest(VERIFIER.as_bytes()),
    );
    let form = app
        .http
        .post(format!("{}/oauth/authorize", app.base))
        .form(&[
            ("response_type", "code"),
            ("client_id", client.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("resource", resource.as_str()),
            ("entscheidung", "zulassen"),
            ("email", email),
            ("passwort", password),
        ]);
    let r = b.kopf(form).send().await.unwrap();
    assert_eq!(r.status(), 303, "connected without a further step");
    let target = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
    let code = target
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let tokens: Value = app
        .http
        .post(format!("{}/oauth/token", app.base))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT),
            ("client_id", client.as_str()),
            ("code_verifier", VERIFIER),
            ("resource", resource.as_str()),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let a = Assistant {
        app,
        client,
        access: tokens["access_token"].as_str().unwrap().into(),
        refresh: tokens["refresh_token"].as_str().unwrap().into(),
    };
    assert_eq!(a.mcp().await, 200);
    a
}

/// Starts a change of the own sign-in address; returns the token from the mail to the new address.
async fn pending_address(app: &App, b: &mut Browser<'_>) -> String {
    let new = unique("neue-adresse");
    let r = b.post("account/address", json!({"email": new})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    mail_token(app, &new, "Bitte bestätigen", 1).await
}

async fn assert_address_link_void(app: &App, ip: &str, token: &str, occasion: &str) {
    let r = browser(app, ip)
        .post("address", json!({"token": token}))
        .await;
    assert_eq!(r.status, 404, "{occasion}: address link: {}", r.v);
}

#[tokio::test]
async fn x_password_change_ends_assistants() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.15.0.1");
    anmelden_mit_code(&app, &mut b, &email, true).await;
    let a = connect_assistant(&app, &b, &email, PASSWORT).await;
    let r = b
        .post("account/password", json!({"passwort": NEUES_PASSWORT}))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    a.assert_disconnected("new password").await;
    assert!(b.angemeldet().await, "the own session stays");
}

#[tokio::test]
async fn x_password_removal_ends_assistants() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.16.0.1");
    anmelden_mit_code(&app, &mut b, &email, true).await;
    // Removing the password needs a passkey to remain; its content does not matter here.
    sqlx::query(
        "INSERT INTO passkeys (user_id, credential_id, public_key, name, created_at) \
         SELECT id, UUID(), '', 'Testgerät', NOW(3) FROM users WHERE email = ?",
    )
    .bind(&email)
    .execute(app.store.pool())
    .await
    .unwrap();
    let a = connect_assistant(&app, &b, &email, PASSWORT).await;
    let r = b.post("account/password/remove", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.v);
    a.assert_disconnected("password removed").await;
}

#[tokio::test]
async fn x_sign_out_everywhere_ends_assistants_and_open_links() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.17.0.1");
    anmelden_mit_code(&app, &mut b, &email, true).await;
    let a = connect_assistant(&app, &b, &email, PASSWORT).await;
    let address = pending_address(&app, &mut b).await;
    let (ok, setup) = cli(&app, &["link", "--email", &email]);
    assert!(ok, "{setup}");

    let r = b.get("account/sessions").await;
    assert_eq!(r.v["assistants"], json!(["Beispiel-Assistent"]), "{}", r.v);
    let r = b.post("account/sessions/sign-out-others", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.v);

    a.assert_disconnected("signed out everywhere").await;
    assert_address_link_void(&app, "10.17.0.2", &address, "signed out everywhere").await;
    let r = browser(&app, "10.17.0.3")
        .get(&format!("setup?token={}", token(&setup)))
        .await;
    assert_eq!(r.status, 404, "setup link: {}", r.v);
    let r = b.get("account/sessions").await;
    assert_eq!(r.v["assistants"], json!([]), "{}", r.v);
    assert!(b.angemeldet().await, "the own session stays");

    // Connecting again works.
    connect_assistant(&app, &b, &email, PASSWORT).await;
}

#[tokio::test]
async fn x_block_voids_open_links_for_good() {
    let app = start_anmeldung(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let email = mitarbeiterin(&app).await;
    let mut b = browser(&app, "10.18.0.1");
    anmelden_mit_code(&app, &mut b, &email, true).await;
    let a = connect_assistant(&app, &b, &email, PASSWORT).await;
    let address = pending_address(&app, &mut b).await;
    // Somebody invited who has not set up anything yet.
    let guest = unique("gast");
    let invitation = einladen(&app, &guest, "Gast Beispiel");

    let now = chrono::Utc::now();
    for who in [&email, &guest] {
        let id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
            .bind(who)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
        newsletter::benutzer::sperren(&app.store, id, None, now)
            .await
            .unwrap();
        newsletter::benutzer::entsperren(&app.store, id, None, now)
            .await
            .unwrap();
    }

    a.assert_disconnected("blocked").await;
    assert_address_link_void(&app, "10.18.0.2", &address, "blocked").await;
    let r = browser(&app, "10.18.0.3")
        .post(
            "setup/password",
            json!({"token": invitation, "passwort": PASSWORT}),
        )
        .await;
    assert_eq!(r.status, 404, "invitation: {}", r.v);
}

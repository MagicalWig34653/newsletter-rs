//! Remote-MCP unter /mcp mit OAuth (Vorbild thermoctl): Metadaten, Selbstanmeldung der Clients,
//! Anmeldung per Passkey (virtueller Authenticator `passkey::testgeraet`) mit Zustimmung, Code-Tausch mit PKCE, Refresh-Rotation und die Prüfung am Endpunkt.
//! Gegen eine echte MariaDB (TEST_DATABASE_URL), Mails im Speicher.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::installation::Installation;
use newsletter::passkey::testgeraet::{self, Geraet};
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use sha2::Digest;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "https://news.example.test";
const RESOURCE: &str = "https://news.example.test/mcp";
const REDIRECT: &str = "https://claude.example.test/api/mcp/auth_callback";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk_dBjftJeZ4CVP";

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    now: Arc<Mutex<DateTime<Utc>>>,
    installation: Arc<Installation>,
    /// Virtuelle Geräte der Benutzer, nach Adresse.
    geraete: Mutex<std::collections::HashMap<String, Geraet>>,
}

struct Resp {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {} {}", self.status, self.body))
    }
    fn header(&self, k: &str) -> String {
        self.headers
            .get(k)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default()
    }
}

async fn env_mit(mcp: bool) -> Env {
    let st = datenbank("newsletter@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    sqlx::query("UPDATE mandanten SET pruefadressen = 'pruefung@example.test' WHERE id = 1")
        .execute(st.pool())
        .await
        .unwrap();
    let installation = Installation::neu(mcp, vec![], TrustedProxies::default());
    let app = router(Options {
        clock: Arc::new(move || *n.lock().unwrap()),
        passkey: Some(rp(PUBLIC)),
        ..options(&st, mail.clone(), PUBLIC, installation.clone())
    });
    Env {
        app,
        st,
        mail,
        now,
        installation,
        geraete: Mutex::default(),
    }
}

async fn env() -> Env {
    env_mit(true).await
}

fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier))
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn form(pairs: &[(&str, &str)]) -> String {
    let mut f = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        f.append_pair(k, v);
    }
    f.finish()
}

fn query_of(location: &str) -> std::collections::HashMap<String, String> {
    url::Url::parse(location)
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

impl Env {
    async fn send(&self, method: &str, uri: &str, headers: &[(&str, &str)], body: &str) -> Resp {
        self.send_von(
            SocketAddr::from(([192, 0, 2, 1], 40000)),
            method,
            uri,
            headers,
            body,
        )
        .await
    }

    async fn send_von(
        &self,
        peer: SocketAddr,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Resp {
        let mut b = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let mut r = b.body(Body::from(body.to_string())).unwrap();
        r.extensions_mut().insert(ConnectInfo(peer));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn get(&self, uri: &str) -> Resp {
        self.send("GET", uri, &[], "").await
    }

    async fn post_form(&self, uri: &str, pairs: &[(&str, &str)]) -> Resp {
        self.send(
            "POST",
            uri,
            &[("content-type", "application/x-www-form-urlencoded")],
            &form(pairs),
        )
        .await
    }

    /// Legt einen Benutzer mit Passkey auf einem virtuellen Gerät an und gibt ihm eine eigene Gruppe mit
    /// genau diesen Rechten.
    async fn benutzer(&self, email: &str, rechte: &[&str]) -> u64 {
        use newsletter::benutzer;
        let now = *self.now.lock().unwrap();
        let gruppe = format!("g-{}", &email[..email.find('@').unwrap()]);
        // The chat does no more than the administration: add the rights of the same actions there.
        let mut rechte = rechte.to_vec();
        if rechte.contains(&"assistent.lesen") {
            rechte.push("versand.lesen");
        }
        if rechte.contains(&"assistent.versenden") {
            rechte.extend(["versand.bearbeiten", "versand.freigeben"]);
        }
        benutzer::create_role(&self.st, &gruppe, "", &rechte, "web", None, now)
            .await
            .unwrap();
        let (id, g) =
            testgeraet::person(&self.st, &rp(PUBLIC), email, "Test", &[&gruppe], now).await;
        self.geraete.lock().unwrap().insert(email.to_string(), g);
        id
    }

    /// Antwort des Geräts von `email` auf frische Optionen der Anmeldeseite (wie `passkey.js`).
    async fn passkey(&self, email: &str) -> String {
        let r = self
            .send(
                "POST",
                "/oauth/passkey/optionen",
                &[("content-type", "application/json"), ("origin", PUBLIC)],
                "{}",
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let o = r.json();
        let mut g = self.geraete.lock().unwrap();
        let g = g.get_mut(email).expect("Gerät des Benutzers");
        g.holen(&o).to_string()
    }

    async fn register(&self) -> String {
        let r = self
            .send(
                "POST",
                "/oauth/register",
                &[("content-type", "application/json")],
                &json!({"client_name": "Claude", "redirect_uris": [REDIRECT]}).to_string(),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        r.json()["client_id"].as_str().unwrap().to_string()
    }

    fn authorize_query(&self, client: &str, scope: Option<&str>) -> String {
        let mut q = format!(
            "response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state=xyz&resource={}",
            enc(client),
            enc(REDIRECT),
            challenge(VERIFIER),
            enc(RESOURCE)
        );
        if let Some(s) = scope {
            q.push_str(&format!("&scope={}", enc(s)));
        }
        q
    }

    /// Anmeldung per Passkey und Zustimmung im Formular; liefert die Antwort (bei Erfolg 303 zum Client).
    async fn zustimmen(&self, client: &str, email: &str, scope: Option<&str>) -> Resp {
        let pk = self.passkey(email).await;
        self.zustimmen_mit(client, &pk, scope).await
    }

    async fn zustimmen_mit(&self, client: &str, passkey: &str, scope: Option<&str>) -> Resp {
        let mut f = vec![
            ("response_type", "code"),
            ("client_id", client),
            ("redirect_uri", REDIRECT),
            ("code_challenge_method", "S256"),
            ("state", "xyz"),
            ("resource", RESOURCE),
            ("passkey", passkey),
            ("entscheidung", "zulassen"),
        ];
        let ch = challenge(VERIFIER);
        f.push(("code_challenge", &ch));
        if let Some(s) = scope {
            f.push(("scope", s));
        }
        self.post_form("/oauth/authorize", &f).await
    }

    async fn code(&self, client: &str, email: &str, scope: Option<&str>) -> String {
        let r = self.zustimmen(client, email, scope).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        let q = query_of(&r.header("location"));
        assert_eq!(q["state"], "xyz");
        assert_eq!(q["iss"], PUBLIC);
        q["code"].clone()
    }

    async fn tausch(&self, client: &str, code: &str) -> Resp {
        self.post_form(
            "/oauth/token",
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", REDIRECT),
                ("client_id", client),
                ("code_verifier", VERIFIER),
                ("resource", RESOURCE),
            ],
        )
        .await
    }

    /// Kompletter Ablauf bis zum Token-Paar.
    async fn tokens(&self, email: &str, rechte: &[&str], scope: Option<&str>) -> (String, Value) {
        self.benutzer(email, rechte).await;
        let client = self.register().await;
        let code = self.code(&client, email, scope).await;
        let r = self.tausch(&client, &code).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        assert_eq!(r.header("cache-control"), "no-store");
        (client, r.json())
    }

    async fn refresh(&self, client: &str, token: &str) -> Resp {
        self.post_form(
            "/oauth/token",
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", token),
                ("client_id", client),
            ],
        )
        .await
    }

    async fn mcp(&self, token: Option<&str>, msg: Value) -> Resp {
        let auth = token.map(|t| format!("Bearer {t}"));
        let mut h = vec![
            ("content-type", "application/json"),
            ("accept", "application/json, text/event-stream"),
        ];
        if let Some(a) = &auth {
            h.push(("authorization", a));
        }
        self.send("POST", "/mcp", &h, &msg.to_string()).await
    }

    async fn werkzeuge(&self, token: &str) -> Vec<String> {
        let r = self
            .mcp(
                Some(token),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        r.json()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }

    async fn aufruf(&self, token: &str, name: &str, args: Value) -> Resp {
        self.mcp(
            Some(token),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                   "params": {"name": name, "arguments": args}}),
        )
        .await
    }
}

const ALLE: &[&str] = &["assistent.lesen", "assistent.versenden"];

fn tok(v: &Value, k: &str) -> String {
    v[k].as_str()
        .unwrap_or_else(|| panic!("{k} fehlt: {v}"))
        .to_string()
}

#[tokio::test]
async fn metadaten_der_ressource_und_des_servers() {
    let e = env().await;
    for pfad in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let r = e.get(pfad).await;
        assert_eq!(r.status, StatusCode::OK, "{pfad}");
        let v = r.json();
        assert_eq!(v["resource"], RESOURCE);
        assert_eq!(v["authorization_servers"], json!([PUBLIC]));
        assert_eq!(v["scopes_supported"], json!(ALLE));
    }
    for pfad in [
        "/.well-known/oauth-authorization-server",
        "/.well-known/oauth-authorization-server/mcp",
    ] {
        let v = e.get(pfad).await.json();
        assert_eq!(v["issuer"], PUBLIC);
        assert_eq!(
            v["authorization_endpoint"],
            format!("{PUBLIC}/oauth/authorize")
        );
        assert_eq!(v["token_endpoint"], format!("{PUBLIC}/oauth/token"));
        assert_eq!(
            v["registration_endpoint"],
            format!("{PUBLIC}/oauth/register")
        );
        assert_eq!(v["revocation_endpoint"], format!("{PUBLIC}/oauth/revoke"));
        assert_eq!(v["code_challenge_methods_supported"], json!(["S256"]));
        assert_eq!(v["token_endpoint_auth_methods_supported"], json!(["none"]));
        assert_eq!(v["response_types_supported"], json!(["code"]));
        assert_eq!(
            v["grant_types_supported"],
            json!(["authorization_code", "refresh_token"])
        );
    }
}

#[tokio::test]
async fn ohne_einstellung_kein_endpunkt() {
    let e = env_mit(false).await;
    assert_eq!(
        e.get("/.well-known/oauth-protected-resource").await.status,
        StatusCode::NOT_FOUND
    );
    let r = e
        .mcp(None, json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .send(
            "POST",
            "/oauth/register",
            &[("content-type", "application/json")],
            "{}",
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn token_fehlt_401_mit_verweis_auf_die_metadaten() {
    let e = env().await;
    let r = e
        .mcp(
            None,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let w = r.header("www-authenticate");
    assert!(w.starts_with("Bearer "), "{w}");
    assert!(
        w.contains(&format!(
            "resource_metadata=\"{PUBLIC}/.well-known/oauth-protected-resource/mcp\""
        )),
        "{w}"
    );
    assert!(!w.contains("invalid_token"), "{w}");
}

#[tokio::test]
async fn token_ungueltig_401() {
    let e = env().await;
    for t in ["quatsch", "", "Basic abc"] {
        let r = e
            .mcp(
                Some(t),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{t}");
    }
    let r = e
        .mcp(
            Some("quatsch"),
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        )
        .await;
    assert!(
        r.header("www-authenticate")
            .contains("error=\"invalid_token\""),
        "{}",
        r.header("www-authenticate")
    );
}

#[tokio::test]
async fn ganzer_ablauf_bis_zum_werkzeug() {
    let e = env().await;
    let (_, t) = e.tokens("leitung@example.test", ALLE, None).await;
    assert_eq!(t["token_type"], "Bearer");
    assert_eq!(t["expires_in"], 3600);
    assert_eq!(t["scope"], "assistent.lesen assistent.versenden");
    let access = tok(&t, "access_token");
    let r = e
        .mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                   "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                              "clientInfo": {"name": "t", "version": "1"}}}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.header("content-type").starts_with("application/json"));
    assert_eq!(r.json()["result"]["serverInfo"]["name"], "newsletter");
    // Benachrichtigungen: 202 ohne Inhalt.
    let r = e
        .mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert!(r.body.is_empty());
    let w = e.werkzeuge(&access).await;
    for n in [
        "entwurf_speichern",
        "test_mail_senden",
        "freigeben",
        "bericht",
        "campaign_list",
    ] {
        assert!(w.contains(&n.to_string()), "{n} fehlt in {w:?}");
    }
    let r = e
        .aufruf(
            &access,
            "entwurf_speichern",
            json!({"betreff": "Dezember", "text": "Hallo"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let v = r.json();
    assert_ne!(v["result"]["isError"], true, "{v}");
    let id = v["result"]["structuredContent"]["id"].clone();
    // Test-Mail geht an die Prüfadresse; den Freigabe-Code sieht nur, wer die Mail liest.
    let r = e
        .aufruf(&access, "test_mail_senden", json!({"id": id}))
        .await;
    assert_ne!(r.json()["result"]["isError"], true, "{}", r.body);
    let sent = e.mail.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "pruefung@example.test");
    assert!(!r.body.contains("Freigabe-Code:"), "{}", r.body);
}

#[tokio::test]
async fn token_abgelaufen_401_und_refresh_hilft() {
    let e = env().await;
    let (client, t) = e.tokens("a@example.test", ALLE, None).await;
    let access = tok(&t, "access_token");
    *e.now.lock().unwrap() += Duration::minutes(61);
    let r = e
        .mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(r.header("www-authenticate").contains("invalid_token"));
    let r = e.refresh(&client, &tok(&t, "refresh_token")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let neu = r.json();
    assert_ne!(neu["refresh_token"], t["refresh_token"]);
    let r = e
        .mcp(
            Some(&tok(&neu, "access_token")),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // Refresh-Token nach 30 Tagen ungültig.
    *e.now.lock().unwrap() += Duration::days(31);
    let r = e.refresh(&client, &tok(&neu, "refresh_token")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"], "invalid_grant");
}

#[tokio::test]
async fn falscher_scope_403_und_gefilterte_werkzeuge() {
    let e = env().await;
    let (_, t) = e
        .tokens("lesen@example.test", ALLE, Some("assistent.lesen"))
        .await;
    assert_eq!(t["scope"], "assistent.lesen");
    let access = tok(&t, "access_token");
    let mut w = e.werkzeuge(&access).await;
    w.sort();
    assert_eq!(
        w,
        vec![
            "admin_appearance".to_string(),
            "audit_log".to_string(),
            "bericht".to_string(),
            "campaign_list".to_string(),
            "check_draft".to_string(),
            "contact".to_string(),
            "contacts".to_string(),
            "draft_read".to_string(),
            "draft_versions".to_string(),
            "groups".to_string(),
            "interessenten".to_string(),
            "mail_server_check".to_string(),
            "mail_servers".to_string(),
            "media_get".to_string(),
            "media_list".to_string(),
            "newsletter_groups".to_string(),
            "newsletter_link_check".to_string(),
            "newsletter_settings".to_string(),
            "newsletters".to_string(),
            "optin_ways".to_string(),
            "overview".to_string(),
            "people".to_string(),
            "person".to_string(),
            "roles".to_string(),
            "senders".to_string(),
            "signup_mail_read".to_string(),
            "signup_mails".to_string(),
            "signup_protection".to_string(),
            "signup_protection_rejections".to_string(),
            "tags".to_string(),
            "template_list".to_string()
        ]
    );
    let r = e
        .aufruf(
            &access,
            "entwurf_speichern",
            json!({"betreff": "x", "text": "y"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let h = r.header("www-authenticate");
    assert!(h.contains("error=\"insufficient_scope\""), "{h}");
    assert!(h.contains("scope=\"assistent.versenden\""), "{h}");
    let r = e.aufruf(&access, "campaign_list", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

#[tokio::test]
async fn rechte_des_benutzers_begrenzen_den_scope() {
    let e = env().await;
    // Nur Leserecht in der Gruppe: der volle Wunsch wird auf das Recht gekürzt.
    let (_, t) = e
        .tokens(
            "nurlesen@example.test",
            &["assistent.lesen"],
            Some("assistent.lesen assistent.versenden"),
        )
        .await;
    assert_eq!(t["scope"], "assistent.lesen");
    // Ohne jedes Recht für den Assistenten keine Zustimmung.
    e.benutzer("ohne@example.test", &["kontakte.lesen"]).await;
    let client = e.register().await;
    let r = e.zustimmen(&client, "ohne@example.test", None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    assert!(r.body.contains("keine Berechtigung"), "{}", r.body);
    // Unbekannter Scope: Fehler zurück an den Client.
    let r = e
        .get(&format!(
            "/oauth/authorize?{}",
            e.authorize_query(&client, Some("alles"))
        ))
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    assert_eq!(query_of(&r.header("location"))["error"], "invalid_scope");
}

#[tokio::test]
async fn rechte_entzogen_oder_gesperrt_wirkt_sofort() {
    let e = env().await;
    let (client, t) = e.tokens("weg@example.test", ALLE, None).await;
    let access = tok(&t, "access_token");
    sqlx::query("UPDATE users SET disabled_at = NOW() WHERE email = ?")
        .bind("weg@example.test")
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e
        .mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.refresh(&client, &tok(&t, "refresh_token")).await;
    assert_eq!(r.json()["error"], "invalid_grant");

    // The right taken out of the role: the tool is not allowed any more.
    let (_, t) = e.tokens("entzug@example.test", ALLE, None).await;
    sqlx::query(
        "DELETE r FROM role_rights r JOIN access_grants a ON a.role_id = r.role_id \
         JOIN users u ON u.id = a.user_id WHERE u.email = ? AND r.`right` = 'assistent.versenden'",
    )
    .bind("entzug@example.test")
    .execute(e.st.pool())
    .await
    .unwrap();
    let r = e
        .aufruf(
            &tok(&t, "access_token"),
            "entwurf_speichern",
            json!({"betreff": "x", "text": "y"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
}

/// Unter https trägt das Cookie der Sitzung beim Setzen wie beim Löschen dieselben Merkmale, samt `Secure`.
#[tokio::test]
async fn sitzungs_cookie_unter_https_wird_wie_gesetzt_geloescht() {
    let e = env().await;
    e.benutzer("p@example.test", ALLE).await;
    let o = e
        .send(
            "POST",
            "/admin/api/passkey/options",
            &[("content-type", "application/json"), ("origin", PUBLIC)],
            "{}",
        )
        .await;
    let pk = e
        .geraete
        .lock()
        .unwrap()
        .get_mut("p@example.test")
        .unwrap()
        .holen(&o.json());
    let r = e
        .send(
            "POST",
            "/admin/api/sign-in",
            &[("content-type", "application/json"), ("origin", PUBLIC)],
            &json!({"credential": pk}).to_string(),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let gesetzt = r.header("set-cookie");
    let cookie = gesetzt.split(';').next().unwrap().to_string();
    let csrf = r.json()["csrf"].as_str().unwrap().to_string();
    let r = e
        .send(
            "POST",
            "/admin/api/sign-out",
            &[
                ("content-type", "application/json"),
                ("origin", PUBLIC),
                ("cookie", &cookie),
                ("x-csrf-token", &csrf),
            ],
            "{}",
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let merkmale = "Path=/admin; HttpOnly; SameSite=Strict; Max-Age";
    assert!(
        gesetzt.ends_with(&format!("{merkmale}=86400; Secure")),
        "{gesetzt}"
    );
    assert_eq!(
        r.header("set-cookie"),
        format!("nl_verwaltung=; {merkmale}=0; Secure")
    );
}

/// Beide Anmeldewege nennen eine Sperre mit demselben Satz samt Ende (deutsche Zeit, auf die volle Minute
/// aufgerundet), bei Passwort und Passkey, für die Adresse wie für das Konto.
#[tokio::test]
async fn sperre_nennt_auf_beiden_wegen_denselben_text_mit_ende() {
    let e = env().await;
    e.benutzer("p@example.test", ALLE).await;
    let client = e.register().await;
    let vor = |d: Duration| *e.now.lock().unwrap() += d;
    let assistent = async |felder: &[(&str, &str)]| {
        let ch = challenge(VERIFIER);
        let mut f = vec![
            ("response_type", "code"),
            ("client_id", client.as_str()),
            ("redirect_uri", REDIRECT),
            ("code_challenge", ch.as_str()),
            ("code_challenge_method", "S256"),
            ("resource", RESOURCE),
            ("entscheidung", "zulassen"),
        ];
        f.extend_from_slice(felder);
        e.post_form("/oauth/authorize", &f).await
    };
    let verwaltung = async |pfad: &str, body: Value| {
        e.send(
            "POST",
            pfad,
            &[("content-type", "application/json"), ("origin", PUBLIC)],
            &body.to_string(),
        )
        .await
    };
    let falsch = [
        ("email", "p@example.test"),
        ("passwort", "falsch-aber-lang"),
    ];
    let beide_nennen = async |text: &str| {
        let pk = e.passkey("p@example.test").await;
        for felder in [&falsch[..], &[("passkey", pk.as_str())]] {
            let r = assistent(felder).await;
            assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
            assert!(r.body.contains(text), "{text} fehlt: {}", r.body);
        }
        let r = verwaltung(
            "/admin/api/sign-in/password",
            json!({"email": "p@example.test", "passwort": "falsch-aber-lang"}),
        )
        .await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
        assert_eq!(r.json()["fehler"], text);
        assert!(r.json()["gesperrt_bis"].is_string(), "{}", r.body);
    };

    // Adresse: 5 Fehlversuche, 15 Minuten.
    vor(Duration::seconds(30));
    for _ in 0..5 {
        assistent(&falsch).await;
    }
    beide_nennen("Zu viele Versuche. Die Anmeldung ist bis 11:16 Uhr gesperrt.").await;

    // Konto: 50 Fehlversuche in 24 Stunden, 60 Minuten; dabei unter der Schwelle der Adresse bleiben.
    for i in 0..45 {
        if i % 4 == 0 {
            vor(Duration::minutes(16));
        }
        assistent(&falsch).await;
    }
    vor(Duration::minutes(16));
    let r = verwaltung(
        "/admin/api/sign-in/password",
        json!({"email": "p@example.test", "passwort": "falsch-aber-lang"}),
    )
    .await;
    assert_eq!(r.json()["konto"], true, "{}", r.body);
    let text = r.json()["fehler"].as_str().unwrap().to_string();
    assert!(text.contains(" Uhr gesperrt."), "{text}");
    let r = assistent(&falsch).await;
    assert!(r.body.contains(&text), "{text} fehlt: {}", r.body);
}

#[tokio::test]
async fn anmeldeseite_und_falscher_passkey() {
    let e = env().await;
    e.benutzer("p@example.test", ALLE).await;
    let client = e.register().await;
    let r = e
        .get(&format!(
            "/oauth/authorize?{}",
            e.authorize_query(&client, None)
        ))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.header("content-type").starts_with("text/html"));
    assert_eq!(r.header("cache-control"), "no-store");
    // Browser schicken bei „no-referrer“ für Formular-POSTs `Origin: null`; die Prüfung des Ursprungs
    // beim Abschicken bräuchte dann eine Ausnahme. „same-origin“ verrät nach außen ebenfalls nichts.
    assert_eq!(r.header("referrer-policy"), "same-origin");
    let csp = r.header("content-security-policy");
    assert!(csp.contains("frame-ancestors 'none'"));
    assert!(!csp.contains("unsafe-inline"), "{csp}");
    // Nach dem Abschicken leitet der Server zum Client weiter; Browser prüfen auch dieses Ziel gegen
    // form-action. Erlaubt ist genau der Ursprung der Rücksprungadresse dieser Anfrage.
    assert!(
        csp.contains("form-action 'self' https://claude.example.test;"),
        "{csp}"
    );
    // Das Newsletter-Icon im Tab (Karte 385C011C), von der eigenen Adresse und ohne fremde Quelle.
    for erwartet in [
        r#"<link rel="icon" type="image/png" sizes="16x16" href="/admin/icon/favicon-16.png">"#,
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/admin/icon/favicon-32.png">"#,
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/admin/icon/apple-touch-icon.png">"#,
    ] {
        assert!(r.body.contains(erwartet), "fehlt: {erwartet}");
    }
    assert!(r.body.contains("Claude"), "Name des Clients fehlt");
    assert!(r.body.contains("claude.example.test"), "Ziel fehlt");
    // Passkey oder E-Mail und Passwort; das Skript kommt als eigene Datei.
    assert!(r.body.contains("Mit Passkey anmelden"));
    assert!(r.body.contains("name=\"passkey\""));
    // Seit Karte CE6D8F74 auch mit E-Mail und Passwort.
    assert!(r.body.contains("type=\"password\""));
    assert!(r.body.contains("name=\"passwort\""));
    assert!(
        r.body
            .contains("<script src=\"/oauth/passkey.js\"></script>")
    );
    let js = e.get("/oauth/passkey.js").await;
    assert_eq!(js.status, StatusCode::OK);
    assert!(js.header("content-type").starts_with("text/javascript"));
    assert!(js.body.contains("navigator.credentials.get"));
    // Gestaltet wie die Anmeldung der Verwaltung (Karte, Knöpfe, hell und dunkel); eigene Datei wegen CSP.
    assert!(
        r.body
            .contains("<link rel=\"stylesheet\" href=\"/oauth/stil.css\">")
    );
    assert!(r.body.contains("class=\"karte\""), "Karte fehlt");
    assert!(r.body.contains("class=\"primaer\""), "Hauptknopf fehlt");
    let stil = e.get("/oauth/stil.css").await;
    assert_eq!(stil.status, StatusCode::OK);
    assert!(stil.header("content-type").starts_with("text/css"));
    assert!(stil.body.contains("prefers-color-scheme: dark"));
    assert!(stil.body.contains(".karte"));
    // Lab glass look like the administration: orange main button, its heading font served by the program itself.
    assert!(stil.body.contains("--haupt: #f4822f"), "main button colour");
    assert!(
        stil.body.contains("url(\"/oauth/national-park.woff2\")"),
        "heading font"
    );
    let font = e.get("/oauth/national-park.woff2").await;
    assert_eq!(font.status, StatusCode::OK);
    assert_eq!(font.header("content-type"), "font/woff2");
    assert!(
        r.header("content-security-policy")
            .contains("font-src 'self';"),
        "font blocked by the policy"
    );
    // Fehlermeldung wie in der Verwaltung: gleicher Kasten mit Symbol, gleicher Wortlaut beim Abbruch.
    assert!(
        r.body
            .contains("<div class=\"fehler\" role=\"alert\" id=\"passkey-meldung\" hidden>"),
        "Meldungskasten fehlt"
    );
    assert!(r.body.contains("class=\"fehler-symbol\""), "Symbol fehlt");
    assert!(js.body.contains(
        "Der Vorgang wurde abgebrochen oder hat zu lange gedauert. Bitte noch einmal versuchen."
    ));
    assert!(!js.body.contains("Die Anmeldung wurde abgebrochen"));
    // Optionen nur vom eigenen Ursprung.
    let r = e
        .send(
            "POST",
            "/oauth/passkey/optionen",
            &[
                ("content-type", "application/json"),
                ("origin", "https://boese.example.test"),
            ],
            "{}",
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // Ohne, mit kaputtem oder fremdem Passkey: gleiche Ablehnung.
    let mut fremd = Geraet::neu(PUBLIC);
    let x = e.benutzer("x@example.test", ALLE).await;
    let jetzt = *e.now.lock().unwrap();
    let o = newsletter::passkey::registrierung_beginnen(&e.st, &rp(PUBLIC), x, None, jetzt)
        .await
        .unwrap();
    fremd.erzeugen(&o);
    let r = e
        .send(
            "POST",
            "/oauth/passkey/optionen",
            &[("content-type", "application/json"), ("origin", PUBLIC)],
            "{}",
        )
        .await;
    let fremd_pk = fremd.holen(&r.json()).to_string();
    let setze_ursprung = |o: &str| {
        e.geraete
            .lock()
            .unwrap()
            .get_mut("p@example.test")
            .unwrap()
            .origin = o.into();
    };
    setze_ursprung("https://boese.example.test");
    let phishing = e.passkey("p@example.test").await;
    setze_ursprung(PUBLIC);
    for pk in ["", "{kaputt", fremd_pk.as_str(), phishing.as_str()] {
        let r = e.zustimmen_mit(&client, pk, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{pk}");
        assert!(
            r.body.contains("Die Anmeldung hat nicht geklappt"),
            "{}",
            r.body
        );
    }
    // Dieselbe Antwort zweimal: die Challenge ist verbraucht.
    let pk = e.passkey("p@example.test").await;
    assert_eq!(
        e.zustimmen_mit(&client, &pk, None).await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        e.zustimmen_mit(&client, &pk, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    // Ablehnen schickt access_denied zurück.
    let ch = challenge(VERIFIER);
    let r = e
        .post_form(
            "/oauth/authorize",
            &[
                ("response_type", "code"),
                ("client_id", &client),
                ("redirect_uri", REDIRECT),
                ("code_challenge", &ch),
                ("code_challenge_method", "S256"),
                ("state", "xyz"),
                ("resource", RESOURCE),
                ("entscheidung", "ablehnen"),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let q = query_of(&r.header("location"));
    assert_eq!(q["error"], "access_denied");
    assert_eq!(q["state"], "xyz");
    // Fremde Webseite darf das Formular nicht abschicken.
    let r = e
        .send(
            "POST",
            "/oauth/authorize",
            &[
                ("content-type", "application/x-www-form-urlencoded"),
                ("origin", "https://boese.example.test"),
            ],
            &form(&[("client_id", &client)]),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn unzulaessige_anfragen_an_authorize() {
    let e = env().await;
    let client = e.register().await;
    let q = e.authorize_query(&client, None);
    // Unbekannter Client oder fremde Rücksprungadresse: Fehlerseite, keine Weiterleitung.
    for kaputt in [
        q.replace(&enc(&client), "unbekannt"),
        q.replace(&enc(REDIRECT), &enc("https://boese.example.test/cb")),
    ] {
        let r = e.get(&format!("/oauth/authorize?{kaputt}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{kaputt}");
        assert!(r.header("location").is_empty());
    }
    // Fehlende oder falsche Ressource, fehlendes PKCE: Fehler zurück an den Client.
    for (kaputt, fehler) in [
        (
            q.replace(&format!("&resource={}", enc(RESOURCE)), ""),
            "invalid_target",
        ),
        (
            q.replace(&enc(RESOURCE), &enc("https://andere.example.test/mcp")),
            "invalid_target",
        ),
        (
            q.replace(
                "&code_challenge_method=S256",
                "&code_challenge_method=plain",
            ),
            "invalid_request",
        ),
        (
            q.replace("response_type=code", "response_type=token"),
            "unsupported_response_type",
        ),
    ] {
        let r = e.get(&format!("/oauth/authorize?{kaputt}")).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{kaputt}: {}", r.body);
        let loc = query_of(&r.header("location"));
        assert_eq!(loc["error"], fehler, "{kaputt}");
        assert_eq!(loc["state"], "xyz");
    }
}

#[tokio::test]
async fn code_tausch_pruefungen_und_wiederholung() {
    let e = env().await;
    e.benutzer("c@example.test", ALLE).await;
    let client = e.register().await;
    // Falscher Verifier: abgelehnt, und der Code ist damit verbraucht.
    let code = e.code(&client, "c@example.test", None).await;
    let r = e
        .post_form(
            "/oauth/token",
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", REDIRECT),
                ("client_id", &client),
                ("code_verifier", &"x".repeat(43)),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"], "invalid_grant");
    assert_eq!(
        e.tausch(&client, &code).await.json()["error"],
        "invalid_grant"
    );
    // Abgelaufener Code (5 Minuten).
    let code = e.code(&client, "c@example.test", None).await;
    *e.now.lock().unwrap() += Duration::minutes(6);
    assert_eq!(
        e.tausch(&client, &code).await.json()["error"],
        "invalid_grant"
    );
    // Zweiter Tausch desselben Codes sperrt die daraus entstandenen Tokens.
    let code = e.code(&client, "c@example.test", None).await;
    let t = e.tausch(&client, &code).await.json();
    let access = tok(&t, "access_token");
    assert_eq!(
        e.tausch(&client, &code).await.json()["error"],
        "invalid_grant"
    );
    let r = e
        .mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // Unbekannte Grant-Art.
    let r = e
        .post_form("/oauth/token", &[("grant_type", "password")])
        .await;
    assert_eq!(r.json()["error"], "unsupported_grant_type");
}

#[tokio::test]
async fn refresh_wiederverwendet_sperrt_die_familie() {
    let e = env().await;
    let (client, t) = e.tokens("r@example.test", ALLE, None).await;
    let alt = tok(&t, "refresh_token");
    let neu = e.refresh(&client, &alt).await.json();
    // Das alte Refresh-Token noch einmal: alles aus dieser Anmeldung ist gesperrt.
    let r = e.refresh(&client, &alt).await;
    assert_eq!(r.json()["error"], "invalid_grant");
    let r = e
        .mcp(
            Some(&tok(&neu, "access_token")),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        e.refresh(&client, &tok(&neu, "refresh_token")).await.json()["error"],
        "invalid_grant"
    );
}

#[tokio::test]
async fn widerruf() {
    let e = env().await;
    let (client, t) = e.tokens("w@example.test", ALLE, None).await;
    let r = e
        .post_form(
            "/oauth/revoke",
            &[("token", &tok(&t, "refresh_token")), ("client_id", &client)],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = e
        .mcp(
            Some(&tok(&t, "access_token")),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // Unbekanntes Token: dieselbe Antwort.
    let r = e
        .post_form("/oauth/revoke", &[("token", "gibtsnicht")])
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn registrierung_prueft_die_angaben() {
    let e = env().await;
    for body in [
        json!({"client_name": "x", "redirect_uris": ["http://boese.example.test/cb"]}),
        json!({"client_name": "x", "redirect_uris": []}),
        json!({"client_name": "x", "redirect_uris": ["https://a.example.test/cb#frag"]}),
        json!({"client_name": "x", "redirect_uris": ["kein url"]}),
        json!({"client_name": "x", "redirect_uris": ["https://a.example.test/cb"],
               "token_endpoint_auth_method": "client_secret_basic"}),
    ] {
        let r = e
            .send(
                "POST",
                "/oauth/register",
                &[("content-type", "application/json")],
                &body.to_string(),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(r.json()["error"], "invalid_client_metadata", "{body}");
    }
    // Lokale Rücksprungadressen (Claude Code, Desktop) dürfen http sein.
    let r = e
        .send(
            "POST",
            "/oauth/register",
            &[("content-type", "application/json")],
            &json!({"redirect_uris": ["http://localhost:33418/callback", "http://127.0.0.1:5000/cb"]})
                .to_string(),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let v = r.json();
    assert_eq!(v["token_endpoint_auth_method"], "none");
    assert!(v["client_id"].as_str().unwrap().len() >= 20);
}

#[tokio::test]
async fn endpunkt_transport() {
    let e = env().await;
    let (_, t) = e.tokens("t@example.test", ALLE, None).await;
    let access = tok(&t, "access_token");
    let auth = format!("Bearer {access}");
    // Kein SSE-Strom: GET 405.
    let r = e.send("GET", "/mcp", &[("authorization", &auth)], "").await;
    assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED);
    // Fremder Origin (DNS-Rebinding): 403.
    let r = e
        .send(
            "POST",
            "/mcp",
            &[
                ("authorization", &auth),
                ("content-type", "application/json"),
                ("origin", "https://boese.example.test"),
            ],
            &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string(),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Kaputtes JSON: Parse-Fehler nach JSON-RPC.
    let r = e
        .send(
            "POST",
            "/mcp",
            &[
                ("authorization", &auth),
                ("content-type", "application/json"),
            ],
            "{kaputt",
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"]["code"], -32700);
    // Größere Entwürfe (HTML) passen durch.
    let gross = "x".repeat(200_000);
    let r = e
        .aufruf(
            &access,
            "entwurf_speichern",
            json!({"betreff": "gross", "text": "t", "html": format!("<p>{gross}</p>")}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn schalter_fuer_den_assistenten_wirkt_ohne_neustart() {
    let e = env_mit(false).await;
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    assert_eq!(
        e.mcp(None, ping.clone()).await.status,
        StatusCode::NOT_FOUND
    );
    // Einschalten in der Verwaltung: derselbe Prozess antwortet sofort (ohne Anmeldung: 401, nicht mehr 404).
    e.installation
        .setzen(
            &e.st,
            &newsletter::installation::Aenderung {
                mcp_http: Some(true),
                ..Default::default()
            },
            PUBLIC,
            None,
            Utc::now(),
        )
        .await
        .unwrap();
    assert_eq!(
        e.mcp(None, ping.clone()).await.status,
        StatusCode::UNAUTHORIZED
    );
    e.installation
        .setzen(
            &e.st,
            &newsletter::installation::Aenderung {
                mcp_http: Some(false),
                ..Default::default()
            },
            PUBLIC,
            None,
            Utc::now(),
        )
        .await
        .unwrap();
    assert_eq!(e.mcp(None, ping).await.status, StatusCode::NOT_FOUND);
}

/// Die Drossel der Registrierung zählt IPv6 je /64: wechselnde Adressen aus demselben Netz helfen nicht.
#[tokio::test]
async fn registrierung_wird_je_ipv6_netz_gedrosselt() {
    let e = env_mit(true).await;
    let mut letzte = StatusCode::CREATED;
    for i in 0..25u16 {
        let peer = SocketAddr::from((
            std::net::Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, i + 1),
            40000,
        ));
        letzte = e
            .send_von(
                peer,
                "POST",
                "/oauth/register",
                &[("content-type", "application/json")],
                &json!({"client_name": "Claude", "redirect_uris": [REDIRECT]}).to_string(),
            )
            .await
            .status;
    }
    assert_eq!(letzte, StatusCode::TOO_MANY_REQUESTS);
}

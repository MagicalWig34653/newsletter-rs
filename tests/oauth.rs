//! Remote MCP under /mcp with OAuth (modelled on thermoctl): metadata, clients registering themselves,
//! login by passkey (virtual authenticator `passkey::testgeraet`) with consent, code exchange with PKCE,
//! refresh rotation and the check at the endpoint.
//! Against a real MariaDB (TEST_DATABASE_URL), mails in memory.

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
    /// Virtual devices of the users, by address.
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

    /// Creates a user with a passkey on a virtual device and gives them their own group with
    /// exactly these rights.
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

    /// The device's answer for `email` to fresh options of the login page (like `passkey.js`).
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

    /// Login by passkey and consent in the form; returns the answer (on success 303 to the client).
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

    /// Complete flow up to the token pair.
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
    // Notifications: 202 without content.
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
    // The test mail goes to the test address; only whoever reads the mail sees the release code.
    let r = e
        .aufruf(&access, "test_mail_senden", json!({"id": id}))
        .await;
    assert_ne!(r.json()["result"]["isError"], true, "{}", r.body);
    let sent = e.mail.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "pruefung@example.test");
    assert!(!r.body.contains("Code:"), "{}", r.body);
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
    // Refresh token invalid after 30 days.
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
            "deletion_periods".to_string(),
            "domains".to_string(),
            "draft_read".to_string(),
            "draft_versions".to_string(),
            "form_template".to_string(),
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
            "reader_messages".to_string(),
            "roles".to_string(),
            "saved_views_list".to_string(),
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
    // Only the read right in the group: the full request is cut down to that right.
    let (_, t) = e
        .tokens(
            "nurlesen@example.test",
            &["assistent.lesen"],
            Some("assistent.lesen assistent.versenden"),
        )
        .await;
    assert_eq!(t["scope"], "assistent.lesen");
    // Without any right for the assistant no consent.
    e.benutzer("ohne@example.test", &["kontakte.lesen"]).await;
    let client = e.register().await;
    let r = e.zustimmen(&client, "ohne@example.test", None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    assert!(r.body.contains("keine Berechtigung"), "{}", r.body);
    // Unknown scope: error back to the client.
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

/// Under https the session cookie carries the same attributes when set and when deleted, including `Secure`.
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

/// Both login ways name a lockout with the same sentence with its end (German time, rounded up to the full
/// minute), with password and passkey, for the address as for the account.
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

    // Address: 5 failed attempts, 15 minutes.
    vor(Duration::seconds(30));
    for _ in 0..5 {
        assistent(&falsch).await;
    }
    beide_nennen("Zu viele Versuche. Die Anmeldung ist bis 11:16 Uhr gesperrt.").await;

    // Account: 50 failed attempts in 24 hours, 60 minutes; stay below the threshold of the address meanwhile.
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
    // With „no-referrer“ browsers send `Origin: null` for form POSTs; the origin check
    // on submit would then need an exception. „same-origin“ gives nothing away to the outside either.
    assert_eq!(r.header("referrer-policy"), "same-origin");
    let csp = r.header("content-security-policy");
    assert!(csp.contains("frame-ancestors 'none'"));
    assert!(!csp.contains("unsafe-inline"), "{csp}");
    // After submitting, the server redirects to the client; browsers check this target against
    // form-action too. Allowed is exactly the origin of this request's redirect address.
    assert!(
        csp.contains("form-action 'self' https://claude.example.test;"),
        "{csp}"
    );
    // The newsletter icon in the tab (card 385C011C), from our own address and without a foreign source.
    for erwartet in [
        r#"<link rel="icon" type="image/png" sizes="16x16" href="/admin/icon/favicon-16.png">"#,
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/admin/icon/favicon-32.png">"#,
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/admin/icon/apple-touch-icon.png">"#,
    ] {
        assert!(r.body.contains(erwartet), "fehlt: {erwartet}");
    }
    assert!(r.body.contains("Claude"), "Name des Clients fehlt");
    assert!(r.body.contains("claude.example.test"), "Ziel fehlt");
    // Passkey or e-mail and password; the script comes as its own file.
    assert!(r.body.contains("Mit Passkey anmelden"));
    assert!(r.body.contains("name=\"passkey\""));
    // Since card CE6D8F74 also with e-mail and password.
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
    // Styled like the administration's login (card, buttons, light and dark); own file because of CSP.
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
    assert!(stil.body.contains("--haupt: #cf4400"), "main button colour");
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
    // Error message as in the administration: same box with icon, same wording on abort.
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
    // Options only from our own origin.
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

    // Without, with a broken or with a foreign passkey: the same rejection.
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
    // The same answer twice: the challenge is consumed.
    let pk = e.passkey("p@example.test").await;
    assert_eq!(
        e.zustimmen_mit(&client, &pk, None).await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        e.zustimmen_mit(&client, &pk, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    // Declining sends access_denied back.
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
    // A foreign website must not submit the form.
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
    // Unknown client or foreign redirect address: error page, no redirect.
    for kaputt in [
        q.replace(&enc(&client), "unbekannt"),
        q.replace(&enc(REDIRECT), &enc("https://boese.example.test/cb")),
    ] {
        let r = e.get(&format!("/oauth/authorize?{kaputt}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{kaputt}");
        assert!(r.header("location").is_empty());
    }
    // Missing or wrong resource, missing PKCE: error back to the client.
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
    // Wrong verifier: rejected, and the code is consumed with it.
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
    // Expired code (5 minutes).
    let code = e.code(&client, "c@example.test", None).await;
    *e.now.lock().unwrap() += Duration::minutes(6);
    assert_eq!(
        e.tausch(&client, &code).await.json()["error"],
        "invalid_grant"
    );
    // A second exchange of the same code revokes the tokens created from it.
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
    // Unknown grant type.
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
    // The old refresh token once more: everything from this login is revoked.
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

/// A renewal that is already running when the access changes must not leave a fresh pair of tokens behind.
#[tokio::test]
async fn running_renewal_ends_with_the_disconnect() {
    let e = env().await;
    let (client, t) = e.tokens("w@example.test", ALLE, None).await;
    // The change of the password holds the row of the person from its first statement on.
    let mut change = e.st.pool().begin().await.unwrap();
    let id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE email = ? FOR UPDATE")
        .bind("w@example.test")
        .fetch_one(&mut *change)
        .await
        .unwrap();
    let old = tok(&t, "refresh_token");
    let (r, ()) = tokio::join!(e.refresh(&client, &old), async {
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        newsletter::anmeldung::assistenten_trennen(&mut change, id, chrono::Utc::now())
            .await
            .unwrap();
        change.commit().await.unwrap();
    });
    assert_eq!(r.json()["error"], "invalid_grant", "{}", r.body);
    let live: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM oauth_tokens WHERE user_id = ? AND revoked_at IS NULL",
    )
    .bind(id)
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(live, 0);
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
    // Unknown token: the same answer.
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
    // Local redirect addresses (Claude Code, desktop) may be http.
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
    // No SSE stream: GET 405.
    let r = e.send("GET", "/mcp", &[("authorization", &auth)], "").await;
    assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED);
    // Foreign origin (DNS rebinding): 403.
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
    // Broken JSON: parse error as in JSON-RPC.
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
    // Larger drafts (HTML) fit through.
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
    // Switch on in the administration: the same process answers at once (without login: 401, no longer 404).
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

/// The registration throttle counts IPv6 per /64: changing addresses from the same network do not help.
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

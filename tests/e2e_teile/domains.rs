//! Domain cards on „Domains & Website“ (card 3E4351D2) against the running program and MariaDB, with a fake name
//! service and invented domains: every entry to copy, found / missing / wrong / not checked per entry, adding,
//! refusing to remove a used domain, the daily check, and the same for the assistant.

use super::senders::{dkim_check, fake_net, raw_mail};
use super::*;

const SPF: &str = "v=spf1 ip4:127.0.0.1 ~all";

struct World {
    app: App,
    table: fake_net::Table,
    dns: String,
    chef: Verwalter,
}

/// The program with a name service that knows nothing yet; `localhost` as its own address, so that the entry for
/// links is a CNAME.
async fn world(extra: &[(&str, &str)]) -> World {
    let table = fake_net::Table::default();
    let dns = fake_net::dns_from(table.clone()).await.to_string();
    let mut env: Vec<(&str, &str)> = vec![("NEWSLETTER_DNS_SERVER", &dns)];
    env.extend_from_slice(extra);
    let app = start_lokal(&env).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    World {
        app,
        table,
        dns,
        chef,
    }
}

impl World {
    fn publish(&self, key: &str, value: &str) {
        self.table
            .lock()
            .unwrap()
            .insert(key.into(), vec![value.into()]);
    }

    fn unpublish(&self, key: &str) {
        self.table.lock().unwrap().remove(key);
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        self.app.v_post(&self.chef, path, body).await
    }

    /// The card of `name` as the page loads it.
    async fn card(&self, name: &str) -> Value {
        let (s, r) = self.app.v_get(&self.chef, "domains").await;
        assert_eq!(s, 200, "{r}");
        r["domains"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["name"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no card {name}: {r}"))
    }

    async fn check(&self, name: &str) -> Value {
        let (s, r) = self.post("domains/check", json!({"domain": name})).await;
        assert_eq!(s, 200, "{r}");
        r["domain"].clone()
    }

    fn mcp(&self) -> Mcp {
        self.app.mcp(&[("NEWSLETTER_DNS_SERVER", &self.dns)])
    }
}

fn entry<'a>(card: &'a Value, id: &str) -> &'a Value {
    card["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("no entry {id}: {card}"))
}

/// The same data with every time as an instant: the page writes German time, the assistant UTC.
fn instants(v: Value) -> Value {
    match v {
        Value::String(s) => chrono::DateTime::parse_from_rfc3339(&s)
            .map_or(Value::String(s), |t| json!(t.timestamp_millis())),
        Value::Array(a) => a.into_iter().map(instants).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, instants(v))).collect(),
        v => v,
    }
}

fn state(card: &Value, id: &str) -> String {
    entry(card, id)["state"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_adding_a_domain_shows_the_entries_and_each_state() {
    let w = world(&[]).await;
    let domain = "beispielpraxis.example.test";
    let (s, r) = w
        .post(
            "domains",
            json!({"domain": "https://Beispielpraxis.example.test/", "purposes": ["sender"]}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    let card = r["domain"].clone();
    assert_eq!(card["name"], domain, "{card}");
    for (id, kind, name) in [
        ("spf", "TXT", domain.to_string()),
        ("dmarc", "TXT", format!("_dmarc.{domain}")),
    ] {
        let e = entry(&card, id);
        assert_eq!(e["type"], kind, "{card}");
        assert_eq!(e["host"], name, "{card}");
        assert!(e["value"].as_str().is_some_and(|v| !v.is_empty()), "{card}");
        assert_eq!(e["state"], "missing", "{card}");
    }
    assert_eq!(state(&card, "mx"), "missing");
    assert_eq!(card["state"], "missing", "{card}");
    // No sender yet: the newsletter makes the key when one is added, the provider cannot name it.
    assert_eq!(entry(&card, "dkim")["needs_sender"], true, "{card}");
    assert!(
        entry(&card, "dkim")["message"]
            .as_str()
            .unwrap()
            .contains("sobald ein Absender"),
        "{card}"
    );

    // The entries are set at the provider: the next check finds them; a different value is called wrong.
    w.publish(&format!("TXT {domain}"), SPF);
    w.publish(&format!("TXT _dmarc.{domain}"), "v=DMARC1; p=none");
    w.publish(&format!("MX {domain}"), "10 mail.example.test");
    w.publish(
        &format!("TXT default._domainkey.{domain}"),
        "v=DKIM1; k=rsa; p=MIIBIjANBg",
    );
    let card = w.check(domain).await;
    for id in ["spf", "dkim", "dmarc", "mx"] {
        assert_eq!(state(&card, id), "found", "{id}: {card}");
    }
    assert_eq!(card["state"], "ok", "{card}");
    assert!(card["checked_at"].as_str().is_some(), "{card}");
    // The provider's key was found: the card names where, so that the entry can be told apart.
    assert_eq!(
        entry(&card, "dkim")["host"],
        format!("default._domainkey.{domain}"),
        "{card}"
    );
    // The page loads the stored result, without asking again.
    assert_eq!(state(&w.card(domain).await, "spf"), "found");

    w.publish(&format!("TXT {domain}"), "v=spf1 -all");
    let card = w.check(domain).await;
    assert_eq!(state(&card, "spf"), "wrong", "{card}");
    assert_eq!(entry(&card, "spf")["found"][0], "v=spf1 -all", "{card}");
    assert_eq!(card["state"], "missing", "{card}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_a_signing_sender_names_its_own_key_and_a_foreign_one_is_wrong() {
    let w = world(&[]).await;
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, server) = w
        .post(
            "mail-servers",
            json!({"bezeichnung": "Postausgang", "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{server}");
    let (s, sender) = w
        .post(
            "senders",
            json!({"name": "Beispielpraxis", "address": "post@signiert.example.test",
                "mail_server": server["id"], "dkim_mode": "own"}),
        )
        .await;
    assert_eq!(s, 200, "{sender}");
    let id = sender["id"].as_u64().unwrap();
    let (s, r) = w.post("senders/assignment", json!({"sender": id})).await;
    assert_eq!(s, 200, "{r}");

    // The domain is there by itself because a sender uses it.
    let domain = "signiert.example.test";
    let card = w.card(domain).await;
    assert_eq!(card["state"], "unchecked", "{card}");
    assert_eq!(card["checked_at"], Value::Null, "{card}");

    let key = format!("TXT nl{id}._domainkey.{domain}");
    w.publish(&key, "v=DKIM1; k=rsa; p=MIIBIjANBg");
    let card = w.check(domain).await;
    assert_eq!(state(&card, "dkim"), "wrong", "{card}");
    let value = entry(&card, "dkim")["value"].as_str().unwrap().to_string();
    assert!(value.starts_with("v=DKIM1; k=rsa; p=MII"), "{value}");
    w.publish(&key, &value);
    assert_eq!(state(&w.check(domain).await, "dkim"), "found");

    // One check: the page „Absender“ knows the same result.
    let (s, r) = w.app.v_get(&w.chef, &format!("senders/{id}")).await;
    assert_eq!(s, 200, "{r}");
    assert!(r["status"]["checked_at"].as_str().is_some(), "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_a_name_service_that_fails_or_invents_answers_is_never_ok() {
    let w = world(&[]).await;
    let domain = "stumm.example.test";
    w.publish(&format!("TXT {domain}"), SPF);
    w.publish(&format!("TXT _dmarc.{domain}"), "v=DMARC1; p=none");
    w.publish("DOWN", "");
    let (s, r) = w
        .post("domains", json!({"domain": domain, "purposes": ["sender"]}))
        .await;
    assert_eq!(s, 200, "{r}");
    let card = r["domain"].clone();
    for e in card["entries"].as_array().unwrap() {
        assert_eq!(e["state"], "unchecked", "{card}");
    }
    assert_eq!(card["state"], "unchecked", "{card}");
    assert_eq!(card["succeeded_at"], Value::Null, "{card}");
    // Without knowing what is there, no value is offered that could replace an existing entry.
    for id in ["spf", "dmarc", "mx"] {
        assert_eq!(entry(&card, id)["value"], Value::Null, "{id}: {card}");
    }

    w.unpublish("DOWN");
    let good = w.check(domain).await;
    assert_eq!(state(&good, "spf"), "found", "{good}");

    // Unreachable again: not checked, never found, never missing; the last result is named as the earlier one.
    w.publish("DOWN", "");
    let card = w.check(domain).await;
    assert_eq!(card["state"], "unchecked", "{card}");
    assert_eq!(state(&card, "spf"), "unchecked", "{card}");
    assert_eq!(entry(&card, "spf")["last_state"], "found", "{card}");
    assert_eq!(card["succeeded_at"], good["checked_at"], "{card}");
    assert_eq!(state(&w.card(domain).await, "spf"), "unchecked");

    // The counter-check: a name service that answers for names that cannot exist proves nothing.
    w.unpublish("DOWN");
    w.publish("LIE", "192.0.2.1");
    let card = w.check(domain).await;
    for e in card["entries"].as_array().unwrap() {
        assert_eq!(e["state"], "unchecked", "{card}");
    }
}

/// The whole way, for two sender domains (card E91A311F): add the domain, see what is missing, set the entries at
/// the provider, send — signed with `d=` and the key of exactly that domain.
#[tokio::test(flavor = "multi_thread")]
async fn dm_each_sender_domain_is_signed_with_its_own_key() {
    let w = world(&[]).await;
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, server) = w
        .post(
            "mail-servers",
            json!({"bezeichnung": "Postausgang", "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{server}");

    let mut records: Vec<String> = Vec::new();
    for domain in ["erste.example.test", "zweite.example.test"] {
        let (s, r) = w
            .post("domains", json!({"domain": domain, "purposes": ["sender"]}))
            .await;
        assert_eq!(s, 200, "{r}");
        assert_eq!(state(&r["domain"], "spf"), "missing", "{r}");
        assert_eq!(state(&r["domain"], "dmarc"), "missing", "{r}");

        let (s, sender) = w
            .post(
                "senders",
                json!({"name": "Beispielpraxis", "address": format!("post@{domain}"),
                    "mail_server": server["id"], "dkim_mode": "own"}),
            )
            .await;
        assert_eq!(s, 200, "{sender}");
        let id = sender["id"].as_u64().unwrap();
        let (s, r) = w.post("senders/assignment", json!({"sender": id})).await;
        assert_eq!(s, 200, "{r}");

        // The card names the key of this domain; it is missing until it is entered at the provider.
        let card = w.check(domain).await;
        let dkim = entry(&card, "dkim");
        assert_eq!(dkim["state"], "missing", "{card}");
        assert_eq!(
            dkim["host"],
            format!("nl{id}._domainkey.{domain}"),
            "{card}"
        );
        let record = dkim["value"].as_str().unwrap().to_string();
        w.publish(&format!("TXT nl{id}._domainkey.{domain}"), &record);
        assert_eq!(state(&w.check(domain).await, "dkim"), "found");

        let welcome = w.app.subscribe(&unique("signed")).await;
        let raw = raw_mail(&w.app, &welcome).await;
        let text = String::from_utf8_lossy(&raw)
            .replace("\r\n\t", " ")
            .replace("\r\n ", " ");
        let signature = text
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("dkim-signature:"))
            .unwrap_or_else(|| panic!("no DKIM-Signature: {text}"));
        assert!(signature.contains(&format!("d={domain}")), "{signature}");
        assert!(signature.contains(&format!("s=nl{id}")), "{signature}");
        dkim_check::verify(&raw, &record)
            .await
            .unwrap_or_else(|e| panic!("{e}\n{text}"));
        for other in &records {
            assert_ne!(other, &record, "both domains use the same key");
            assert!(dkim_check::verify(&raw, other).await.is_err(), "{text}");
        }
        records.push(record);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_the_address_in_mails_needs_a_cname_to_the_system() {
    let w = world(&[]).await;
    let domain = "news.beispielpraxis.example.test";
    let (s, r) = w
        .post("domains", json!({"domain": domain, "purposes": ["links"]}))
        .await;
    assert_eq!(s, 200, "{r}");
    let e = entry(&r["domain"], "cname");
    assert_eq!(e["type"], "CNAME", "{r}");
    assert_eq!(e["host"], domain, "{r}");
    assert_eq!(e["value"], "localhost", "{r}");
    assert_eq!(e["state"], "missing", "{r}");

    w.publish(&format!("CNAME {domain}"), "anderswo.example.test");
    let card = w.check(domain).await;
    assert_eq!(state(&card, "cname"), "wrong", "{card}");
    assert_eq!(entry(&card, "cname")["found"][0], "anderswo.example.test");

    w.publish(&format!("CNAME {domain}"), "localhost");
    let card = w.check(domain).await;
    assert_eq!(state(&card, "cname"), "found", "{card}");
    assert_eq!(card["state"], "ok", "{card}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_a_used_domain_cannot_be_removed_and_a_wrong_entry_is_refused() {
    let w = world(&[]).await;
    let domain = "beispielpraxis.example.test";
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, server) = w
        .post(
            "mail-servers",
            json!({"bezeichnung": "Postausgang", "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{server}");
    let (s, sender) = w
        .post(
            "senders",
            json!({"name": "Beispielpraxis", "address": format!("post@{domain}"),
                "mail_server": server["id"], "dkim_mode": "provider"}),
        )
        .await;
    assert_eq!(s, 200, "{sender}");
    let (s, r) = w
        .post("senders/assignment", json!({"sender": sender["id"]}))
        .await;
    assert_eq!(s, 200, "{r}");

    let card = w.card(domain).await;
    assert_eq!(card["removable"], false, "{card}");
    assert!(
        card["uses"][0]
            .as_str()
            .unwrap()
            .contains(&format!("post@{domain}")),
        "{card}"
    );
    let (s, r) = w.post("domains/remove", json!({"domain": domain})).await;
    assert_eq!(s, 422, "{r}");
    assert!(r["fehler"].as_str().unwrap().contains("Absender"), "{r}");
    assert_eq!(w.card(domain).await["removable"], false);

    // An unused one goes; only here, nothing at the provider.
    let (s, r) = w
        .post(
            "domains",
            json!({"domain": "neu.example.test", "purposes": ["website"]}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["domain"]["removable"], true, "{r}");
    let (s, again) = w
        .post(
            "domains",
            json!({"domain": "NEU.example.test.", "purposes": ["sender"]}),
        )
        .await;
    assert_eq!(s, 422, "{again}");
    assert_eq!(again["feld"], "domain", "{again}");
    let (s, r) = w
        .post("domains/remove", json!({"domain": "neu.example.test"}))
        .await;
    assert_eq!(s, 200, "{r}");
    let (_, list) = w.app.v_get(&w.chef, "domains").await;
    assert!(!list.to_string().contains("neu.example.test"), "{list}");
    let (s, r) = w
        .post("domains/remove", json!({"domain": "neu.example.test"}))
        .await;
    assert_eq!(s, 404, "{r}");

    for (name, purposes) in [
        ("", json!(["sender"])),
        ("ohne-punkt", json!(["sender"])),
        ("127.0.0.1", json!(["sender"])),
        ("a b.example.test", json!(["sender"])),
        ("example.test", json!(["links"])),
        ("gut.example.test", json!([])),
        ("gut.example.test", json!(["sonstiges"])),
    ] {
        let (s, r) = w
            .post("domains", json!({"domain": name, "purposes": purposes}))
            .await;
        assert_eq!(s, 422, "{name} {purposes}: {r}");
    }

    // Without the right for mail servers there are no domain cards and nothing to change.
    newsletter::benutzer::create_role(
        &w.app.store,
        "Lesende",
        "",
        &["versand.lesen"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let reader = w.app.verwalter(&["Lesende"]).await;
    let (s, r) = w.app.v_get(&reader, "domains").await;
    assert_eq!(s, 403, "{r}");
    let (s, r) = w
        .app
        .v_post(
            &reader,
            "domains",
            json!({"domain": "x.example.test", "purposes": ["sender"]}),
        )
        .await;
    assert_eq!(s, 403, "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_the_assistant_does_the_same_as_the_page() {
    let w = world(&[]).await;
    let mut mcp = w.mcp();
    let domain = "assistent.example.test";
    let (err, text, data) = mcp.werkzeug(
        "domain_add",
        json!({"domain": domain, "purposes": ["sender"]}),
    );
    assert!(!err, "{text}");
    assert!(text.contains("_dmarc.assistent.example.test"), "{text}");
    assert!(text.contains("fehlt"), "{text}");
    // Without a sender there is no key yet, so nothing that could be confirmed.
    assert!(
        text.contains("folgt später") && !text.contains("nicht bestätigt"),
        "{text}"
    );
    assert_eq!(state(&data["domain"], "dmarc"), "missing", "{data}");
    // The page shows exactly that card.
    assert_eq!(
        instants(w.card(domain).await),
        instants(data["domain"].clone())
    );

    w.publish(&format!("TXT _dmarc.{domain}"), "v=DMARC1; p=none");
    let (err, text, data) = mcp.werkzeug("domain_check", json!({"domain": domain}));
    assert!(!err, "{text}");
    assert_eq!(state(&data["domain"], "dmarc"), "found", "{data}");
    w.publish("DOWN", "");
    let (err, text, data) = mcp.werkzeug("domain_check", json!({"domain": domain}));
    assert!(!err, "{text}");
    assert!(text.contains("nicht geprüft"), "{text}");
    assert_eq!(data["domain"]["state"], "unchecked", "{data}");

    let (err, text, data) = mcp.werkzeug("domains", json!({}));
    assert!(!err && text.contains(domain), "{text}");
    let (_, page) = w.app.v_get(&w.chef, "domains").await;
    assert_eq!(
        instants(data["domains"].clone()),
        instants(page["domains"].clone())
    );

    // The same refusal for a used domain: the sender of the installation.
    let used = data["domains"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["removable"] == false)
        .unwrap_or_else(|| panic!("no used domain: {data}"))["name"]
        .as_str()
        .unwrap()
        .to_string();
    let (err, text, _) = mcp.werkzeug("domain_remove", json!({"domain": used}));
    assert!(err && text.contains("Absender"), "{text}");
    let (err, text, _) = mcp.werkzeug("domain_remove", json!({"domain": domain}));
    assert!(!err, "{text}");
    let (_, page) = w.app.v_get(&w.chef, "domains").await;
    assert!(!page.to_string().contains(domain), "{page}");

    // Another newsletter has its own list.
    let (err, text, _) = mcp.werkzeug("newsletter_create", json!({"name": "Beispielverein"}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "domain_add",
        json!({"domain": "verein.example.test", "purposes": ["website"], "newsletter": "Beispielverein"}),
    );
    assert!(!err, "{text}");
    let (_, page) = w.app.v_get(&w.chef, "domains").await;
    assert!(!page.to_string().contains("verein.example.test"), "{page}");
    let (s, r) = w
        .post("domains/remove", json!({"domain": "verein.example.test"}))
        .await;
    assert_eq!(s, 404, "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn dm_the_system_checks_every_day_and_warns_in_the_overview() {
    let w = world(&[("NEWSLETTER_DOMAIN_POLL_MS", "200")]).await;
    let domain = "taeglich.example.test";
    let (s, r) = w
        .post("domains", json!({"domain": domain, "purposes": ["links"]}))
        .await;
    assert_eq!(s, 200, "{r}");
    w.publish(&format!("CNAME {domain}"), "localhost");
    // Checked just now: nothing is asked again.
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(state(&w.card(domain).await, "cname"), "missing");
    sqlx::query("UPDATE domains SET checked_at = checked_at - INTERVAL 25 HOUR")
        .execute(w.app.store.pool())
        .await
        .unwrap();
    for _ in 0..100 {
        if state(&w.card(domain).await, "cname") == "found" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state(&w.card(domain).await, "cname"), "found");

    // A used domain with a missing entry is a warning in the overview, an unused one is not.
    w.unpublish(&format!("CNAME {domain}"));
    w.check(domain).await;
    w.check("example.test").await;
    let (_, o) = w.app.v_get(&w.chef, "overview").await;
    let warnings = o["warnungen"].to_string();
    assert!(warnings.contains("Domain example.test "), "{o}");
    assert!(!warnings.contains(domain), "{o}");
}

/// Two senders of one domain sign with a key each: the card is the only list of DNS entries, so it names both.
#[tokio::test]
async fn dm_the_card_names_the_key_of_every_sender_of_the_domain() {
    let w = world(&[]).await;
    let (s, server) = w
        .post(
            "mail-servers",
            json!({"bezeichnung": "Postausgang", "host": "203.0.113.7", "port": 587, "tls": "required"}),
        )
        .await;
    assert_eq!(s, 200, "{server}");
    let domain = "beispielpraxis.example.test";
    let mut ids = Vec::new();
    for local in ["news", "termine"] {
        let (s, sender) = w
            .post(
                "senders",
                json!({"name": "Beispielpraxis", "address": format!("{local}@{domain}"),
                    "mail_server": server["id"], "dkim_mode": "own"}),
            )
            .await;
        assert_eq!(s, 200, "{sender}");
        ids.push(sender["id"].as_u64().unwrap());
    }
    let (s, r) = w
        .post("senders/assignment", json!({"sender": ids[0]}))
        .await;
    assert_eq!(s, 200, "{r}");

    let card = w.check(domain).await;
    let hosts: Vec<&str> = card["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["host"].as_str())
        .collect();
    for id in ids {
        let host = format!("nl{id}._domainkey.{domain}");
        assert!(hosts.contains(&host.as_str()), "{host}: {card}");
    }
}

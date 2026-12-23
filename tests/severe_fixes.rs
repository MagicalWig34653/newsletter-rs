//! Regressions for the severe findings fixed in 0.26.3, against a real MariaDB.

use chrono::{DateTime, TimeZone, Utc};
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{Mailserver, test_eingabe};
use newsletter::proxy::TrustedProxies;
use newsletter::schluessel::test_schluessel;
use newsletter::senders::{DkimMode, Input};
use newsletter::store::{Store, testdb};
use newsletter::versand::Settings;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const PUBLIC: &str = "http://news.example.test";

/// Records, per mail, the From address and the domain it would be signed for.
#[derive(Default)]
struct Probe {
    sent: Mutex<Vec<(String, Option<String>)>>,
}

#[async_trait::async_trait]
impl Mailer for Probe {
    async fn send(&self, ms: &Mailserver, _mail: Mail) -> Result<(), SendError> {
        self.sent.lock().unwrap().push((
            ms.absender_adresse.clone(),
            ms.dkim.as_ref().map(|d| d.domain.clone()),
        ));
        Ok(())
    }
}

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

fn settings() -> Settings {
    Settings {
        max_attempts: 4,
        public_url: PUBLIC.into(),
    }
}

async fn server(st: &Store, port: u16) -> u64 {
    let mut e = test_eingabe("Praxis", "127.0.0.1", port, "");
    e.absender_name = String::new();
    st.mailserver_anlegen(&e, &test_schluessel(), t0())
        .await
        .unwrap()
}

fn input(name: &str, address: &str, server: u64, mode: DkimMode) -> Input {
    Input {
        name: name.into(),
        address: address.into(),
        mail_server: server,
        dkim_mode: mode,
        ..Default::default()
    }
}

async fn sender(st: &Store, i: &Input) -> u64 {
    st.sender_create(i, &test_schluessel(), t0()).await.unwrap()
}

fn assistant(st: &Store) -> newsletter::mcp::Server {
    newsletter::mcp::Server {
        store: st.clone(),
        mailer: Arc::new(Probe::default()),
        settings: settings(),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: test_schluessel(),
    }
}

async fn call(st: &Store, user: Option<u64>, tool: &str, arguments: Value) -> (bool, String) {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let r = assistant(st)
        .handle_fuer(&request.to_string(), user)
        .await
        .unwrap();
    (
        r["result"]["isError"] == true,
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

/// The assistant changes only what it was told to: key, reply-to and signature way of the sender stay.
#[tokio::test]
async fn the_assistant_renaming_a_sender_keeps_key_reply_to_and_dkim_mode() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    let mut i = input("A", "post@a.example.test", m, DkimMode::Own);
    i.reply_to = "antwort@a.example.test".into();
    let a = sender(&st, &i).await;
    let before = st.sender(a).await.unwrap();

    for arguments in [
        json!({"id": a, "name": "Neuer Name", "address": "post@a.example.test", "mail_server": m}),
        json!({"id": a, "name": "Neuer Name"}),
    ] {
        let (failed, text) = call(&st, None, "sender_save", arguments).await;
        assert!(!failed, "{text}");
        let after = st.sender(a).await.unwrap();
        assert_eq!(after.name, "Neuer Name");
        assert_eq!(after.address, "post@a.example.test");
        assert_eq!(after.reply_to, "antwort@a.example.test");
        assert_eq!(after.mail_server_id, m);
        assert_eq!(after.dkim_mode, DkimMode::Own);
        assert_eq!(after.dkim_public_key, before.dkim_public_key);
    }
}

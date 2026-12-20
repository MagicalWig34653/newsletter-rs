//! Der Aufbau der Anwendung für die HTTP-Tests, an einer Stelle: ein neues Feld in `Options` steht nur hier.
//! Abweichungen setzt der Test per `Options { feld, ..options(…) }`.

// Jede Testdatei nutzt nur einen Teil davon.
#![allow(dead_code)]

use chrono::Utc;
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{MANDANT, Mailserver, test_eingabe};
use newsletter::passkey::Rp;
use newsletter::schluessel::test_schluessel;
use newsletter::store::{self, Store};
use newsletter::versand::Settings;
use newsletter::web::Options;
use std::sync::{Arc, Mutex};

/// Mails im Speicher; auf Wunsch langsam oder kaputt.
#[derive(Default)]
pub struct MemMailer {
    pub sent: Mutex<Vec<Mail>>,
    pub fail: Mutex<bool>,
    /// Address whose mails fail for good.
    pub refused: Mutex<String>,
    /// Antwortzeit des Mailservers in Millisekunden.
    pub delay_ms: Mutex<u64>,
}

impl MemMailer {
    #[allow(dead_code)]
    pub fn refuse(&self, address: &str) {
        *self.refused.lock().unwrap() = address.into();
    }
}

#[async_trait::async_trait]
impl Mailer for MemMailer {
    async fn send(&self, _ms: &Mailserver, mail: Mail) -> Result<(), SendError> {
        let delay = *self.delay_ms.lock().unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        if *self.fail.lock().unwrap() {
            return Err(SendError::Temporary("SMTP weg".into()));
        }
        if *self.refused.lock().unwrap() == mail.to {
            return Err(SendError::Permanent("550 unknown recipient".into()));
        }
        self.sent.lock().unwrap().push(mail);
        Ok(())
    }
}

/// Frische Test-Datenbank mit dem Mailserver des ersten Kunden.
pub async fn datenbank(absender: &str) -> Store {
    let st = store::testdb::fresh().await;
    st.mailserver_anlegen(
        MANDANT,
        &test_eingabe("Praxis", "127.0.0.1", 1025, absender),
        &test_schluessel(),
        Utc::now(),
    )
    .await
    .unwrap();
    st
}

/// Passkey-Gegenstelle zur öffentlichen Adresse des Tests.
pub fn rp(origin: &str) -> Rp {
    Rp {
        id: "news.example.test".into(),
        origin: origin.into(),
        name: "Beispielpraxis Newsletter".into(),
    }
}

pub fn settings(public_url: &str) -> Settings {
    Settings {
        max_attempts: 3,
        public_url: public_url.into(),
    }
}

/// Grundaufbau: großzügige Grenzen, echte Uhr, Assistent ohne eigene Adressen, ohne Passkey und Turnstile.
pub fn options(
    st: &Store,
    mail: Arc<dyn Mailer>,
    public_url: &str,
    installation: Arc<Installation>,
) -> Options {
    Options {
        store: st.clone(),
        mailer: mail.clone(),
        public_url: public_url.into(),
        schluessel: test_schluessel(),
        installation: installation.clone(),
        signup_limit: 1000,
        mail_limit_per_hour: 1000,
        clock: Arc::new(Utc::now),
        mcp: newsletter::mcp::Server::fuer_test(
            st.clone(),
            mail,
            settings(public_url),
            installation,
        ),
        versand: settings(public_url),
        passkey: None,
        turnstile_url: String::new(),
    }
}

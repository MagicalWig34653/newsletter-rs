//! Das Ziel eines Mailservers wird beim Versand geprüft und die geprüfte Adresse für die Verbindung benutzt
//! (kein zweites Auflösen: DNS-Rebinding). Ohne Datenbank, mit einer Attrappe als SMTP-Server und einem
//! Auflöser, der frei erfundene Antworten gibt.

use chrono::NaiveDateTime;
use newsletter::config::SmtpTls;
use newsletter::encryption::EncryptionKey;
use newsletter::installation::Installation;
use newsletter::mailer::{Aufloeser, Mail, Mailer, SendError, SmtpMailer};
use newsletter::mailserver::Mailserver;
use newsletter::proxy::TrustedProxies;
use newsletter::versand::Limits;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SCHLUESSEL: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

/// Minimaler SMTP-Server ohne TLS; hält die Zeilen fest, die Clients schicken.
async fn smtp_attrappe() -> (u16, Arc<Mutex<Vec<String>>>) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let log2 = log.clone();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            let log = log2.clone();
            log.lock().unwrap().push("VERBINDUNG".into());
            tokio::spawn(async move {
                let (r, mut w) = s.into_split();
                let mut r = BufReader::new(r).lines();
                let _ = w.write_all(b"220 test ESMTP\r\n").await;
                let mut daten = false;
                while let Ok(Some(line)) = r.next_line().await {
                    log.lock().unwrap().push(line.clone());
                    if daten {
                        if line == "." {
                            daten = false;
                            let _ = w.write_all(b"250 angenommen\r\n").await;
                        }
                        continue;
                    }
                    let cmd = line.to_ascii_uppercase();
                    let antwort: &[u8] = if cmd.starts_with("EHLO") {
                        b"250-test\r\n250 OK\r\n"
                    } else if cmd.starts_with("DATA") {
                        daten = true;
                        b"354 los\r\n"
                    } else if cmd.starts_with("QUIT") {
                        let _ = w.write_all(b"221 tschuess\r\n").await;
                        return;
                    } else {
                        b"250 ok\r\n"
                    };
                    if w.write_all(antwort).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, log)
}

fn mailserver(host: &str, port: u16) -> Mailserver {
    Mailserver {
        bounce_username: None,
        id: 1,
        mandant_id: 1,
        bezeichnung: "Prüfung".into(),
        host: host.into(),
        port,
        tls: SmtpTls::None,
        benutzer: String::new(),
        passwort: None,
        absender_name: "Beispielpraxis".into(),
        absender_adresse: "newsletter@example.test".into(),
        antwort_an: String::new(),
        grenzen: Limits {
            per_minute: 0,
            per_hour: 0,
            per_day: 0,
        },
        used_here: true,
        default_for_all: true,
        updated_at: NaiveDateTime::default(),
        dkim: None,
    }
}

fn mail() -> Mail {
    Mail {
        to: "leser@example.test".into(),
        subject: "Prüfung".into(),
        body: "Guten Tag".into(),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

fn mailer(intern_erlaubt: bool, aufloeser: Aufloeser) -> SmtpMailer {
    let i = Installation::neu(false, vec![], TrustedProxies::default());
    i.interne_ziele_erlauben(intern_erlaubt);
    SmtpMailer::new(EncryptionKey::from_text(SCHLUESSEL).unwrap(), i).mit_aufloeser(aufloeser)
}

/// Der Name wird einmal aufgelöst; die Verbindung geht an genau diese Adresse (der Name selbst ist im
/// System-DNS nicht auflösbar, ein zweites Auflösen durch die Verbindung würde scheitern).
#[tokio::test]
async fn verbindung_geht_an_die_einmal_aufgeloeste_adresse() {
    let (port, log) = smtp_attrappe().await;
    let aufrufe = Arc::new(AtomicUsize::new(0));
    let zaehler = aufrufe.clone();
    let m = mailer(
        true,
        Arc::new(move |_, _| {
            zaehler.fetch_add(1, Ordering::SeqCst);
            vec!["127.0.0.1".parse::<IpAddr>().unwrap()]
        }),
    );
    m.send(&mailserver("relay.example.test", port), mail())
        .await
        .expect("Mail geht an die aufgelöste Adresse");
    assert_eq!(aufrufe.load(Ordering::SeqCst), 1, "genau einmal aufgelöst");
    assert!(
        log.lock().unwrap().iter().any(|z| z.starts_with("RCPT")),
        "{:?}",
        log.lock().unwrap()
    );
}

/// Ohne Freigabe geht nichts an interne Ziele: weder an eine Adresse noch an einen Namen, der dorthin zeigt.
/// Die Sperre ist ein Warten (kein Fehlversuch), damit der Versand nach der Freigabe von selbst weiterläuft.
#[tokio::test]
async fn versand_lehnt_interne_ziele_ohne_freigabe_ab() {
    let (port, log) = smtp_attrappe().await;
    let m = mailer(
        false,
        Arc::new(|_, _| vec!["127.0.0.1".parse::<IpAddr>().unwrap()]),
    );
    for host in ["relay.example.test", "127.0.0.1"] {
        let e = m
            .send(&mailserver(host, port), mail())
            .await
            .expect_err("gesperrt");
        let SendError::Wartet(t) = e else {
            panic!("Warten erwartet: {e:?}");
        };
        assert!(t.contains("privaten Netz"), "{host}: {t}");
        assert!(t.contains("„Server“"), "{host}: der Weg fehlt: {t}");
        assert!(t.contains("„Prüfung“"), "{host}: der Mailserver fehlt: {t}");
    }
    assert!(log.lock().unwrap().is_empty(), "es gab eine Verbindung");
}

/// Ein fehlendes Passwort ist ebenfalls ein Warten: nach dem Eintragen läuft der Versand weiter.
#[tokio::test]
async fn fehlendes_passwort_laesst_den_versand_warten() {
    let (port, log) = smtp_attrappe().await;
    let m = mailer(
        false,
        Arc::new(|_, _| vec!["192.0.2.25".parse::<IpAddr>().unwrap()]),
    );
    let mut ms = mailserver("relay.example.test", port);
    ms.benutzer = "versand".into();
    let e = m.send(&ms, mail()).await.expect_err("Passwort fehlt");
    let SendError::Wartet(t) = e else {
        panic!("Warten erwartet: {e:?}");
    };
    assert!(t.contains("Passwort") && t.contains("„Mailserver“"), "{t}");
    // Dieselbe Meldung erscheint in Test-Mails: kein Versprechen, dass ein Versand weiterläuft.
    assert!(!t.contains("Versand") && !t.contains("von selbst"), "{t}");
    assert!(log.lock().unwrap().is_empty(), "es gab eine Verbindung");
}

/// DNS-Rebinding: Der Name zeigt bei der Prüfung auf eine öffentliche Adresse und bei einer zweiten Auflösung
/// auf den eigenen Rechner. Die Verbindung darf nicht neu auflösen.
#[tokio::test]
async fn zweite_aufloesung_wuerde_nach_innen_zeigen() {
    let (port, log) = smtp_attrappe().await;
    let aufrufe = Arc::new(AtomicUsize::new(0));
    let zaehler = aufrufe.clone();
    let m = mailer(
        false,
        Arc::new(move |_, _| {
            let ip = if zaehler.fetch_add(1, Ordering::SeqCst) == 0 {
                "192.0.2.25" // Dokumentationsnetz: öffentlich, aber nicht erreichbar
            } else {
                "127.0.0.1"
            };
            vec![ip.parse::<IpAddr>().unwrap()]
        }),
    );
    // Die Verbindung zur öffentlichen Adresse bleibt hängen oder scheitert; sie darf nie bei der Attrappe landen.
    let _ = tokio::time::timeout(
        Duration::from_secs(2),
        m.send(&mailserver("rebinding.example.test", port), mail()),
    )
    .await;
    assert_eq!(
        aufrufe.load(Ordering::SeqCst),
        1,
        "es wurde zweimal aufgelöst"
    );
    assert!(
        log.lock().unwrap().is_empty(),
        "Verbindung zur inneren Adresse: {:?}",
        log.lock().unwrap()
    );
}

/// Antwortet der Postausgang unverständlich, ist unklar, ob die Mail raus ist: endgültig, nicht wiederholen.
#[tokio::test]
async fn unverstaendliche_antwort_ist_endgueltig() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let Ok((s, _)) = l.accept().await else { return };
        let (r, mut w) = s.into_split();
        let mut r = BufReader::new(r).lines();
        let _ = w.write_all(b"220 test ESMTP\r\n").await;
        let mut daten = false;
        while let Ok(Some(line)) = r.next_line().await {
            let cmd = line.to_ascii_uppercase();
            let antwort: &[u8] = if daten {
                if line != "." {
                    continue;
                }
                b"x9z unsinn\r\n"
            } else if cmd.starts_with("EHLO") {
                b"250-test\r\n250 OK\r\n"
            } else if cmd.starts_with("DATA") {
                daten = true;
                b"354 los\r\n"
            } else {
                b"250 ok\r\n"
            };
            if w.write_all(antwort).await.is_err() {
                return;
            }
            if antwort.starts_with(b"x9z") {
                return; // Verbindung bricht mitten in der Antwort ab
            }
        }
    });
    let m = mailer(
        true,
        Arc::new(|_, _| vec!["127.0.0.1".parse::<IpAddr>().unwrap()]),
    );
    let e = tokio::time::timeout(
        Duration::from_secs(30),
        m.send(&mailserver("mail.example.test", port), mail()),
    )
    .await
    .expect("Zeitlimit")
    .unwrap_err();
    assert!(matches!(e, SendError::Permanent(_)), "{e:?}");
}

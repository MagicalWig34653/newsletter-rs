//! Installation switches (MCP over HTTP, photo sources, trusted proxies) live in the database and apply
//! immediately, without a restart. Real MariaDB (`TEST_DATABASE_URL`).

use chrono::{TimeZone, Utc};
use newsletter::installation::{Aenderung, Installation};
use newsletter::proxy::TrustedProxies;
use newsletter::store::testdb;
use std::net::IpAddr;

fn jetzt() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap()
}

#[tokio::test]
async fn switches_apply_immediately_and_survive_a_restart() {
    let st = testdb::fresh().await;
    let i = Installation::laden(&st).await.unwrap();
    assert!(!i.mcp_http());
    let first = Aenderung {
        mcp_http: Some(true),
        foto_quellen: Some("https://chat.example.test".into()),
        proxys: Some("10.0.0.0/8, 203.0.113.7".into()),
        ..Default::default()
    };
    i.setzen(&st, &first, "https://news.example.test", None, jetzt())
        .await
        .unwrap();
    assert!(i.mcp_http());
    assert_eq!(i.foto_quellen(), vec!["https://chat.example.test"]);
    assert!(
        i.proxys()
            .contains("203.0.113.7".parse::<IpAddr>().unwrap())
    );
    assert_eq!(i.proxys_zusatz_text(), "10.0.0.0/8, 203.0.113.7");
    let reloaded = Installation::laden(&st).await.unwrap();
    assert!(reloaded.mcp_http());
    assert_eq!(reloaded.proxys_zusatz_text(), "10.0.0.0/8, 203.0.113.7");
    // Change in the administration: takes effect on the running object, without restart, and survives it.
    let a = Aenderung {
        mcp_http: Some(false),
        foto_quellen: Some("https://chat.example.test, https://zweiter.example.test".into()),
        proxys: Some(String::new()),
        ..Default::default()
    };
    i.setzen(&st, &a, "https://news.example.test", None, jetzt())
        .await
        .unwrap();
    assert!(!i.mcp_http());
    assert_eq!(i.foto_quellen().len(), 2);
    assert!(
        !i.proxys()
            .contains("203.0.113.7".parse::<IpAddr>().unwrap())
    );
    let neu = Installation::laden(&st).await.unwrap();
    assert!(!neu.mcp_http());
    assert_eq!(neu.foto_quellen().len(), 2);
}

#[tokio::test]
async fn schalter_pruefen_eingaben() {
    let st = testdb::fresh().await;
    let i = Installation::laden(&st).await.unwrap();
    let an = Aenderung {
        mcp_http: Some(true),
        ..Aenderung::default()
    };
    // Public access goes through tokens and passwords: only with https (except locally) and without a path.
    let e = i
        .setzen(&st, &an, "http://news.example.test", None, jetzt())
        .await
        .unwrap_err();
    assert!(e.contains("https"), "{e}");
    assert!(!i.mcp_http());
    let e = i
        .setzen(
            &st,
            &an,
            "https://news.example.test/unterordner",
            None,
            jetzt(),
        )
        .await
        .unwrap_err();
    assert!(e.contains("Pfad"), "{e}");
    i.setzen(&st, &an, "https://news.example.test", None, jetzt())
        .await
        .unwrap();
    assert!(i.mcp_http());
    for schlecht in [
        Aenderung {
            foto_quellen: Some("kein-link".into()),
            ..Aenderung::default()
        },
        Aenderung {
            proxys: Some("kein-netz".into()),
            ..Aenderung::default()
        },
    ] {
        assert!(
            i.setzen(&st, &schlecht, "https://news.example.test", None, jetzt())
                .await
                .is_err()
        );
    }
}

#[test]
fn proxy_netz_wird_automatisch_erkannt() {
    let p = TrustedProxies::automatic(TrustedProxies::default());
    for privat in [
        "127.0.0.1",
        "10.0.3.4",
        "172.18.0.2",
        "192.168.1.5",
        "::1",
        "fd00::5",
    ] {
        assert!(p.contains(privat.parse().unwrap()), "{privat}");
    }
    for oeffentlich in ["8.8.8.8", "203.0.113.7", "2001:db8::1"] {
        assert!(!p.contains(oeffentlich.parse().unwrap()), "{oeffentlich}");
    }
    // From a private network X-Forwarded-For counts, directly from the internet it does not.
    let leser = p.client_ip("172.18.0.2".parse().unwrap(), ["198.51.100.9"]);
    assert_eq!(leser.to_string(), "198.51.100.9");
    let direkt = p.client_ip("203.0.113.7".parse().unwrap(), ["198.51.100.9"]);
    assert_eq!(direkt.to_string(), "203.0.113.7");
}

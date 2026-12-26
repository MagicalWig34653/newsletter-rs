//! The shipped program (`cargo build --release` in the Dockerfile, without features) contains neither
//! test helpers nor paths that only tests use. Needs neither database nor network.

const TOR: &str = r#"#[cfg(any(test, feature = "testhilfen"))]"#;

#[test]
fn testhilfen_haengen_am_feature() {
    for (datei, kopf) in [
        (include_str!("../src/store.rs"), "pub mod testdb {"),
        (include_str!("../src/passkey.rs"), "pub mod testgeraet {"),
        (include_str!("../src/encryption.rs"), "pub fn test_key("),
        (
            include_str!("../src/versand.rs"),
            "pub async fn approve_campaign(",
        ),
        (include_str!("../src/mailserver.rs"), "pub fn test_eingabe("),
        (include_str!("../src/mcp.rs"), "pub fn fuer_test("),
        (include_str!("../src/mailer.rs"), "pub fn mit_aufloeser("),
        (
            include_str!("../src/mailer.rs"),
            "pub fn with_send_timeout(",
        ),
    ] {
        let vor = datei
            .split_once(kopf)
            .unwrap_or_else(|| panic!("{kopf} fehlt"))
            .0;
        // The attributes and comments right before the head: up to the last empty line.
        let block = vor.rsplit("\n\n").next().unwrap();
        assert!(block.contains(TOR), "{kopf} steht ohne {TOR}");
    }
    // Only a test called it; it now uses `gruppe_setzen`.
    assert!(
        !include_str!("../src/benutzer.rs").contains("fn gruppe_rechte_setzen"),
        "gruppe_rechte_setzen ist gelöscht"
    );
    let dockerfile = include_str!("../Dockerfile");
    assert!(
        !dockerfile.contains("testhilfen") && !dockerfile.contains("--features"),
        "das Abbild baut ohne Features"
    );
}

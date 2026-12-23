//! Das ausgelieferte Programm (`cargo build --release` im Dockerfile, ohne Features) enthält weder
//! Testhilfen noch Wege, die nur Tests nutzen. Braucht weder Datenbank noch Netz.

const TOR: &str = r#"#[cfg(any(test, feature = "testhilfen"))]"#;

#[test]
fn testhilfen_haengen_am_feature() {
    for (datei, kopf) in [
        (include_str!("../src/store.rs"), "pub mod testdb {"),
        (include_str!("../src/passkey.rs"), "pub mod testgeraet {"),
        (
            include_str!("../src/schluessel.rs"),
            "pub fn test_schluessel(",
        ),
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
        // Die Attribute und Kommentare direkt vor dem Kopf: bis zur letzten Leerzeile.
        let block = vor.rsplit("\n\n").next().unwrap();
        assert!(block.contains(TOR), "{kopf} steht ohne {TOR}");
    }
    // Nur ein Test rief sie auf; er nimmt jetzt `gruppe_setzen`.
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

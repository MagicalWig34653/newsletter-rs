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
    ] {
        let vor = datei
            .split_once(kopf)
            .unwrap_or_else(|| panic!("{kopf} fehlt"))
            .0;
        // Die Attribute und Kommentare direkt vor dem Kopf: bis zur letzten Leerzeile.
        let block = vor.rsplit("\n\n").next().unwrap();
        assert!(block.contains(TOR), "{kopf} steht ohne {TOR}");
    }
    let dockerfile = include_str!("../Dockerfile");
    assert!(
        !dockerfile.contains("testhilfen") && !dockerfile.contains("--features"),
        "das Abbild baut ohne Features"
    );
}

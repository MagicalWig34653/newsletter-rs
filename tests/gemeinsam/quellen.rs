//! Die Quelldateien des Programms für die Tests, die den Quelltext lesen (Rechte-Regel, Deploy-Abgleich).

/// Alle `.rs` unter `src/`, auch in Unterordnern.
pub fn alle_quellen() -> Vec<String> {
    let wurzel = format!("{}/src", env!("CARGO_MANIFEST_DIR"));
    let mut offen = vec![std::path::PathBuf::from(&wurzel)];
    let mut d = vec![];
    while let Some(ordner) = offen.pop() {
        for e in std::fs::read_dir(ordner).unwrap() {
            let pfad = e.unwrap().path();
            if pfad.is_dir() {
                offen.push(pfad);
            } else if pfad.extension().is_some_and(|x| x == "rs") {
                let rel = pfad.strip_prefix(&wurzel).unwrap();
                d.push(rel.to_str().unwrap().to_string());
            }
        }
    }
    d.sort();
    assert!(d.iter().any(|n| n == "verwaltung/zugang.rs"), "{d:?}");
    d
}

pub fn quelle(datei: &str) -> String {
    std::fs::read_to_string(format!("{}/src/{datei}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Testmodule durch Leerzeilen ersetzt (die Zeilennummern bleiben). Alles dahinter wird weiter geprüft.
pub fn ohne_testmodule(text: &str) -> String {
    let (mut drin, mut attribut) = (false, false);
    let zeilen: Vec<&str> = text
        .lines()
        .map(|z| {
            if drin {
                drin = z != "}";
                return "";
            }
            if z == "#[cfg(test)]" {
                attribut = true;
                return "";
            }
            if std::mem::take(&mut attribut) && z.starts_with("mod ") && z.ends_with('{') {
                drin = true;
                return "";
            }
            z
        })
        .collect();
    zeilen.join("\n")
}

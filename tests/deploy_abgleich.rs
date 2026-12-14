//! Abgleich zwischen Programm, Compose-Beispiel, Swarm-Stack, `.env.example` und README:
//! Jede Einstellung, die das Programm liest, kommt in beiden Stacks an und steht in der Vorlage;
//! jede Variable der Stacks ist im README erklärt. So bleibt kein Weg hinter dem Code zurück.

use std::collections::BTreeSet;
use std::fs;

fn lies(pfad: &str) -> String {
    fs::read_to_string(format!("{}/{pfad}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{pfad}: {e}"))
}

fn ist_name(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
}

/// Alle Namen mit einem der Präfixe (großgeschrieben, Ziffern, Unterstrich) im Text.
fn namen(text: &str, praefixe: &[&str]) -> BTreeSet<String> {
    let mut aus = BTreeSet::new();
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let wortanfang = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == '_');
        if wortanfang && b[i].is_ascii_uppercase() {
            let ende = (i..b.len()).find(|&j| !ist_name(b[j])).unwrap_or(b.len());
            let w: String = b[i..ende].iter().collect();
            if praefixe.iter().any(|p| w.starts_with(p)) {
                aus.insert(w.trim_end_matches('_').to_string());
            }
            i = ende;
        } else {
            i += 1;
        }
    }
    aus
}

const PRAEFIXE: &[&str] = &[
    "NEWSLETTER_",
    "SMTP_",
    "DATABASE_URL",
    "MARIADB_",
    "MAILPIT_",
];

/// Einstellungen, die das Programm im Betrieb liest (Quelltext ohne Testmodule).
fn aus_dem_code() -> BTreeSet<String> {
    let mut alle = BTreeSet::new();
    for eintrag in fs::read_dir(format!("{}/src", env!("CARGO_MANIFEST_DIR"))).unwrap() {
        let pfad = eintrag.unwrap().path();
        if pfad.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&pfad).unwrap();
            let betrieb = text.split("#[cfg(test)]").next().unwrap();
            // nur Zeichenketten-Literale: "NEWSLETTER_X"
            for teil in betrieb.split('"').skip(1).step_by(2) {
                if PRAEFIXE.iter().any(|p| teil.starts_with(p)) && teil.chars().all(ist_name) {
                    alle.insert(teil.to_string());
                }
            }
        }
    }
    alle
}

fn fehlen(soll: &BTreeSet<String>, ist: &BTreeSet<String>, ausnahmen: &[&str]) -> Vec<String> {
    soll.iter()
        .filter(|n| !ist.contains(*n) && !ausnahmen.contains(&n.as_str()))
        .cloned()
        .collect()
}

// Nur beim Bau gesetzt bzw. entfernt: kein Laufzeitwert des Einsatzes.
/// Namen, die in den Stacks durchgereicht werden, aber nicht in die Vorlage gehören.
const UEBERNAHME_UND_FESTE_WERTE: &[&str] = &[
    // Übernahme beim ersten Start nach dem Update (danach gilt die Verwaltung)
    "NEWSLETTER_ACCENT_COLOR",
    "NEWSLETTER_CONSENT_VERSION",
    "NEWSLETTER_TOPIC",
    "NEWSLETTER_SIGNUP_HEADING",
    "NEWSLETTER_SIGNUP_INTRO",
    "NEWSLETTER_SIGNUP_BUTTON",
    "NEWSLETTER_TRUSTED_PROXIES",
    "NEWSLETTER_REPORT_TO",
    "NEWSLETTER_MCP_TEST_ADDRESSES",
    "NEWSLETTER_FOTO_QUELLEN",
    "NEWSLETTER_MCP_HTTP",
    "NEWSLETTER_MCP_IMPORT_DIR",
    "NEWSLETTER_SENDER_NAME",
    "SMTP_HOST",
    "SMTP_PORT",
    "SMTP_TLS",
    "SMTP_USER",
    "SMTP_PASS",
    "SMTP_FROM",
    "NEWSLETTER_SEND_PER_MINUTE",
    "NEWSLETTER_SEND_PER_HOUR",
    "NEWSLETTER_SEND_PER_DAY",
    "NEWSLETTER_WEBSITE_KEY",
    "NEWSLETTER_TURNSTILE_SECRET",
    "NEWSLETTER_ENCRYPTION_KEY_OLD",
    // feste Werte, nur für Sonderfälle überschreibbar
    "NEWSLETTER_PLATFORM",
    "MARIADB_DATABASE",
    "MARIADB_USER",
    "RUST_LOG",
    "MAILPIT_UI_PORT",
];

/// Dazu die Testhaken des E2E-Baus: im ausgelieferten Programm wirkungslos, deshalb in keinem Stack.
const NICHT_FUER_DEN_EINSATZ: &[&str] = &[
    "NEWSLETTER_REVISION",
    "NEWSLETTER_TRUST_PROXY",
    "NEWSLETTER_SEND_MAX_ATTEMPTS",
    "NEWSLETTER_SEND_POLL_MS",
    "NEWSLETTER_TURNSTILE_VERIFY_URL",
    "NEWSLETTER_MAILSERVER_INTERN",
];

#[test]
fn compose_reicht_jede_einstellung_des_programms_durch() {
    let code = aus_dem_code();
    let compose = namen(&lies("deploy/compose/compose.yaml"), PRAEFIXE);
    let mut ausnahmen = NICHT_FUER_DEN_EINSATZ.to_vec();
    // Compose migriert beim Start (Standard), Geheimnisse stehen in der URL bzw. in SMTP_PASS
    ausnahmen.extend([
        "NEWSLETTER_MIGRATE_ON_START",
        "DATABASE_URL_FILE",
        "SMTP_PASS_FILE",
        "NEWSLETTER_ENCRYPTION_KEY_FILE",
        "NEWSLETTER_ENCRYPTION_KEY_OLD_FILE",
        "NEWSLETTER_WEBSITE_KEY_FILE",
        "NEWSLETTER_TURNSTILE_SECRET_FILE",
    ]);
    let fehlt = fehlen(&code, &compose, &ausnahmen);
    assert!(
        fehlt.is_empty(),
        "deploy/compose/compose.yaml reicht nicht durch: {fehlt:?}"
    );
}

#[test]
fn swarm_stack_reicht_jede_einstellung_des_programms_durch() {
    let code = aus_dem_code();
    // Der Zusatz für den Schlüsselwechsel gehört zum Stack, solange das alte Secret da ist (update.sh).
    let mut stack = namen(&lies("deploy/swarm/stack.yaml"), PRAEFIXE);
    stack.extend(namen(
        &lies("deploy/swarm/stack.schluessel-alt.yaml"),
        PRAEFIXE,
    ));
    let mut ausnahmen = NICHT_FUER_DEN_EINSATZ.to_vec();
    // Im Swarm kommen die Geheimnisse als Datei (Secret). Das alte Postausgangs-Passwort bindet der Stack nicht
    // mehr ein: es wird nach der Übernahme einmal unter „Mailserver“ eingetragen (Konzept Mandanten, Abschnitt 4).
    ausnahmen.extend([
        "DATABASE_URL",
        "NEWSLETTER_ENCRYPTION_KEY",
        "NEWSLETTER_ENCRYPTION_KEY_OLD",
        "SMTP_PASS",
        "SMTP_PASS_FILE",
        "NEWSLETTER_WEBSITE_KEY",
        "NEWSLETTER_TURNSTILE_SECRET",
    ]);
    let fehlt = fehlen(&code, &stack, &ausnahmen);
    assert!(
        fehlt.is_empty(),
        "deploy/swarm/stack.yaml reicht nicht durch: {fehlt:?}"
    );
}

#[test]
fn env_vorlage_nennt_jede_einstellung_der_stacks() {
    let vorlage = namen(&lies(".env.example"), PRAEFIXE);
    // Die Vorlage nennt nur, was vor dem Start feststehen muss (Konzept Mehrfach-Newsletter 8.2). Die Stacks reichen
    // außerdem durch: Übernahmequellen für das Update (Inhalte, Adressen, Schalter, alter Postausgang) und feste
    // Werte, die nur für Sonderfälle überschreibbar sind.
    let nicht_in_der_vorlage: &[&str] = UEBERNAHME_UND_FESTE_WERTE;
    let mut verlangt = namen(&lies("deploy/compose/compose.yaml"), PRAEFIXE);
    verlangt.extend(namen(&lies("deploy/swarm/stack.yaml"), PRAEFIXE));
    // feste Werte im Stack, Dateien der Secrets bzw. aus anderen Variablen zusammengesetzt
    let fehlt = fehlen(
        &verlangt,
        &vorlage,
        &[
            nicht_in_der_vorlage,
            &[
                "NEWSLETTER_LISTEN",
                "NEWSLETTER_MIGRATE_ON_START",
                "DATABASE_URL",
                "DATABASE_URL_FILE",
                "SMTP_PASS_FILE",
                "NEWSLETTER_ENCRYPTION_KEY_FILE",
                "NEWSLETTER_WEBSITE_KEY_FILE",
                "NEWSLETTER_TURNSTILE_SECRET_FILE",
            ],
        ]
        .concat(),
    );
    assert!(fehlt.is_empty(), ".env.example nennt nicht: {fehlt:?}");
}

#[test]
fn readme_erklaert_jede_variable_der_stacks() {
    let readme = namen(&lies("README.md"), PRAEFIXE);
    let mut verlangt = namen(&lies("deploy/compose/compose.yaml"), PRAEFIXE);
    verlangt.extend(namen(&lies("deploy/swarm/stack.yaml"), PRAEFIXE));
    verlangt.extend(namen(&lies(".env.example"), PRAEFIXE));
    // Vom Skript update.sh gesetzt bzw. nur dort genutzt: in der Deploy-Anleitung erklärt
    let fehlt = fehlen(
        &verlangt,
        &readme,
        &["NEWSLETTER_IMAGE_TAG_PREVIOUS", "NEWSLETTER_BACKUP_COMMAND"],
    );
    assert!(fehlt.is_empty(), "README erklärt nicht: {fehlt:?}");
}

/// update.sh liest `.env` mit `. "$ENV_FILE"` (Bash). Eine aus der Vorlage kopierte `.env` muss sich deshalb
/// fehlerfrei einlesen lassen; Werte mit Leerzeichen gehören in Anführungszeichen.
#[test]
fn env_vorlage_laesst_sich_wie_in_update_sh_einlesen() {
    let pfad = format!("{}/.env.example", env!("CARGO_MANIFEST_DIR"));
    let aus = std::process::Command::new("bash")
        .args([
            "-c",
            r#"set -eu; set -a; . "$1"; set +a; printf '%s' "$NEWSLETTER_PUBLIC_URL""#,
            "bash",
            &pfad,
        ])
        .output()
        .expect("bash starten");
    let fehler = String::from_utf8_lossy(&aus.stderr);
    assert!(
        aus.status.success() && fehler.is_empty(),
        ".env.example lässt sich nicht einlesen: {fehler}"
    );
    assert_eq!(
        String::from_utf8_lossy(&aus.stdout),
        "https://newsletter.example.test"
    );
}

/// Inhalte (Farbe, Einwilligungsstand, Texte) reichen die Stacks nur leer durch: Ein Standardwert würde ab dem
/// zweiten Start bei jeder Installation die Warnung „steht noch in der Umgebung“ auslösen.
#[test]
fn stacks_reichen_inhalte_nur_leer_durch() {
    const INHALTE: &[&str] = &[
        "NEWSLETTER_ACCENT_COLOR",
        "NEWSLETTER_CONSENT_VERSION",
        "NEWSLETTER_TOPIC",
        "NEWSLETTER_SIGNUP_HEADING",
        "NEWSLETTER_SIGNUP_INTRO",
        "NEWSLETTER_SIGNUP_BUTTON",
        "NEWSLETTER_MCP_HTTP",
    ];
    for datei in ["deploy/compose/compose.yaml", "deploy/swarm/stack.yaml"] {
        let text = lies(datei);
        for k in INHALTE {
            let zeile = text
                .lines()
                .find(|z| z.trim_start().starts_with(&format!("{k}:")))
                .unwrap_or_else(|| panic!("{datei}: {k} fehlt"));
            assert!(
                zeile.trim_end().ends_with(&format!("${{{k}:-}}")),
                "{datei}: {k} muss leer durchgereicht werden: {zeile}"
            );
        }
    }
}

/// Interne Stellschrauben stehen fest im Stack; weder ein Eintrag in `.env` noch die Umgebung ändert sie.
#[test]
fn stacks_haben_interne_stellschrauben_fest() {
    const FEST: &[&str] = &[
        "NEWSLETTER_CPU_LIMIT",
        "NEWSLETTER_MEMORY_LIMIT",
        "RUST_LOG",
        "NEWSLETTER_SEND_MAX_ATTEMPTS",
        "NEWSLETTER_SEND_POLL_MS",
        "NEWSLETTER_TURNSTILE_VERIFY_URL",
        "NEWSLETTER_MAILSERVER_INTERN",
        "NEWSLETTER_IMAGE",
    ];
    for datei in ["deploy/compose/compose.yaml", "deploy/swarm/stack.yaml"] {
        let text = lies(datei);
        let code: String = text
            .lines()
            .filter(|z| !z.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        for k in FEST {
            assert!(
                !["}", ":", "-"]
                    .iter()
                    .any(|n| code.contains(&format!("${{{k}{n}")))
                    && !code.contains(&format!("{k}:")),
                "{datei}: {k} darf nicht aus der Umgebung kommen"
            );
        }
    }
    // Auch das Programm liest sie im Betrieb nicht aus der Umgebung (nur der Testhaken des E2E-Baus).
    let config = lies("src/config.rs");
    let betrieb = config.split("#[cfg(test)]").next().unwrap();
    assert!(
        betrieb.contains("cfg!(feature = \"e2e\")"),
        "Testhaken fehlt in src/config.rs"
    );
}

/// Der Branch `deploy` bekommt die Dateien einzeln aufgezählt: fehlt eine Stack-Datei, die update.sh einbindet,
/// scheitert das Ausrollen erst auf dem Server.
#[test]
fn deploy_branch_enthaelt_alle_stack_dateien() {
    let workflow = lies(".github/workflows/deploy-branch.yml");
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("deploy/swarm");
    for eintrag in std::fs::read_dir(ordner).unwrap() {
        let name = eintrag.unwrap().file_name().into_string().unwrap();
        if name.ends_with(".yaml") {
            assert!(
                workflow.contains(&format!("deploy/swarm/{name}")),
                "{name} fehlt in deploy-branch.yml"
            );
        }
    }
}

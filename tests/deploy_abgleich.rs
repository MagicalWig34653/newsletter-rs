//! Abgleich zwischen Programm, Compose-Beispiel, Swarm-Stack, `.env.example` und README, in beide Richtungen:
//! Was das Programm liest, kommt in beiden Stacks beim Programm an, und was die Stacks ihm geben, liest es auch.
//! Was die Stacks aus der Umgebung holen, steht in der Vorlage und im README, und was die Vorlage nennt, wird
//! gebraucht. Kommentare zählen nirgends; jede Ausnahme hat einen Grund, und eine unnötige Ausnahme ist ein Fehler.

#[path = "gemeinsam/quellen.rs"]
mod quellen;

use newsletter::config::GEHEIMNISSE;
use std::collections::BTreeSet;
use std::fs;

type Namen = BTreeSet<String>;
/// Ausnahmen gruppiert nach ihrem Grund.
type Ausnahmen = &'static [(&'static str, &'static [&'static str])];

fn lies(pfad: &str) -> String {
    fs::read_to_string(format!("{}/{pfad}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{pfad}: {e}"))
}

/// Text ohne Kommentare: ab `#` am Zeilenanfang oder nach Leerraum, außerhalb von Anführungszeichen.
fn ohne_kommentare(text: &str) -> String {
    text.lines()
        .map(|zeile| {
            let (mut zitat, mut davor) = (None, ' ');
            for (i, c) in zeile.char_indices() {
                match zitat {
                    Some(z) if c == z => zitat = None,
                    Some(_) => {}
                    None if c == '#' && davor.is_whitespace() => return zeile[..i].trim_end(),
                    None if c == '"' || c == '\'' => zitat = Some(c),
                    None => {}
                }
                davor = c;
            }
            zeile.trim_end()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn ist_name(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
}

fn ganz_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase()) && s.chars().all(ist_name)
}

/// Alle großgeschriebenen Namen im Text, die mit einem der Präfixe beginnen.
fn namen(text: &str, praefixe: &[&str]) -> Namen {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|w| w.trim_end_matches('_'))
        .filter(|w| ganz_name(w) && praefixe.iter().any(|p| w.starts_with(p)))
        .map(String::from)
        .collect()
}

/// So heißen die Einstellungen des Programms.
const PRAEFIXE: &[&str] = &[
    "NEWSLETTER_",
    "SMTP_",
    "DB_",
    "DATABASE_URL",
    "MARIADB_",
    "MAILPIT_",
];

/// Einstellungen, die im Quelltext als Zeichenkette stehen (ohne Kommentare und Testmodule, alle Dateien unter `src/`).
fn liest_das_programm() -> Namen {
    let mut alle = Namen::new();
    for datei in quellen::alle_quellen() {
        let text = quellen::ohne_testmodule(&quellen::quelle(&datei));
        for zeile in text.lines().filter(|z| !z.trim_start().starts_with("//")) {
            alle.extend(
                namen(zeile, PRAEFIXE)
                    .into_iter()
                    .filter(|n| zeile.contains(&format!("\"{n}\""))),
            );
        }
    }
    alle
}

/// Was beim Programm ankommen kann: jede Einstellung, jedes Geheimnis auch als `<NAME>_FILE`.
fn lesbar() -> Namen {
    let mut alle = liest_das_programm();
    alle.extend(GEHEIMNISSE.iter().map(|g| format!("{g}_FILE")));
    alle
}

const COMPOSE: &str = "deploy/compose/compose.yaml";

/// stack.yaml und alle Zusätze (update.sh bindet sie je nach Bestand ein, siehe [`jeder_zusatz_wird_eingebunden`]).
fn swarm_dateien() -> Vec<String> {
    let mut aus: Vec<String> = fs::read_dir(format!("{}/deploy/swarm", env!("CARGO_MANIFEST_DIR")))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".yaml"))
        .map(|n| format!("deploy/swarm/{n}"))
        .collect();
    aus.sort();
    aus
}

fn einrueckung(zeile: &str) -> usize {
    zeile.len() - zeile.trim_start().len()
}

/// Die Zeilen unter der ersten Zeile, auf die `kopf` passt, solange sie tiefer eingerückt sind.
fn darunter<'a>(zeilen: &[&'a str], kopf: impl Fn(&str) -> bool) -> Vec<&'a str> {
    let Some(i) = zeilen.iter().position(|z| kopf(z)) else {
        return vec![];
    };
    let tiefe = einrueckung(zeilen[i]);
    zeilen[i + 1..]
        .iter()
        .take_while(|z| z.is_empty() || einrueckung(z) > tiefe)
        .copied()
        .collect()
}

fn schluessel(zeilen: &[&str]) -> Namen {
    zeilen
        .iter()
        .filter_map(|z| z.trim().split_once(':'))
        .map(|(k, _)| k)
        .filter(|k| ganz_name(k))
        .map(String::from)
        .collect()
}

/// Namen, die der Dienst `dienst` als Umgebung bekommt: die Schlüssel unter `environment:` samt `<<: *anker`.
/// Eine Erwähnung im Kommentar, in einer Fehlermeldung oder bei einem anderen Dienst zählt damit nicht.
fn umgebung(pfad: &str, dienst: &str) -> Namen {
    let text = ohne_kommentare(&lies(pfad));
    let zeilen: Vec<&str> = text.lines().collect();
    let dienste = darunter(&zeilen, |z| z == "services:");
    let block = darunter(&dienste, |z| z == format!("  {dienst}:"));
    let env = darunter(&block, |z| z == "    environment:");
    let mut aus = schluessel(&env);
    for anker in env.iter().filter_map(|z| z.trim().strip_prefix("<<: *")) {
        let ziel = format!(": &{anker}");
        aus.extend(schluessel(&darunter(&zeilen, |z| z.ends_with(&ziel))));
    }
    aus
}

/// Variablen, die eine Datei aus der Umgebung holt (`${NAME…}`).
fn holt(pfad: &str) -> Namen {
    ohne_kommentare(&lies(pfad))
        .split("${")
        .skip(1)
        .map(|t| t.chars().take_while(|c| ist_name(*c)).collect::<String>())
        .filter(|n| !n.is_empty())
        .collect()
}

fn holen_die_stacks() -> Namen {
    let mut aus = holt(COMPOSE);
    for datei in swarm_dateien() {
        aus.extend(holt(&datei));
    }
    aus
}

/// Die Variablen der Vorlage: `NAME=…` und die auskommentierte Vorgabe `# NAME=…` (vor dem Start nicht nötig);
/// eine Erwähnung mitten in einem Kommentar zählt nicht.
fn vorlage() -> Namen {
    lies(".env.example")
        .lines()
        .map(|z| z.strip_prefix("# ").unwrap_or(z))
        .filter_map(|z| z.split_once('='))
        .map(|(k, _)| k.to_string())
        .filter(|k| ganz_name(k))
        .collect()
}

/// Jeder Name aus `soll` steht in `ist` oder ist mit Grund ausgenommen, und jede Ausnahme wird gebraucht.
#[track_caller]
fn abgleich(was: &str, soll: &Namen, ist: &Namen, ausnahmen: Ausnahmen) {
    let ausgenommen: Namen = ausnahmen
        .iter()
        .flat_map(|(grund, n)| {
            assert!(!grund.is_empty());
            n.iter().map(|n| n.to_string())
        })
        .collect();
    let fehlt: Vec<&String> = soll
        .difference(ist)
        .filter(|n| !ausgenommen.contains(*n))
        .collect();
    let unnoetig: Vec<&String> = ausgenommen
        .iter()
        .filter(|n| ist.contains(*n) || !soll.contains(*n))
        .collect();
    assert!(
        fehlt.is_empty() && unnoetig.is_empty(),
        "{was}: fehlt {fehlt:?}, unnötig ausgenommen {unnoetig:?}"
    );
}

const TESTHAKEN: (&str, &[&str]) = (
    "Testhaken des E2E-Baus: im ausgelieferten Programm wirkungslos",
    &[
        "NEWSLETTER_SEND_MAX_ATTEMPTS",
        "NEWSLETTER_SEND_POLL_MS",
        "NEWSLETTER_TURNSTILE_VERIFY_URL",
        "NEWSLETTER_MAILSERVER_INTERN",
        "NEWSLETTER_LINK_CHECK_LOCAL",
        "NEWSLETTER_DNS_SERVER",
        "NEWSLETTER_SMTP_TEST_ROOT",
    ],
);
const BAUWERT: (&str, &[&str]) = (
    "nur beim Bau des Abbilds gesetzt, kein Wert des Einsatzes",
    &["NEWSLETTER_REVISION"],
);
const ABGESCHAFFT: (&str, &[&str]) = (
    "abgeschafft: das Programm bricht mit einem Hinweis ab, wenn die Variable noch gesetzt ist",
    &["NEWSLETTER_TRUST_PROXY"],
);

/// Einstellungen ohne `<NAME>_FILE`-Varianten; ein als Datei übergebenes Geheimnis zählt als durchgereicht.
fn pruefe_durchgereicht(was: &str, env: &Namen, ausnahmen: Ausnahmen) {
    let mut soll = liest_das_programm();
    let mut ist = env.clone();
    for g in GEHEIMNISSE {
        soll.remove(&format!("{g}_FILE"));
        if env.contains(&format!("{g}_FILE")) {
            ist.insert(g.to_string());
        }
    }
    abgleich(was, &soll, &ist, ausnahmen);
}

#[test]
fn compose_reicht_jede_einstellung_bis_auf_begruendete_ausnahmen_durch() {
    pruefe_durchgereicht(
        "compose.yaml, Dienst app",
        &umgebung(COMPOSE, "app"),
        &[
            TESTHAKEN,
            BAUWERT,
            ABGESCHAFFT,
            (
                "Compose bringt eine eigene MariaDB mit und gibt dem Programm die ganze DATABASE_URL",
                &["DB_HOST", "DB_PORT", "DB_NAME", "DB_USER", "DB_PASSWORD"],
            ),
        ],
    );
}

#[test]
fn swarm_stack_reicht_jede_einstellung_bis_auf_begruendete_ausnahmen_durch() {
    let mut env = Namen::new();
    for datei in swarm_dateien() {
        env.extend(umgebung(&datei, "app"));
    }
    pruefe_durchgereicht(
        "Swarm-Stack samt Zusätzen, Dienst app",
        &env,
        &[TESTHAKEN, BAUWERT, ABGESCHAFFT],
    );
}

/// Gegenrichtung: kein Dienst des Programms bekommt eine Einstellung, die das Programm gar nicht (mehr) liest.
#[test]
fn die_stacks_geben_dem_programm_nur_was_es_liest() {
    let lesbar = lesbar();
    let mut dienste = vec![(COMPOSE.to_string(), "app")];
    for datei in swarm_dateien() {
        for dienst in ["app", "migrate", "app-bevorzugt"] {
            dienste.push((datei.clone(), dienst));
        }
    }
    let mut geprueft = 0;
    for (datei, dienst) in dienste {
        let env = umgebung(&datei, dienst);
        geprueft += env.len();
        abgleich(&format!("{datei}, Dienst {dienst}"), &env, &lesbar, &[]);
    }
    assert!(geprueft > 80, "Umgebung nicht erkannt: {geprueft}");
}

#[test]
fn env_vorlage_nennt_was_die_stacks_holen_bis_auf_begruendete_ausnahmen() {
    abgleich(
        ".env.example",
        &holen_die_stacks(),
        &vorlage(),
        &[
            (
                "trägt nur settings.sh --rotate ein, update.sh leert es nach dem Ausrollen",
                &["ENCRYPTION_KEY_OLD_SECRET"],
            ),
            (
                "Übernahme beim ersten Start nach dem Update, danach gilt die Verwaltung",
                &[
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
                ],
            ),
            (
                "feste Werte, nur für Sonderfälle überschreibbar",
                &[
                    "NEWSLETTER_PLATFORM",
                    "NEWSLETTER_MIGRATE_ON_START",
                    "COMPOSE_PROJECT_NAME",
                    "MARIADB_DATABASE",
                    "MARIADB_USER",
                    "MAILPIT_UI_PORT",
                ],
            ),
            (
                "Namen der Swarm-Secrets: legen setup.sh und settings.sh an und tragen update.sh bzw. sie ein",
                &[
                    "DB_PASSWORD_SECRET",
                    "ENCRYPTION_KEY_SECRET",
                    "WEBSITE_KEY_SECRET",
                    "TURNSTILE_SECRET_SECRET",
                    "DATABASE_URL_SECRET",
                ],
            ),
        ],
    );
}

/// Gegenrichtung: jede Variable der Vorlage holt ein Stack, oder ein Deploy-Skript liest sie.
#[test]
fn env_vorlage_nennt_nichts_was_niemand_liest() {
    let mut gebraucht = holen_die_stacks();
    for ordner in ["deploy/swarm", "deploy/compose"] {
        for e in fs::read_dir(format!("{}/{ordner}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let name = e.unwrap().file_name().into_string().unwrap();
            if name.ends_with(".sh") {
                gebraucht.extend(namen(
                    &ohne_kommentare(&lies(&format!("{ordner}/{name}"))),
                    &[""],
                ));
            }
        }
    }
    // The backup script lives outside those folders and reads its retention from .env.
    gebraucht.extend(namen(
        &ohne_kommentare(&lies("scripts/backup-db.sh")),
        &[""],
    ));
    abgleich(".env.example", &vorlage(), &gebraucht, &[]);
}

#[test]
fn readme_nennt_jede_variable_der_stacks_bis_auf_begruendete_ausnahmen() {
    let readme = lies("README.md");
    // HTML-Kommentare sieht niemand, sie erklären nichts.
    let sichtbar: String = readme
        .split("<!--")
        .enumerate()
        .map(|(i, t)| match i {
            0 => t,
            _ => t.split_once("-->").map_or("", |(_, rest)| rest),
        })
        .collect();
    let mut verlangt = holen_die_stacks();
    verlangt.extend(vorlage());
    verlangt.extend(umgebung(COMPOSE, "app"));
    for datei in swarm_dateien() {
        verlangt.extend(umgebung(&datei, "app"));
    }
    abgleich(
        "README.md",
        &verlangt,
        &namen(&sichtbar, &[""]),
        &[(
            "liest nur update.sh: in der Deploy-Anleitung erklärt",
            &["NEWSLETTER_BACKUP_COMMAND"],
        )],
    );
}

/// Gegenrichtung: das README beschreibt keine Einstellung, die weder das Programm noch ein Stack kennt.
#[test]
fn readme_nennt_keine_unbekannte_einstellung() {
    let mut bekannt = lesbar();
    bekannt.extend(holen_die_stacks());
    bekannt.extend(vorlage());
    abgleich(
        "README.md",
        &namen(&lies("README.md"), PRAEFIXE),
        &bekannt,
        &[(
            "read by update.sh only, not needed before the first start",
            &["NEWSLETTER_RELEASE_CHANNEL"],
        )],
    );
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
    for datei in [COMPOSE, "deploy/swarm/stack.yaml"] {
        let text = ohne_kommentare(&lies(datei));
        for k in INHALTE {
            let zeile = text
                .lines()
                .find(|z| z.trim_start().starts_with(&format!("{k}:")))
                .unwrap_or_else(|| panic!("{datei}: {k} fehlt"));
            assert!(
                zeile.ends_with(&format!("${{{k}:-}}")),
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
        "NEWSLETTER_LINK_CHECK_LOCAL",
        "NEWSLETTER_DNS_SERVER",
        "NEWSLETTER_SMTP_TEST_ROOT",
        "NEWSLETTER_IMAGE",
    ];
    for datei in swarm_dateien().into_iter().chain([COMPOSE.to_string()]) {
        let code = ohne_kommentare(&lies(&datei));
        let geholt = holt(&datei);
        for k in FEST {
            assert!(
                !geholt.contains(*k) && !code.contains(&format!("{k}:")),
                "{datei}: {k} darf nicht aus der Umgebung kommen"
            );
        }
    }
    // Auch das Programm liest sie im Betrieb nicht aus der Umgebung (nur der Testhaken des E2E-Baus).
    assert!(
        quellen::ohne_testmodule(&quellen::quelle("config.rs")).contains("cfg!(feature = \"e2e\")"),
        "Testhaken fehlt in src/config.rs"
    );
}

/// Ein Zusatz, den update.sh nicht einbindet, käme nie an: die Prüfungen oben dürften ihn dann nicht mitzählen.
#[test]
fn jeder_zusatz_wird_eingebunden() {
    // update.sh bindet die Zusätze über scripts/swarm-deploy.sh (stack_dateien) und placement.sh ein
    let skripte: String = [
        "deploy/swarm/update.sh",
        "deploy/swarm/lib.sh",
        "deploy/swarm/placement.sh",
        "scripts/swarm-deploy.sh",
    ]
    .iter()
    .map(|d| ohne_kommentare(&lies(d)))
    .collect();
    for datei in swarm_dateien() {
        let name = datei.rsplit('/').next().unwrap();
        assert!(skripte.contains(name), "update.sh bindet {name} nicht ein");
    }
}

/// Der Branch `deploy` bekommt die Dateien einzeln aufgezählt (deploy/branch/export.sh): fehlt eine Stack-Datei, die update.sh einbindet,
/// scheitert das Ausrollen erst auf dem Server.
#[test]
fn deploy_branch_enthaelt_alle_stack_dateien() {
    assert!(
        ohne_kommentare(&lies(".github/workflows/deploy-branch.yml"))
            .contains("deploy/branch/export.sh ../deploy"),
        "deploy-branch.yml überträgt nicht mit deploy/branch/export.sh"
    );
    let export = ohne_kommentare(&lies("deploy/branch/export.sh"));
    // nur die Kopierbefehle (samt Fortsetzungszeilen) zählen
    let kopiert: String = export
        .replace("\\\n", " ")
        .lines()
        .filter(|z| z.trim_start().starts_with("cp "))
        .collect::<Vec<_>>()
        .join(" ");
    let kopiert: Vec<&str> = kopiert.split_whitespace().collect();
    for datei in swarm_dateien() {
        assert!(
            kopiert.contains(&datei.as_str()),
            "{datei} fehlt in deploy/branch/export.sh"
        );
    }
}

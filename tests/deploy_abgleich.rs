//! Comparison between program, Compose example, Swarm stack, `.env.example` and manual (docs/HANDBUCH.md), in both directions:
//! what the program reads reaches it in both stacks, and what the stacks give it, it also reads.
//! What the stacks take from the environment is in the template and the manual, and what the template names is
//! needed. Comments count nowhere; every exception has a reason, and an unnecessary exception is an error.

#[path = "gemeinsam/quellen.rs"]
mod quellen;

use newsletter::config::GEHEIMNISSE;
use std::collections::BTreeSet;
use std::fs;

type Namen = BTreeSet<String>;
/// Exceptions grouped by their reason.
type Ausnahmen = &'static [(&'static str, &'static [&'static str])];

fn lies(pfad: &str) -> String {
    fs::read_to_string(format!("{}/{pfad}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{pfad}: {e}"))
}

/// Text without comments: from `#` at the start of a line or after whitespace, outside quotes.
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

/// All upper-case names in the text that start with one of the prefixes.
fn namen(text: &str, praefixe: &[&str]) -> Namen {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|w| w.trim_end_matches('_'))
        .filter(|w| ganz_name(w) && praefixe.iter().any(|p| w.starts_with(p)))
        .map(String::from)
        .collect()
}

/// This is what the program's settings are called.
const PRAEFIXE: &[&str] = &[
    "NEWSLETTER_",
    "SMTP_",
    "DB_",
    "DATABASE_URL",
    "MARIADB_",
    "MAILPIT_",
];

/// Settings that stand as string literals in the source (without comments and test modules, all files under `src/`).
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

/// What can reach the program: every setting, every secret also as `<NAME>_FILE`.
fn lesbar() -> Namen {
    let mut alle = liest_das_programm();
    alle.extend(GEHEIMNISSE.iter().map(|g| format!("{g}_FILE")));
    alle
}

const COMPOSE: &str = "deploy/compose/compose.yaml";

/// stack.yaml and all additions (update.sh includes them depending on what exists, see
/// [`jeder_zusatz_wird_eingebunden`]).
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

/// The lines below the first line that `kopf` matches, as long as they are indented deeper.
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

/// Names the service `dienst` gets as environment: the keys under `environment:` including `<<: *anker`.
/// So a mention in a comment, in an error message or at another service does not count.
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

/// Variables a file takes from the environment (`${NAME…}`).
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

/// The template's variables: `NAME=…` and the commented-out default `# NAME=…` (not needed before the start);
/// a mention in the middle of a comment does not count.
fn vorlage() -> Namen {
    lies(".env.example")
        .lines()
        .map(|z| z.strip_prefix("# ").unwrap_or(z))
        .filter_map(|z| z.split_once('='))
        .map(|(k, _)| k.to_string())
        .filter(|k| ganz_name(k))
        .collect()
}

/// Every name in `soll` is in `ist` or is exempt with a reason, and every exception is needed.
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
        "NEWSLETTER_BOUNCE_POLL_MS",
        "NEWSLETTER_DOMAIN_POLL_MS",
        "NEWSLETTER_TURNSTILE_VERIFY_URL",
        "NEWSLETTER_MAILSERVER_INTERN",
        "NEWSLETTER_LINK_CHECK_LOCAL",
        "NEWSLETTER_DNS_SERVER",
        "NEWSLETTER_SMTP_TEST_ROOT",
        "NEWSLETTER_CLAUDE_API_URL",
        "NEWSLETTER_CLAUDE_TIMEOUT_MS",
        "NEWSLETTER_IP_LIST_TOR",
        "NEWSLETTER_IP_LIST_SPAMHAUS_DROP",
        "NEWSLETTER_IP_LIST_DATACENTER",
        "NEWSLETTER_EXIT_WITH_PARENT",
    ],
);
const BAUWERT: (&str, &[&str]) = (
    "nur beim Bau des Abbilds gesetzt, kein Wert des Einsatzes",
    &["NEWSLETTER_REVISION"],
);
/// Settings without the `<NAME>_FILE` variants; a secret handed over as a file counts as passed through.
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

/// The Turnstile keys belong to each form (page "Formulare") and are named as in Cloudflare (card 0093463C): no text
/// for operators may call it "Turnstile-Geheimnis" or send people to the settings for it.
#[test]
fn turnstile_keys_are_named_as_in_cloudflare() {
    for path in [
        "README.md",
        "README.de.md",
        "docs/HANDBUCH.md",
        "docs/BETRIEB.md",
        "docs/deploy-anleitung.md",
        "deploy/swarm/config-help.tsv",
        "sdk/php/README.md",
    ] {
        let text = lies(path);
        assert!(
            !text.contains("Turnstile-Geheimnis"),
            "{path} still says Turnstile-Geheimnis"
        );
    }
    // The assistant saves the Secret Key with `optin_way_save`: no other tool may say it is possible only in the
    // administration.
    assert!(
        !lies("src/mcp/customers.rs").contains("Geheimnisse (Turnstile"),
        "newsletter_settings_save still says Turnstile keys are set only in the administration"
    );
    assert!(
        !lies("sdk/php/README.md").contains("das Geheimnis"),
        "the SDK README calls the Secret Key a second name"
    );
}

#[test]
fn compose_reicht_jede_einstellung_bis_auf_begruendete_ausnahmen_durch() {
    pruefe_durchgereicht(
        "compose.yaml, Dienst app",
        &umgebung(COMPOSE, "app"),
        &[
            TESTHAKEN,
            BAUWERT,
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
        &[
            TESTHAKEN,
            BAUWERT,
            (
                "Swarm gibt dem Programm Host, Name, Benutzer und das Passwort als Secret statt einer ganzen DATABASE_URL",
                &["DATABASE_URL"],
            ),
        ],
    );
}

/// Other direction: no service of the program gets a setting the program does not read (any more).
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
    assert!(geprueft > 25, "Umgebung nicht erkannt: {geprueft}");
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
                "nur in den Zusätzen und im Programm gelesen, im Stack leer durchgereicht",
                &["NEWSLETTER_MCP_IMPORT_DIR", "NEWSLETTER_ENCRYPTION_KEY_OLD"],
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
                &["DB_PASSWORD_SECRET", "ENCRYPTION_KEY_SECRET"],
            ),
        ],
    );
}

/// Other direction: every variable of the template is taken by a stack, or a deploy script reads it.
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
    let readme = lies("docs/HANDBUCH.md");
    // Nobody sees HTML comments, they explain nothing.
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
        "docs/HANDBUCH.md",
        &verlangt,
        &namen(&sichtbar, &[""]),
        &[(
            "liest nur update.sh: in der Deploy-Anleitung erklärt",
            &["NEWSLETTER_BACKUP_COMMAND"],
        )],
    );
}

/// Other direction: the README describes no setting that neither the program nor a stack knows.
#[test]
fn readme_nennt_keine_unbekannte_einstellung() {
    let mut bekannt = lesbar();
    bekannt.extend(holen_die_stacks());
    bekannt.extend(vorlage());
    abgleich(
        "docs/HANDBUCH.md",
        &namen(&lies("docs/HANDBUCH.md"), PRAEFIXE),
        &bekannt,
        &[(
            "read by the update and backup scripts only, not needed before the first start",
            &["NEWSLETTER_RELEASE_CHANNEL", "NEWSLETTER_BACKUP_KEEP"],
        )],
    );
}

/// update.sh reads `.env` with `. "$ENV_FILE"` (Bash). A `.env` copied from the template must therefore be
/// readable without errors; values with spaces belong in quotes.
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

/// Internal knobs are fixed in the stack; neither an entry in `.env` nor the environment changes them.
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
        "NEWSLETTER_CLAUDE_API_URL",
        "NEWSLETTER_CLAUDE_TIMEOUT_MS",
        "NEWSLETTER_EXIT_WITH_PARENT",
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
    // The program does not read them from the environment in operation either (only the test hook of the E2E build).
    assert!(
        quellen::ohne_testmodule(&quellen::quelle("config.rs")).contains("cfg!(feature = \"e2e\")"),
        "Testhaken fehlt in src/config.rs"
    );
}

/// An addition that update.sh does not include would never arrive: the checks above must not count it then.
#[test]
fn jeder_zusatz_wird_eingebunden() {
    // update.sh includes the additions through scripts/swarm-deploy.sh (stack_dateien) and placement.sh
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

/// The branch `deploy` gets the files listed one by one (deploy/branch/export.sh): if a stack file that update.sh
/// includes is missing, the rollout fails only on the server.
#[test]
fn deploy_branch_enthaelt_alle_stack_dateien() {
    assert!(
        ohne_kommentare(&lies(".github/workflows/deploy-branch.yml"))
            .contains("deploy/branch/export.sh ../deploy"),
        "deploy-branch.yml überträgt nicht mit deploy/branch/export.sh"
    );
    let export = ohne_kommentare(&lies("deploy/branch/export.sh"));
    // only the copy commands (with continuation lines) count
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

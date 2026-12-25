//! Logs are English (card 94EAB215): no German words in log calls or in the labels of error logs.

use std::path::Path;

/// Calls whose string literals end up in the server log.
const CALLS: [&str; 10] = [
    "error!(",
    "warn!(",
    "info!(",
    "debug!(",
    "failure(",
    "store_fehler(",
    "mailserver_fehler(",
    "standard_mailserver(",
    "input_error(",
    "outbox.send(",
];

const GERMAN: [&str; 30] = [
    "der",
    "die",
    "das",
    "und",
    "nicht",
    "ist",
    "mit",
    "von",
    "für",
    "lesen",
    "speichern",
    "löschen",
    "anlegen",
    "ändern",
    "prüfen",
    "senden",
    "entfernen",
    "beginnen",
    "umbenennen",
    "zuordnen",
    "abmelden",
    "anmelden",
    "wartet",
    "gesperrt",
    "abgelehnt",
    "wird",
    "wurden",
    "beim",
    "konnte",
    "fehlt",
];

/// `update.sh` of installed versions reads this line.
const KEPT: &str = "Vor der Migration: {kunden} Kunden";

/// The string literals inside the call that starts at `rest`.
fn literals(rest: &str) -> Vec<String> {
    let (mut found, mut text, mut depth, mut quoted) = (Vec::new(), String::new(), 1, false);
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => {
                chars.next();
                text.push(' ');
            }
            '"' if quoted => {
                quoted = false;
                found.push(std::mem::take(&mut text));
            }
            '"' => quoted = true,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            _ if quoted => text.push(c),
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    found
}

fn scan(dir: &Path, hits: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, hits);
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for call in CALLS {
            for (at, _) in source.match_indices(call) {
                for literal in literals(&source[at + call.len()..]) {
                    let german = literal
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| GERMAN.contains(&w.to_lowercase().as_str()));
                    if german && !literal.starts_with(KEPT) {
                        let line = source[..at].matches('\n').count() + 1;
                        hits.push(format!("{}:{line}: {literal}", path.display()));
                    }
                }
            }
        }
    }
}

#[test]
fn logs_are_english() {
    let mut hits = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hits,
    );
    assert!(hits.is_empty(), "German log texts:\n{}", hits.join("\n"));
}

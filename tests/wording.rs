//! What was called "Kunde" is called "Newsletter" (concept `docs/konzept/newsletter-list.md`): no text a person or
//! an assistant reads may use the old word. Comments and identifiers are not text.

use std::path::Path;

const OLD: [&str; 2] = ["Kunde", "Kundin"];

/// Lines that have to keep the word, each with the reason on the same line.
const KEEP: &str = "old-wording:";

fn has_old_word(text: &str) -> bool {
    OLD.iter().any(|w| text.contains(w))
}

/// The string literals of a Rust file with the line each one starts on.
fn rust_strings(source: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = source.chars().collect();
    let (mut i, mut line, mut found) = (0, 1, Vec::new());
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            // A char literal holding a quote must not open a string.
            '\'' if c.get(i + 2) == Some(&'\'') => i += 2,
            '"' => {
                let (start, mut text) = (line, String::new());
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' {
                        text.push(c[i]);
                        i += 1;
                    }
                    if c[i] == '\n' {
                        line += 1;
                    }
                    text.push(c[i]);
                    i += 1;
                }
                found.push((start, text));
            }
            '\n' => line += 1,
            _ => {}
        }
        i += 1;
    }
    found
}

/// A frontend file without its comments, line numbers kept.
fn without_comments(source: &str) -> String {
    let mut text = source.to_string();
    for (open, close) in [("<!--", "-->"), ("/*", "*/")] {
        while let Some(a) = text.find(open) {
            let Some(b) = text[a..].find(close).map(|b| a + b + close.len()) else {
                break;
            };
            let breaks = "\n".repeat(text[a..b].matches('\n').count());
            text.replace_range(a..b, &breaks);
        }
    }
    text.lines()
        .map(|l| {
            if l.trim_start().starts_with("//") {
                ""
            } else {
                l.split(" // ").next().unwrap_or(l)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn files(dir: &Path, endings: &[&str], out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, endings, out);
        } else if endings.iter().any(|e| path.to_string_lossy().ends_with(e)) {
            out.push(path);
        }
    }
}

#[test]
fn no_text_uses_the_old_word_for_newsletter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    let mut check = |path: &Path, line: usize, text: &str, source: &str| {
        let kept = source
            .lines()
            .nth(line - 1)
            .is_some_and(|l| l.contains(KEEP));
        if has_old_word(text) && !kept {
            let shown: String = text.trim().chars().take(100).collect();
            found.push(format!(
                "{}:{line}: {shown}",
                path.strip_prefix(root).unwrap().display()
            ));
        }
    };
    let mut rust = Vec::new();
    files(&root.join("src"), &[".rs"], &mut rust);
    for path in rust {
        let source = std::fs::read_to_string(&path).unwrap();
        for (line, text) in rust_strings(&source) {
            check(&path, line, &text, &source);
        }
    }
    let mut frontend = Vec::new();
    files(
        &root.join("frontend/src"),
        &[".svelte", ".ts"],
        &mut frontend,
    );
    for path in frontend {
        let source = std::fs::read_to_string(&path).unwrap();
        for (n, text) in without_comments(&source).lines().enumerate() {
            check(&path, n + 1, text, &source);
        }
    }
    found.sort();
    assert!(
        found.is_empty(),
        "{} texts still say \"Kunde\":\n{}",
        found.len(),
        found.join("\n")
    );
}

/// Concept `newsletter-list.md`: groups of addresses are "Adressgruppe", so "Gruppe" means one thing only
/// (the newsletter group).
#[test]
fn groups_of_addresses_are_called_adressgruppe() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for file in [
        "src/contact_groups.rs",
        "src/mcp/groups.rs",
        "src/verwaltung/contact_groups.rs",
        "src/verwaltung/contact_filter.rs",
        "frontend/src/verwaltung/ContactFilters.svelte",
        "frontend/src/verwaltung/filter-kinds.ts",
    ] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let texts: Vec<(usize, String)> = if file.ends_with(".rs") {
            rust_strings(&source)
        } else {
            without_comments(&source)
                .lines()
                .enumerate()
                .map(|(n, l)| (n + 1, l.to_string()))
                .collect()
        };
        for (line, text) in texts {
            if text.contains("Gruppe") || text.contains("Empfängergruppe") {
                found.push(format!("{file}:{line}: {}", text.trim()));
            }
        }
    }
    assert!(found.is_empty(), "bare \"Gruppe\":\n{}", found.join("\n"));
}

#[test]
fn comments_are_not_text_but_strings_are() {
    let strings = rust_strings("// Kunde\nlet q = '\"'; let a = \"Kunde\";\n/// Kunde\n");
    assert_eq!(strings, vec![(2, "Kunde".to_string())]);
    assert!(!has_old_word(&without_comments(
        "<!-- Kunde -->\n// Kunde\nlet kunde = 1; // Kunde\n/* Kunde\n */"
    )));
}

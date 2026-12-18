//! Tokens sowie Links und Kopfzeilen für Bestätigung und Abmeldung.

/// Zufälliges Token: 32 Bytes, URL-sicher Base64 ohne Auffüllung (43 Zeichen).
pub fn new_token() -> String {
    use base64::Engine;
    let bytes: [u8; 32] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn link(public_url: &str, path: &str, token: &str) -> String {
    let tok: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
    format!("{}{path}?token={tok}", public_url.trim_end_matches('/'))
}

/// Link zur Bestätigungsseite.
pub fn confirm_link(public_url: &str, token: &str) -> String {
    link(public_url, "/bestaetigen", token)
}

/// Ziele der Links in der Vormerk-Mail: bestätigen (Adresse des Formulars) und austragen (Adresse des Kunden),
/// derselbe Token.
pub fn vormerkung_links(
    confirm_base: &str,
    unsubscribe_base: &str,
    token: &str,
) -> (String, String) {
    (
        link(confirm_base, "/vormerkung/bestaetigen", token),
        link(unsubscribe_base, "/vormerkung/abmelden", token),
    )
}

/// Einrichtungslink der Verwalter-Oberfläche (erster Verwalter, Einladung, Wiederherstellung): Über ihn
/// registriert die Person einen Passkey.
pub fn einrichten_link(public_url: &str, token: &str) -> String {
    link(public_url, "/verwaltung/einrichten", token)
}

/// Bestätigungslink für eine neue Anmelde-Adresse der Verwaltung.
pub fn anmeldeadresse_link(public_url: &str, token: &str) -> String {
    link(public_url, "/verwaltung/adresse", token)
}

/// Abmelde-Link und die Kopfzeilen `List-Unsubscribe` und `List-Unsubscribe-Post` (RFC 8058)
/// für einen Kontakt. Für jede Mail an Abonnenten zu verwenden.
pub fn unsubscribe(public_url: &str, token: &str) -> (String, Vec<(String, String)>) {
    let l = link(public_url, "/abmelden", token);
    let headers = vec![
        ("List-Unsubscribe".to_string(), format!("<{l}>")),
        (
            "List-Unsubscribe-Post".to_string(),
            "List-Unsubscribe=One-Click".to_string(),
        ),
    ];
    (l, headers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn token_ist_zufaellig_und_lang_genug() {
        let a = new_token();
        let b = new_token();
        let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&a)
            .expect("Base64");
        assert_eq!(raw.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn abmelde_link_und_kopfzeilen() {
        let (link, h) = unsubscribe("https://news.example.test", "abc-_123");
        assert_eq!(link, "https://news.example.test/abmelden?token=abc-_123");
        assert_eq!(
            h,
            vec![
                (
                    "List-Unsubscribe".to_string(),
                    "<https://news.example.test/abmelden?token=abc-_123>".to_string()
                ),
                (
                    "List-Unsubscribe-Post".to_string(),
                    "List-Unsubscribe=One-Click".to_string()
                ),
            ]
        );
    }

    #[test]
    fn token_wird_kodiert_und_schraegstrich_entfernt() {
        let (link, _) = unsubscribe("http://localhost:8080/", "a b>");
        assert_eq!(link, "http://localhost:8080/abmelden?token=a+b%3E");
    }

    #[test]
    fn bestaetigungs_link() {
        assert_eq!(
            confirm_link("http://localhost:8080", "xyz"),
            "http://localhost:8080/bestaetigen?token=xyz"
        );
    }
}

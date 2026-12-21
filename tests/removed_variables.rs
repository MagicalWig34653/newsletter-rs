//! The one-time takeover of old environment values is gone (card 6126F783): the program starts although the
//! former takeover variables hold nonsense, because it does not read them any more.

use newsletter::config::Config;

#[test]
fn takeover_variables_are_not_read_any_more() {
    let broken = [
        ("NEWSLETTER_MCP_HTTP", "maybe"),
        ("NEWSLETTER_TRUSTED_PROXIES", "not-a-network"),
        ("NEWSLETTER_ACCENT_COLOR", "red"),
        ("NEWSLETTER_SIGNUP_HEADING", "bad\nheading"),
        ("NEWSLETTER_SEND_PER_MINUTE", "many"),
        ("SMTP_FROM", "not an address"),
        ("SMTP_TLS", "sometimes"),
        ("NEWSLETTER_WEBSITE_KEY", "short"),
        ("NEWSLETTER_FOTO_QUELLEN", "ftp://nowhere"),
    ];
    let config = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("mysql://x@db/nl".to_string()),
        "NEWSLETTER_PUBLIC_URL" => Some("http://localhost:8080".to_string()),
        "NEWSLETTER_ENCRYPTION_KEY" => {
            Some("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=".to_string())
        }
        _ => broken
            .iter()
            .find(|(name, _)| *name == k)
            .map(|(_, value)| value.to_string()),
    });
    assert!(config.is_ok(), "{:?}", config.err());
}

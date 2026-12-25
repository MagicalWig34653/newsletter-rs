//! Tokens as well as links and headers for confirmation and unsubscribing.

/// Random token: 32 bytes, URL-safe Base64 without padding (43 characters).
pub fn new_token() -> String {
    use base64::Engine;
    let bytes: [u8; 32] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Action names of the page on the customer's website (way A, `newsletter.php?action=…`) for the reader paths.
const WEBSITE_ACTIONS: [(&str, &str); 4] = [
    ("/confirm", "confirm"),
    ("/unsubscribe", "unsubscribe"),
    ("/preregistration/confirm", "preregister-confirm"),
    ("/preregistration/unsubscribe", "preregister-remove"),
];

/// Is `base` a page on the customer's website (way A) instead of a site of this program?
pub fn is_website_page(base: &str) -> bool {
    base.ends_with(".php")
}

fn link(public_url: &str, path: &str, token: &str) -> String {
    let tok: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
    if is_website_page(public_url)
        && let Some((_, action)) = WEBSITE_ACTIONS.iter().find(|(p, _)| *p == path)
    {
        return format!("{public_url}?action={action}&token={tok}");
    }
    format!("{}{path}?token={tok}", public_url.trim_end_matches('/'))
}

/// Link to the confirmation page.
pub fn confirm_link(public_url: &str, token: &str) -> String {
    link(public_url, "/confirm", token)
}

/// Targets of the links in the pre-registration mail: confirm (address of the form) and unsubscribe (address of the
/// customer), same token.
pub fn preregistration_links(
    confirm_base: &str,
    unsubscribe_base: &str,
    token: &str,
) -> (String, String) {
    (
        link(confirm_base, "/preregistration/confirm", token),
        link(unsubscribe_base, "/preregistration/unsubscribe", token),
    )
}

/// Setup link of the administration (first admin, invitation, recovery): through it
/// the person registers a passkey.
pub fn setup_link(public_url: &str, token: &str) -> String {
    link(public_url, "/admin/setup", token)
}

/// Confirmation link for a new sign-in address of the administration.
pub fn sign_in_address_link(public_url: &str, token: &str) -> String {
    link(public_url, "/admin/address", token)
}

/// Unsubscribe link and the headers `List-Unsubscribe` and `List-Unsubscribe-Post` (RFC 8058)
/// for a contact. To be used for every mail to subscribers.
pub fn unsubscribe(public_url: &str, token: &str) -> (String, Vec<(String, String)>) {
    with_one_click(link(public_url, "/unsubscribe", token))
}

/// The same for a mail to a tag: the link removes the entry for the tag.
pub fn preregistration_unsubscribe(
    public_url: &str,
    token: &str,
) -> (String, Vec<(String, String)>) {
    with_one_click(link(public_url, "/preregistration/unsubscribe", token))
}

fn with_one_click(l: String) -> (String, Vec<(String, String)>) {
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
    fn token_is_random_and_long_enough() {
        let a = new_token();
        let b = new_token();
        let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&a)
            .expect("Base64");
        assert_eq!(raw.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn unsubscribe_link_and_headers() {
        let (link, h) = unsubscribe("https://news.example.test", "abc-_123");
        assert_eq!(link, "https://news.example.test/unsubscribe?token=abc-_123");
        assert_eq!(
            h,
            vec![
                (
                    "List-Unsubscribe".to_string(),
                    "<https://news.example.test/unsubscribe?token=abc-_123>".to_string()
                ),
                (
                    "List-Unsubscribe-Post".to_string(),
                    "List-Unsubscribe=One-Click".to_string()
                ),
            ]
        );
    }

    #[test]
    fn token_is_encoded_and_slash_removed() {
        let (link, _) = unsubscribe("http://localhost:8080/", "a b>");
        assert_eq!(link, "http://localhost:8080/unsubscribe?token=a+b%3E");
    }

    #[test]
    fn links_to_a_page_on_the_website_use_the_action_parameter() {
        let page = "https://www.beispielpraxis.example.test/newsletter.php";
        assert_eq!(
            confirm_link(page, "xyz"),
            format!("{page}?action=confirm&token=xyz")
        );
        let (l, h) = unsubscribe(page, "a b");
        assert_eq!(l, format!("{page}?action=unsubscribe&token=a+b"));
        assert_eq!(h[0].1, format!("<{l}>"));
        assert_eq!(
            preregistration_links(page, page, "t"),
            (
                format!("{page}?action=preregister-confirm&token=t"),
                format!("{page}?action=preregister-remove&token=t")
            )
        );
    }

    #[test]
    fn confirmation_link() {
        assert_eq!(
            confirm_link("http://localhost:8080", "xyz"),
            "http://localhost:8080/confirm?token=xyz"
        );
    }
}

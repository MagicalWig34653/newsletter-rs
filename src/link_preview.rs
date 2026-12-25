//! What messengers and social networks show for a shared link (OpenGraph, card 6E3E358F). Public pages carry the
//! newsletter's title, description and image; pages reached by a personal link carry name and logo only.

use crate::customer::Customer;
use crate::store::Store;
use crate::util::html_escape;

pub const MAX_TITLE: usize = 100;
pub const MAX_DESCRIPTION: usize = 200;

/// Width from which an own image is shown large above the text instead of small beside it.
const LARGE_IMAGE: u32 = 600;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Image {
    /// Path on this program; the page adds the newsletter's domain.
    pub src: String,
    pub width: u32,
    pub height: u32,
    pub large: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Preview {
    pub title: String,
    /// What the title is without an own one.
    pub default_title: String,
    pub description: Option<String>,
    pub image: Option<Image>,
    /// Host of the newsletter's pages.
    pub domain: String,
}

/// The newsletter's name as readers know it. The first one starts with the internal name „Standard“, which is never
/// shown: its sender stands in.
fn public_name(m: &Customer, sender: &str) -> String {
    let named = m.kennung.is_some() || m.name != "Standard";
    match (named, sender) {
        (true, _) => m.name.clone(),
        (false, "") => "Newsletter".to_string(),
        (false, sender) => sender.to_string(),
    }
}

async fn image(st: &Store, id: Option<u64>, own: bool) -> Option<Image> {
    let medium = st.medium(id?).await.ok()?;
    Some(Image {
        src: crate::media::path(&medium.token, &medium.filename),
        width: medium.width,
        height: medium.height,
        large: own && medium.width >= LARGE_IMAGE,
    })
}

/// Where the newsletter's public files are: its own address, otherwise that of the system (a website connected by
/// the PHP library serves no files).
fn origin<'a>(m: &'a Customer, public_url: &'a str) -> &'a str {
    match &m.link_url {
        Some(url) if m.link_mode != "website" => url,
        _ => public_url,
    }
    .trim_end_matches('/')
}

/// `personal`: the neutral preview of pages reached by a personal link. `st` is scoped to the newsletter `m`.
pub async fn of(
    st: &Store,
    m: &Customer,
    public_url: &str,
    sender: &str,
    personal: bool,
) -> Preview {
    let default_title = public_name(m, sender);
    let own = |value: &Option<String>| value.clone().filter(|_| !personal);
    let shared = if personal { None } else { m.share_media_id };
    let picture = match image(st, shared, true).await {
        Some(i) => Some(i),
        None => image(st, m.logo_media_id, false).await,
    };
    let domain = url::Url::parse(&m.signup_url(public_url))
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    Preview {
        title: own(&m.share_title).unwrap_or_else(|| default_title.clone()),
        default_title,
        description: own(&m.share_description),
        image: picture,
        domain,
    }
}

/// The page with the preview's meta tags in its head; `url` is the page's address without anything personal.
pub fn inject(
    html: &str,
    p: &Preview,
    m: &Customer,
    public_url: &str,
    url: Option<&str>,
) -> String {
    let mut tags = String::new();
    let mut tag = |attribute: &str, key: &str, value: &str| {
        tags.push_str(&format!(
            "<meta {attribute}=\"{key}\" content=\"{}\">",
            html_escape(value)
        ));
    };
    tag("property", "og:type", "website");
    tag("property", "og:title", &p.title);
    if let Some(d) = &p.description {
        tag("property", "og:description", d);
        tag("name", "description", d);
    }
    if let Some(url) = url {
        tag("property", "og:url", url);
    }
    if let Some(i) = &p.image {
        tag(
            "property",
            "og:image",
            &format!("{}{}", origin(m, public_url), i.src),
        );
        tag("property", "og:image:width", &i.width.to_string());
        tag("property", "og:image:height", &i.height.to_string());
    }
    let large = p.image.as_ref().is_some_and(|i| i.large);
    tag(
        "name",
        "twitter:card",
        if large {
            "summary_large_image"
        } else {
            "summary"
        },
    );
    html.replacen("<head>", &format!("<head>{tags}"), 1)
}

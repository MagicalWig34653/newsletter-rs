//! The pictures of a mail preview that loads nothing: each becomes a quiet placeholder of the same size, so the
//! layout of the mail stays as it is (also with `height:auto`, as the pictures from "Medien" have it).

use crate::html_read::{Node, parse};

/// Replaces every picture that would have to be loaded; `data:` pictures stay. `<source>` goes, it would win over
/// the placeholder.
pub fn with_placeholders(html: &str) -> String {
    let nodes = parse(html);
    let mut tags = Vec::new();
    collect(&nodes, &mut tags);
    let mut out = String::with_capacity(html.len());
    let mut done = 0;
    for tag in tags {
        let (start, end) = tag.span();
        let replacement = match tag {
            Node::Element {
                name, attributes, ..
            } if name == "img" => {
                if tag.attribute("src").is_some_and(|s| s.starts_with("data:"))
                    && tag.attribute("srcset").is_none()
                {
                    continue;
                }
                let mut img = String::from("<img");
                for (key, value) in attributes {
                    if !matches!(key.as_str(), "src" | "srcset" | "sizes") {
                        let value = value
                            .replace('&', "&amp;")
                            .replace('"', "&quot;")
                            .replace('<', "&lt;");
                        img.push_str(&format!(" {key}=\"{value}\""));
                    }
                }
                let src = match tag.attribute("src") {
                    Some(s) if s.starts_with("data:") => {
                        s.replace('&', "&amp;").replace('"', "&quot;")
                    }
                    _ => placeholder(tag),
                };
                img.push_str(&format!(" src=\"{src}\">"));
                img
            }
            _ => String::new(),
        };
        out.push_str(&html[done..start]);
        out.push_str(&replacement);
        done = end;
    }
    out.push_str(&html[done..]);
    out
}

fn collect<'a>(nodes: &'a [Node], tags: &mut Vec<&'a Node>) {
    for n in nodes {
        if matches!(n.name(), "img" | "source") {
            tags.push(n);
        }
        collect(n.children(), tags);
    }
}

/// A grey area with a picture symbol, as large as the width and height of the tag say (2:1 where one is missing).
fn placeholder(tag: &Node) -> String {
    let pixels = |name| {
        let v = tag.attribute(name)?.trim();
        v.strip_suffix("px")
            .unwrap_or(v)
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=10_000).contains(n))
    };
    let (w, h) = match (pixels("width"), pixels("height")) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, (w / 2).max(1)),
        (None, Some(h)) => (h * 2, h),
        (None, None) => (600, 300),
    };
    // `slice` keeps the area filled when the mail forces another shape on the picture.
    format!(
        "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' \
         preserveAspectRatio='xMidYMid slice'><rect width='100%' height='100%' fill='#e4e4e7'/>\
         <svg x='35%' y='30%' width='30%' height='40%' viewBox='236 101 128 98'><g fill='none' stroke='#a1a1aa' \
         stroke-width='8' stroke-linejoin='round'><rect x='240' y='105' width='120' height='90' rx='10'/>\
         <path d='M252 183l32-34 24 24 16-16 24 26'/></g><circle cx='332' cy='128' r='9' fill='#a1a1aa'/></svg></svg>"
    )
    .replace('%', "%25")
    .replace('#', "%23")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(tag: &str) -> String {
        let out = with_placeholders(tag);
        let at = out.find("viewBox='0 0 ").expect(&out) + "viewBox='0 0 ".len();
        out[at..at + out[at..].find('\'').unwrap()].to_string()
    }

    #[test]
    fn placeholder_takes_the_size_of_the_picture() {
        assert_eq!(
            size(r#"<img src="https://a.test/a.png" width="120" height="40">"#),
            "120 40"
        );
        assert_eq!(size(r#"<img src="cid:a" width="300px">"#), "300 150");
        assert_eq!(size(r#"<img src="a.png" height="40">"#), "80 40");
        assert_eq!(size(r#"<img src="a.png" width="100%">"#), "600 300");
        assert_eq!(size("<img>"), "600 300");
    }

    #[test]
    fn nothing_remote_stays_in_a_picture() {
        let out = with_placeholders(
            r#"<p>a &amp; b</p><picture><source srcset="https://a.test/s.png"><IMG SRC='https://a.test/a.png' srcset="https://a.test/b.png 2x" sizes="1px" alt="Say &quot;hi&quot;" style="width:100%"></picture><p>end</p>"#,
        );
        assert!(!out.contains("a.test"), "{out}");
        assert!(out.starts_with("<p>a &amp; b</p><picture><img "), "{out}");
        assert!(out.ends_with("</picture><p>end</p>"), "{out}");
        assert!(out.contains(r#"alt="Say &quot;hi&quot;""#), "{out}");
        assert!(out.contains(r#"style="width:100%""#), "{out}");
    }

    #[test]
    fn embedded_pictures_stay() {
        let tag = r#"<img src="data:image/png;base64,AAAA" alt="x">"#;
        assert_eq!(with_placeholders(tag), tag);
    }
}

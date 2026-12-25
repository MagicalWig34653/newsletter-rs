//! Symbol of a newsletter on its reader pages (card F687B460): browser tab, `/favicon.ico` and home screen.
//! Every newsletter has these files below its own path (`/c/<key>/…`, the first one at the root); on an address of
//! its own they are at the root. Without a chosen image they show the first letter of the sender name readers see, on its accent colour.
//! The administration's icon (`/admin/icon/`) never appears here.

use crate::customer::Customer;
use crate::link_address::CustomerHost;
use crate::theme;
use crate::web::{App, St};
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use image::{Rgba, RgbaImage};
use std::sync::Arc;

/// Files of a newsletter; on an address of its own they are at the root (see `host_routing`).
pub(crate) const FILES: [&str; 6] = [
    "/favicon.ico",
    "/apple-touch-icon.png",
    // Older iPhones ask for this name.
    "/apple-touch-icon-precomposed.png",
    "/symbol-192.png",
    "/symbol-512.png",
    "/site.webmanifest",
];

pub(crate) fn routes() -> Router<Arc<App>> {
    FILES.iter().fold(Router::new(), |r, &file| {
        r.route(
            file,
            get(move |a: St| async move { serve(&a, "", file, "").await }),
        )
        .route(
            &format!("/c/{{kennung}}{file}"),
            get(
                move |a: St, host: Option<Extension<CustomerHost>>, Path(key): Path<String>| async move {
                    // On an own address the files are at its root, although the path was rewritten.
                    let prefix = match host {
                        Some(_) => String::new(),
                        None => format!("/c/{key}"),
                    };
                    serve(&a, &key, file, &prefix).await
                },
            ),
        )
    })
}

async fn serve(a: &App, key: &str, file: &str, prefix: &str) -> Response {
    // An unknown address (deleted newsletter) still gets a neutral mark instead of an error.
    let newsletter = match a.kunde(key).await {
        Ok(m) => Some(m),
        Err(r) if r.status() == axum::http::StatusCode::NOT_FOUND => None,
        Err(r) => return r,
    };
    // The name readers see on the pages; the internal one only if there is no sender.
    let name = match &newsletter {
        Some(m) => Some(
            Some(a.absender_name(m.id).await)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| m.name.clone()),
        ),
        None => None,
    };
    if file == "/site.webmanifest" {
        return manifest(name.as_deref().unwrap_or("Newsletter"), prefix);
    }
    let size = match file {
        "/favicon.ico" => 32,
        "/symbol-192.png" => 192,
        "/symbol-512.png" => 512,
        _ => 180,
    };
    // Home screens paint transparent parts black, so these get a white ground.
    let opaque = size == 180;
    let chosen = match &newsletter {
        Some(m) => chosen_image(a, m).await,
        None => None,
    };
    let letter = name.as_deref().and_then(initial);
    let accent = newsletter
        .as_ref()
        .map_or("#5f6670", Customer::color)
        .to_string();
    let ico = file == "/favicon.ico";
    // Decoding and scaling take a moment; not on the request threads.
    let drawn = tokio::task::spawn_blocking(move || {
        let img = chosen
            .and_then(|data| image::load_from_memory(&data).ok())
            .map(|i| fit(&i, size, opaque))
            .unwrap_or_else(|| mark(letter, &accent, size));
        let png = encode(&img)?;
        Ok::<_, image::ImageError>(if ico { wrap_ico(size, &png) } else { png })
    })
    .await;
    match drawn {
        Ok(Ok(data)) => file_response(if ico { "image/x-icon" } else { "image/png" }, data),
        other => {
            tracing::error!("drawing a symbol failed: {:?}", other.map(|r| r.err()));
            axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The symbol as home screens show it, for a branding that is not saved yet.
pub(crate) async fn preview_png(a: &App, newsletter: &Customer) -> Option<Vec<u8>> {
    let name = Some(a.absender_name(newsletter.id).await)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| newsletter.name.clone());
    let image = chosen_image(a, newsletter)
        .await
        .and_then(|data| image::load_from_memory(&data).ok());
    let img = image
        .map(|i| fit(&i, 180, true))
        .unwrap_or_else(|| mark(initial(&name), newsletter.color(), 180));
    encode(&img).ok()
}

async fn chosen_image(a: &App, m: &Customer) -> Option<Vec<u8>> {
    let store = a.o.store.fuer(m.id);
    let medium = store.medium(m.symbol_media_id?).await.ok()?;
    match store.public_medium(&medium.token).await {
        Ok(Some((_, data))) => Some(data),
        Ok(None) => None,
        Err(e) => {
            tracing::error!("reading a symbol: {e}");
            None
        }
    }
}

fn file_response(mime: &'static str, data: Vec<u8>) -> Response {
    let mut r = data.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    // An hour, so that a changed symbol shows up soon.
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    r
}

fn manifest(name: &str, prefix: &str) -> Response {
    let icons: Vec<_> = [192, 512]
        .iter()
        .map(|s| {
            serde_json::json!({
                "src": format!("{prefix}/symbol-{s}.png"), "sizes": format!("{s}x{s}"), "type": "image/png",
            })
        })
        .collect();
    let body = serde_json::json!({
        "name": name, "short_name": name, "display": "browser",
        "start_url": format!("{prefix}/subscribe"), "icons": icons,
    });
    file_response("application/manifest+json", body.to_string().into_bytes())
}

/// The image inside a square of `size`, centred and not distorted.
fn fit(source: &image::DynamicImage, size: u32, opaque: bool) -> RgbaImage {
    let scaled = source
        .resize(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let ground = if opaque { 255 } else { 0 };
    let mut out = RgbaImage::from_pixel(size, size, Rgba([255, 255, 255, ground]));
    image::imageops::overlay(
        &mut out,
        &scaled,
        i64::from((size - scaled.width()) / 2),
        i64::from((size - scaled.height()) / 2),
    );
    out
}

fn encode(img: &RgbaImage) -> Result<Vec<u8>, image::ImageError> {
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)?;
    Ok(png.into_inner())
}

/// An `.ico` file holding one PNG.
fn wrap_ico(size: u32, png: &[u8]) -> Vec<u8> {
    let edge = size as u8; // 0 stands for 256; only 32 is used.
    let mut out = vec![0, 0, 1, 0, 1, 0, edge, edge, 0, 0, 1, 0, 32, 0];
    out.extend((png.len() as u32).to_le_bytes());
    out.extend(22u32.to_le_bytes());
    out.extend(png);
    out
}

/// First letter or digit of a name, umlauts without their dots.
fn initial(name: &str) -> Option<char> {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c.to_uppercase().next().unwrap_or(c) {
            'Ä' => 'A',
            'Ö' => 'O',
            'Ü' => 'U',
            c => c,
        })
        .next()
}

/// The neutral mark: the letter in thick round strokes on the accent colour; without a drawable letter a dot.
fn mark(letter: Option<char>, accent: &str, size: u32) -> RgbaImage {
    let ground = theme::parse_hex(accent).unwrap_or([0x5f, 0x66, 0x70]);
    let white = [0xff, 0xff, 0xff];
    let ink = if theme::contrast(ground, white) >= 3.0 {
        white
    } else {
        [0x14, 0x17, 0x1b]
    };
    let strokes = letter.map_or("", glyph);
    let lines: Vec<Vec<(f32, f32)>> = strokes
        .split(' ')
        .map(|line| {
            line.as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                // Glyph grid 0..=4 × 0..=6, placed in the middle of a square of 10 units.
                .map(|p| (3.0 + f32::from(p[0] - b'0'), 2.0 + f32::from(p[1] - b'0')))
                .collect()
        })
        .collect();
    let unit = size as f32 / 10.0;
    let (radius, half) = if strokes.is_empty() {
        (1.6, 0.0)
    } else {
        (0.55, 5.0)
    };
    RgbaImage::from_fn(size, size, |x, y| {
        let p = ((x as f32 + 0.5) / unit, (y as f32 + 0.5) / unit);
        let distance = if half == 0.0 {
            (p.0 - 5.0).hypot(p.1 - 5.0)
        } else {
            lines
                .iter()
                .flat_map(|l| l.windows(2))
                .map(|s| to_segment(p, s[0], s[1]))
                .fold(f32::MAX, f32::min)
        };
        // Share of the pixel covered by the stroke, for smooth edges.
        let cover = ((radius - distance) * unit + 0.5).clamp(0.0, 1.0);
        let mix = |i: usize| {
            (f32::from(ground[i]) + (f32::from(ink[i]) - f32::from(ground[i])) * cover) as u8
        };
        Rgba([mix(0), mix(1), mix(2), 255])
    })
}

fn to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Strokes of a capital letter or digit: polylines of `xy` points on a grid 0..=4 × 0..=6, separated by blanks.
fn glyph(c: char) -> &'static str {
    match c {
        'A' => "0602204246 0444",
        'B' => "06003041423303 3344453606",
        'C' => "4130100105163645",
        'D' => "00062644422000",
        'E' => "40000646 0333",
        'F' => "400006 0333",
        'G' => "41301001051636454323",
        'H' => "0006 4046 0343",
        'I' => "1030 2026 1636",
        'J' => "4045361605",
        'K' => "0006 400346",
        'L' => "000646",
        'M' => "0600234046",
        'N' => "06004640",
        'O' => "103041453616050110",
        'P' => "06003041423303",
        'Q' => "103041453616050110 2446",
        'R' => "06003041423303 2346",
        'S' => "413010010213334445361605",
        'T' => "0040 2026",
        'U' => "000516364540",
        'V' => "002640",
        'W' => "0016233640",
        'X' => "0046 4006",
        'Y' => "002340 2326",
        'Z' => "00400646",
        '0' => "103041453616050110 1531",
        '1' => "112026 1636",
        '2' => "01103041420646",
        '3' => "004022334445361605",
        '4' => "3630044444",
        '5' => "400003334445361605",
        '6' => "3010010516364544331304",
        '7' => "004016",
        '8' => "103041423313020110 133344453616050413",
        '9' => "4313020110304145361606",
        _ => "",
    }
}

/// Head entries of a reader page below `prefix`.
fn links(prefix: &str) -> String {
    format!(
        "<link rel=\"icon\" href=\"{prefix}/favicon.ico\" sizes=\"32x32\">\
         <link rel=\"icon\" type=\"image/png\" href=\"{prefix}/symbol-192.png\" sizes=\"192x192\">\
         <link rel=\"apple-touch-icon\" href=\"{prefix}/apple-touch-icon.png\">\
         <link rel=\"manifest\" href=\"{prefix}/site.webmanifest\">"
    )
}

/// Adds the symbol to every reader page, so no page can be forgotten. Runs after the host mapping: on an address of
/// its own the request path already carries `/c/<key>`, but the files are at its root.
pub(crate) async fn head_links(State(_): St, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let own_address = req.extensions().get::<CustomerHost>().is_some();
    let response = next.run(req).await;
    let html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
    // The administration and the sign-in of the assistant have their own icon.
    if !html || path.starts_with("/admin") || path.starts_with("/oauth") {
        return response;
    }
    let prefix = match path.strip_prefix("/c/").and_then(|p| p.split('/').next()) {
        Some(key) if !own_address && is_key(key) => format!("/c/{key}"),
        _ => String::new(),
    };
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 1024 * 1024).await else {
        return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let page = String::from_utf8_lossy(&bytes).replacen(
        "</head>",
        &format!("{}</head>", links(&prefix)),
        1,
    );
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(page))
}

/// Newsletter keys consist of lower case letters, digits and hyphens; anything else stays out of the page.
fn is_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_and_digit_has_a_glyph_on_the_grid() {
        for c in ('A'..='Z').chain('0'..='9') {
            let strokes = glyph(c);
            assert!(!strokes.is_empty(), "{c}");
            for line in strokes.split(' ') {
                assert!(line.len() >= 4 && line.len() % 2 == 0, "{c}: {line}");
                for p in line.as_bytes().chunks(2) {
                    assert!(p[0] <= b'4' && p[1] <= b'6', "{c}: {line}");
                }
            }
        }
        assert_eq!(initial("  „Österreich“"), Some('O'));
        assert_eq!(initial("!?"), None);
    }
}

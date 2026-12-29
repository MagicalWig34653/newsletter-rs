//! Symbol of a newsletter on its reader pages (card F687B460): every domain answers `/favicon.ico` and the home
//! screen icons with its newsletter's own symbol, and with a neutral mark without one; never the administration's.

use super::*;

const PRAXIS_HOST: &str = "news.beispielpraxis.example.test";
const VEREIN_HOST: &str = "news.beispielverein.example.test";
const RED: [u8; 3] = [200, 30, 30];
const BLUE: [u8; 3] = [20, 60, 200];

async fn fetch(app: &App, host: Option<&str>, path: &str) -> (u16, String, Vec<u8>) {
    let mut r = app.http.get(format!("{}{path}", app.base));
    if let Some(h) = host {
        r = r.header("host", h);
    }
    let r = r.send().await.unwrap();
    let status = r.status().as_u16();
    let mime = r
        .headers()
        .get("content-type")
        .map_or(String::new(), |v| v.to_str().unwrap().to_string());
    (status, mime, r.bytes().await.unwrap().to_vec())
}

async fn page(app: &App, host: Option<&str>, path: &str) -> String {
    String::from_utf8(fetch(app, host, path).await.2).unwrap()
}

/// The icon at `path` as pixels; `.ico` files hold one PNG after their directory of 22 bytes.
async fn icon(app: &App, host: Option<&str>, path: &str) -> image::RgbaImage {
    let (status, mime, data) = fetch(app, host, path).await;
    assert_eq!(status, 200, "{host:?} {path}");
    let png = if path.ends_with(".ico") {
        assert_eq!(mime, "image/x-icon", "{path}");
        assert_eq!(&data[..6], [0, 0, 1, 0, 1, 0], "{path}");
        &data[22..]
    } else {
        assert_eq!(mime, "image/png", "{path}");
        &data[..]
    };
    image::load_from_memory(png).unwrap().to_rgba8()
}

fn is_colour(img: &image::RgbaImage, colour: [u8; 3]) -> bool {
    let p = img.get_pixel(img.width() / 2, img.height() / 2);
    p[3] == 255 && (0..3).all(|i| p[i].abs_diff(colour[i]) < 8)
}

async fn upload(app: &App, chef: &Verwalter, customer: u64, colour: [u8; 3]) -> u64 {
    use base64::Engine;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(
        300,
        300,
        image::Rgba([colour[0], colour[1], colour[2], 255]),
    )
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let (s, v) = app
        .k_post(
            chef,
            customer,
            "media",
            json!({"filename": "symbol.png", "data": data}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    v["id"].as_u64().unwrap()
}

#[tokio::test]
async fn rs_each_domain_serves_its_own_symbol() {
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
            ("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1"),
        ],
    )
    .await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let verein = a["id"].as_u64().unwrap();
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    for (customer, host) in [(1, PRAXIS_HOST), (verein, VEREIN_HOST)] {
        let (s, a) = app
            .k_post(
                &chef,
                customer,
                "link-address",
                json!({"mode": "subdomain", "host": host}),
            )
            .await;
        assert_eq!(s, 200, "{a}");
    }

    // Without a symbol of its own every domain has a neutral mark, not the one of the administration.
    let admin = icon(&app, None, "/admin/icon/favicon-32.png").await;
    for host in [PRAXIS_HOST, VEREIN_HOST] {
        let neutral = icon(&app, Some(host), "/favicon.ico").await;
        assert_eq!(neutral.dimensions(), (32, 32));
        assert_ne!(neutral, admin, "{host}");
        assert!(!is_colour(&neutral, RED) && !is_colour(&neutral, BLUE));
    }

    // One symbol set in the administration, the other by the assistant.
    let red = upload(&app, &chef, 1, RED).await;
    let blue = upload(&app, &chef, verein, BLUE).await;
    let (s, v) = app
        .k_post(
            &chef,
            1,
            "settings",
            json!({"symbol_media_id": blue.to_string()}),
        )
        .await;
    assert!(s == 409 || s == 422, "image of another newsletter: {s} {v}");
    let (s, v) = app
        .k_post(
            &chef,
            1,
            "settings",
            json!({"symbol_media_id": red.to_string()}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "newsletter_settings_save",
        json!({"newsletter": "Beispielverein", "symbol_media_id": blue}),
    );
    assert!(!err, "{text}");
    let (err, text, data) = mcp.werkzeug(
        "newsletter_settings",
        json!({"newsletter": "Beispielverein"}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["symbol_media_id"], blue, "{data}");

    for (host, prefix, colour) in [
        (Some(PRAXIS_HOST), "", RED),
        (Some(VEREIN_HOST), "", BLUE),
        // The system address: the first newsletter at the root, the others below their own path.
        (None, "", RED),
        (None, "/c/beispielverein", BLUE),
    ] {
        for (file, size) in [
            ("favicon.ico", 32),
            ("apple-touch-icon.png", 180),
            ("symbol-192.png", 192),
            ("symbol-512.png", 512),
        ] {
            let path = format!("{prefix}/{file}");
            let img = icon(&app, host, &path).await;
            assert_eq!(img.dimensions(), (size, size), "{path}");
            assert!(is_colour(&img, colour), "{host:?} {path}");
        }
        let (status, mime, data) = fetch(&app, host, &format!("{prefix}/site.webmanifest")).await;
        assert_eq!(status, 200);
        assert_eq!(mime, "application/manifest+json");
        let manifest: Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(
            manifest["icons"][0]["src"],
            format!("{prefix}/symbol-192.png")
        );
        assert_eq!(
            manifest["icons"][1]["src"],
            format!("{prefix}/symbol-512.png")
        );
        // The name readers see on the signup page, not the internal one ("Standard" for the first).
        let key = prefix.trim_start_matches("/c/");
        let settings = page(&app, host, &format!("/api/settings?kunde={key}")).await;
        let settings: Value = serde_json::from_str(&settings).unwrap();
        assert_ne!(manifest["name"], "Standard", "{host:?} {prefix}");
        assert_eq!(manifest["name"], settings["absender"], "{host:?} {prefix}");
    }
    assert_eq!(
        fetch(&app, Some("fremd.example.test"), "/favicon.ico")
            .await
            .0,
        404
    );

    // Every reader page of the domain names the symbol: app pages, unknown paths and server-written pages.
    let (s, v) = app
        .k_post(&chef, verein, "settings", json!({"signup_page": false}))
        .await;
    assert_eq!(s, 200, "{v}");
    for (host, path, prefix) in [
        (Some(PRAXIS_HOST), "/subscribe", ""),
        (Some(PRAXIS_HOST), "/confirm?token=x", ""),
        (Some(PRAXIS_HOST), "/unsubscribe?token=x", ""),
        (Some(PRAXIS_HOST), "/preregistration/confirm?token=x", ""),
        (Some(VEREIN_HOST), "/subscribe", ""),
        (Some(VEREIN_HOST), "/unsubscribe?token=x", ""),
        (None, "/subscribe", ""),
        (None, "/test-mail", ""),
        (None, "/c/beispielverein/subscribe", "/c/beispielverein"),
        (
            None,
            "/c/beispielverein/confirm?token=x",
            "/c/beispielverein",
        ),
    ] {
        let html = page(&app, host, path).await;
        for link in [
            format!(r#"rel="icon" href="{prefix}/favicon.ico""#),
            format!(r#"rel="apple-touch-icon" href="{prefix}/apple-touch-icon.png""#),
            format!(r#"rel="manifest" href="{prefix}/site.webmanifest""#),
        ] {
            assert!(html.contains(&link), "{host:?} {path}: {link}\n{html}");
        }
        assert!(!html.contains("/admin/icon"), "{path}");
    }
    // A page with a strict policy of its own still lets the browser load the icon.
    let r = app
        .http
        .get(format!("{}/subscribe", app.base))
        .header("host", VEREIN_HOST)
        .send()
        .await
        .unwrap();
    let csp = r.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("img-src 'self'"), "{csp}");
    // The administration keeps its own icon only.
    let admin_page = page(&app, None, "/admin").await;
    assert!(!admin_page.contains("site.webmanifest"), "{admin_page}");

    // Deleting the image from "Medien" asks first; removing the symbol brings the neutral mark back.
    let (s, detail) = app.v_get(&chef, &format!("media/{red}")).await;
    assert_eq!(s, 200);
    assert_eq!(detail["symbol"], true, "{detail}");
    let (s, v) = app
        .v_post(&chef, &format!("media/{red}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");
    let (s, v) = app
        .k_post(&chef, 1, "settings", json!({"symbol_media_id": ""}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert!(!is_colour(
        &icon(&app, Some(PRAXIS_HOST), "/favicon.ico").await,
        RED
    ));
}

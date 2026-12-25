//! Link previews (OpenGraph, card 6E3E358F) against the running program: public pages carry title, description and
//! image with the newsletter's own domain; pages reached by a personal link show neutral data only.

use super::*;

const HOST: &str = "news.beispielverein.example.test";

/// Uploads a small PNG to the newsletter's "Medien"; returns the medium's id.
async fn upload(app: &App, w: &Verwalter, customer: u64, name: &str, width: u32) -> u64 {
    use base64::Engine;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(width, 64, image::Rgba([0, 84, 163, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let (status, v) = app
        .k_post(
            w,
            customer,
            "media",
            json!({"filename": name, "data": data, "alt_text": "Beispielbild"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    v["medium"]["id"]
        .as_u64()
        .or_else(|| v["id"].as_u64())
        .unwrap_or_else(|| panic!("{v}"))
}

async fn page(app: &App, host: Option<&str>, path: &str) -> String {
    let mut request = app.http.get(format!("{}{path}", app.base));
    if let Some(host) = host {
        request = request.header("host", host);
    }
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), 200, "{path}");
    response.text().await.unwrap()
}

/// The `content` of the meta tag with this `property` or `name`, as written into the page.
fn meta<'a>(html: &'a str, key: &str) -> Option<&'a str> {
    let tag = html.split("<meta ").find(|t| {
        t.starts_with(&format!("property=\"{key}\"")) || t.starts_with(&format!("name=\"{key}\""))
    })?;
    tag.split_once("content=\"")?.1.split('"').next()
}

#[tokio::test]
async fn link_preview_on_public_and_personal_pages() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, v) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{v}");
    let verein = v["id"].as_u64().unwrap();
    let (s, v) = app
        .k_post(
            &chef,
            verein,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    newsletter::link_address::set_subdomain(&app.store, verein, HOST, chrono::Utc::now())
        .await
        .unwrap();

    // Without own values: name and logo of the newsletter; the logo under the newsletter's own domain.
    let html = page(&app, Some(HOST), "/subscribe").await;
    assert_eq!(meta(&html, "og:title"), Some("Beispielverein"), "{html}");
    assert_eq!(meta(&html, "og:description"), None, "{html}");
    assert_eq!(meta(&html, "og:image"), None, "{html}");
    assert_eq!(meta(&html, "og:type"), Some("website"), "{html}");
    assert_eq!(
        meta(&html, "og:url"),
        Some(format!("https://{HOST}/subscribe").as_str()),
        "{html}"
    );
    let logo = upload(&app, &chef, verein, "logo.png", 160).await;
    let (s, v) = app
        .k_post(
            &chef,
            verein,
            "settings",
            json!({"logo_media_id": logo.to_string()}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let html = page(&app, Some(HOST), "/subscribe").await;
    let image = meta(&html, "og:image").unwrap_or_else(|| panic!("{html}"));
    assert!(
        image.starts_with(&format!("https://{HOST}/media/")) && image.ends_with("/logo.jpg"),
        "{image}"
    );
    assert_eq!(meta(&html, "twitter:card"), Some("summary"), "{html}");
    // The image is reachable there.
    let path = image.trim_start_matches(&format!("https://{HOST}"));
    let r = app
        .http
        .get(format!("{}{path}", app.base))
        .header("host", HOST)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);

    // Own values, set in the administration; special characters stay inside their attribute.
    let picture = upload(&app, &chef, verein, "vorschau.png", 1200).await;
    let (s, v) = app
        .k_post(
            &chef,
            verein,
            "settings",
            json!({"share_title": "Neues \"aus\" dem <Verein> & mehr",
                   "share_description": "Termine und Berichte.",
                   "share_media_id": picture.to_string()}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let html = page(&app, Some(HOST), "/subscribe").await;
    let title = "Neues &quot;aus&quot; dem &lt;Verein&gt; &amp; mehr";
    assert_eq!(meta(&html, "og:title"), Some(title), "{html}");
    assert_eq!(
        meta(&html, "og:description"),
        Some("Termine und Berichte."),
        "{html}"
    );
    assert!(
        meta(&html, "og:image").unwrap().ends_with("/vorschau.jpg"),
        "{html}"
    );
    assert_eq!(
        meta(&html, "twitter:card"),
        Some("summary_large_image"),
        "{html}"
    );
    let (s, v) = app.customer_get(&chef, verein, "settings").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        v["link_preview"]["title"], "Neues \"aus\" dem <Verein> & mehr",
        "{v}"
    );
    assert_eq!(v["link_preview"]["domain"], HOST, "{v}");
    assert_eq!(v["eigene"]["share_media_id"], picture, "{v}");

    // The same on the system address under /c/…, still with the newsletter's domain.
    let html = page(&app, None, "/c/beispielverein/subscribe").await;
    assert_eq!(
        meta(&html, "og:url"),
        Some(format!("https://{HOST}/subscribe").as_str()),
        "{html}"
    );

    // Pages behind a personal link: name and logo only, never the own texts, an address or the token.
    let token = "PersonalToken123456";
    let mail = "leserin@example.test";
    for path in [
        "/confirm",
        "/unsubscribe",
        "/preregistration/confirm",
        "/preregistration/unsubscribe",
    ] {
        for (host, prefix) in [(Some(HOST), ""), (None, "/c/beispielverein")] {
            let url = format!("{prefix}{path}?token={token}&email={mail}");
            let html = page(&app, host, &url).await;
            assert_eq!(meta(&html, "og:title"), Some("Beispielverein"), "{html}");
            assert_eq!(meta(&html, "og:description"), None, "{html}");
            assert_eq!(meta(&html, "og:url"), None, "{html}");
            assert!(
                meta(&html, "og:image").unwrap().ends_with("/logo.jpg"),
                "{html}"
            );
            assert!(!html.contains(token) && !html.contains(mail), "{html}");
        }
    }

    // The first newsletter on the system address, also on its personal pages; never the internal default name.
    let html = page(&app, None, "/subscribe").await;
    let name = meta(&html, "og:title").unwrap_or_else(|| panic!("{html}"));
    assert!(!name.is_empty() && name != "Standard", "{name}");
    assert_eq!(
        meta(&html, "og:url"),
        Some(format!("{}/subscribe", app.base).as_str()),
        "{html}"
    );
    let html = page(&app, None, &format!("/confirm?token={token}")).await;
    assert_eq!(meta(&html, "og:title"), Some(name), "{html}");
    assert!(!html.contains(token), "{html}");

    // Too long, or an image of another newsletter: refused, nothing changes.
    for bad in [
        json!({"share_title": "x".repeat(101)}),
        json!({"share_description": "x".repeat(201)}),
        json!({"share_media_id": "999999"}),
    ] {
        let (s, v) = app.k_post(&chef, verein, "settings", bad).await;
        assert!(s == 409 || s == 422, "{s} {v}");
    }

    // Deleting the chosen image asks first and says what uses it; the page „Medien“ names the use.
    let (s, v) = app
        .k_post(&chef, verein, &format!("media/{picture}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["link_preview"], true, "{v}");
    let (s, v) = app
        .customer_get(&chef, verein, &format!("media/{picture}"))
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["link_preview"], true, "{v}");
    let (s, v) = app.customer_get(&chef, verein, "media").await;
    assert_eq!(s, 200, "{v}");
    let listed = |id: u64| {
        v["media"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap_or_else(|| panic!("{v}"))
            .clone()
    };
    assert_eq!(listed(picture)["link_preview"], true, "{v}");
    assert_eq!(listed(picture)["logo"], false, "{v}");
    assert_eq!(listed(logo)["logo"], true, "{v}");
    assert_eq!(listed(logo)["link_preview"], false, "{v}");
    assert_eq!(listed(logo)["symbol"], false, "{v}");

    // The assistant reads and changes the same values.
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "newsletter_settings_save",
        json!({"newsletter": "Beispielverein", "share_title": "Vom Assistenten", "share_description": ""}),
    );
    assert!(!err, "{text}");
    let (err, text, data) = mcp.werkzeug(
        "newsletter_settings",
        json!({"newsletter": "Beispielverein"}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["share_title"], "Vom Assistenten", "{data}");
    assert_eq!(data["share_media_id"], picture, "{data}");
    assert_eq!(data["link_preview"]["title"], "Vom Assistenten", "{data}");
    let html = page(&app, Some(HOST), "/subscribe").await;
    assert_eq!(meta(&html, "og:title"), Some("Vom Assistenten"), "{html}");
    assert_eq!(meta(&html, "og:description"), None, "{html}");
}

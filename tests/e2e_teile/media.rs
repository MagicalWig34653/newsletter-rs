//! Media of a customer (card C239C2E6, concept docs/konzept/media.md): upload, fixed link over the customer's
//! address, description, replace with the previous version, delete; the same through the MCP tools.

use super::*;
use base64::Engine;

const HOST: &str = "news.beispielpraxis.example.test";
const WARTEZIMMER: &str = "Blick ins neue Wartezimmer";

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn encoded(img: &image::DynamicImage, format: image::ImageFormat) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    img.write_to(&mut out, format).unwrap();
    out.into_inner()
}

/// PNG with a transparent left half.
fn transparent_png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(1600, 800, |x, _| {
        image::Rgba([0, 84, 163, if x < 800 { 0 } else { 255 }])
    });
    encoded(&img.into(), image::ImageFormat::Png)
}

fn solid(width: u32, height: u32) -> image::DynamicImage {
    image::RgbImage::from_pixel(width, height, image::Rgb([0, 84, 163])).into()
}

/// GIF with `frames` frames of noise: hardly compressible, so the size follows the pixels.
fn gif(width: u32, height: u32, frames: u32) -> Vec<u8> {
    let mut seed = 1u32;
    let mut out = vec![];
    {
        let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 30);
        for _ in 0..frames {
            let img = image::RgbaImage::from_fn(width, height, |_, _| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let v = (seed >> 16) as u8;
                image::Rgba([v, v.wrapping_mul(7), v.wrapping_mul(13), 255])
            });
            enc.encode_frame(image::Frame::new(img)).unwrap();
        }
    }
    out
}

fn path_of(link: &str) -> String {
    url::Url::parse(link).unwrap().path().to_string()
}

impl App {
    async fn upload(&self, w: &Verwalter, filename: &str, data: &[u8], alt: &str) -> (u16, Value) {
        self.k_post(
            w,
            1,
            "media",
            json!({"filename": filename, "data": b64(data), "alt_text": alt}),
        )
        .await
    }

    async fn audit_actions(&self) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, actor FROM audit_log WHERE object_type = 'media' ORDER BY id",
        )
        .fetch_all(self.store.pool())
        .await
        .unwrap()
    }

    /// Customer 1 gets its own subdomain: media links must use it.
    async fn own_address(&self) {
        sqlx::query("UPDATE mandanten SET link_mode = 'subdomain', link_url = ? WHERE id = 1")
            .bind(format!("https://{HOST}"))
            .execute(self.store.pool())
            .await
            .unwrap();
    }

    pub(crate) async fn mail_html(&self, id: &str) -> String {
        let m: Value = self
            .http
            .get(format!("{}/api/v1/message/{id}", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        m["HTML"].as_str().unwrap().to_string()
    }

    /// Image as the reader gets it: status, content type, bytes.
    async fn fetch(&self, url: &str) -> (u16, String, Vec<u8>) {
        let r = self.http.get(url).send().await.unwrap();
        let status = r.status().as_u16();
        let kind = r
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        (status, kind, r.bytes().await.unwrap().to_vec())
    }
}

fn size(data: &[u8]) -> (u32, u32) {
    let img = image::load_from_memory(data).unwrap();
    (img.width(), img.height())
}

#[tokio::test(flavor = "multi_thread")]
async fn md_upload_is_reduced_and_served_over_the_customer_subdomain() {
    let app = start().await;
    app.own_address().await;
    let chef = app.verwalter(&["Verwaltung"]).await;

    let photo = handyfoto();
    let (s, m) = app.upload(&chef, "Wartezimmer Neu.JPG", &photo, "").await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(m["filename"], "wartezimmer-neu.jpg", "{m}");
    assert_eq!(m["mime"], "image/jpeg");
    assert_eq!(
        (m["width"].as_u64(), m["height"].as_u64()),
        (Some(1200), Some(1800))
    );
    assert_eq!(m["original_bytes"].as_u64(), Some(photo.len() as u64));
    // What the upload did, as the dialog shows it: before (turned by Exif) and after.
    assert_eq!(
        m["original"],
        serde_json::json!({"bytes": photo.len(), "width": 1600, "height": 2400, "format": "JPEG"}),
        "{m}"
    );
    assert!(m["bytes"].as_u64().unwrap() < photo.len() as u64 * 2);
    assert_eq!(m["alt_text"], "");
    let link = m["link"].as_str().unwrap();
    assert!(
        link.starts_with(&format!("https://{HOST}/media/")),
        "{link}"
    );
    assert!(link.ends_with("/wartezimmer-neu.jpg"), "{link}");

    // Over the customer's own subdomain: reduced, without Exif, kept one day.
    let r = app
        .http
        .get(format!("{}{}", app.base, path_of(link)))
        .header("host", HOST)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "image/jpeg");
    assert_eq!(r.headers()["cache-control"], "public, max-age=86400");
    let data = r.bytes().await.unwrap();
    assert_eq!(size(&data), (1200, 1800));
    let raw = String::from_utf8_lossy(&data);
    assert!(
        !raw.contains("Exif") && !raw.contains("GEHEIMORT"),
        "Exif in image"
    );
    // The thumbnail of the administration comes from the own origin (CSP: img-src 'self').
    let preview = m["preview"].as_str().unwrap();
    assert!(preview.starts_with("/media/"), "{preview}");
    assert_eq!(app.fetch(&format!("{}{preview}", app.base)).await.0, 200);

    // Transparent PNG stays PNG; opaque PNG and WebP become JPEG.
    for (name, data, mime, ext) in [
        ("logo.png", transparent_png(), "image/png", ".png"),
        (
            "plakat.png",
            encoded(&solid(900, 600), image::ImageFormat::Png),
            "image/jpeg",
            ".jpg",
        ),
        (
            "team.webp",
            encoded(&solid(900, 600), image::ImageFormat::WebP),
            "image/jpeg",
            ".jpg",
        ),
    ] {
        let (s, m) = app.upload(&chef, name, &data, WARTEZIMMER).await;
        assert_eq!(s, 200, "{name}: {m}");
        assert_eq!(m["mime"], mime, "{name}");
        assert_eq!(
            m["original"]["format"],
            name.rsplit('.')
                .next()
                .unwrap()
                .to_uppercase()
                .replace("WEBP", "WebP"),
            "{name}: {m}"
        );
        assert!(m["filename"].as_str().unwrap().ends_with(ext), "{m}");
        assert_eq!(m["alt_text"], WARTEZIMMER);
    }

    // Small GIF stays as it is (animation); above 1 MB only the first picture is kept, and that is noted.
    let small = gif(200, 100, 3);
    let (s, m) = app.upload(&chef, "winken.gif", &small, "").await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(m["mime"], "image/gif");
    assert_eq!(m["original"]["format"], "GIF");
    assert_eq!(m["first_frame_only"], false);
    let (_, kind, data) = app
        .fetch(&format!("{}{}", app.base, m["preview"].as_str().unwrap()))
        .await;
    assert_eq!((kind.as_str(), data.len()), ("image/gif", small.len()));
    let big = gif(700, 700, 4);
    assert!(big.len() > 1024 * 1024, "{}", big.len());
    let (s, m) = app.upload(&chef, "feuerwerk.gif", &big, "").await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(m["mime"], "image/jpeg");
    assert_eq!(m["first_frame_only"], true);

    // Refused with a plain reason and, where possible, the way out.
    let heic = [b"\0\0\0\x18ftypheic\0\0\0\0mif1heic".as_slice(), &[0; 64]].concat();
    for (name, data, expected) in [
        ("foto.heic", heic, "Maximale Kompatibilität"),
        (
            "notiz.txt",
            b"kein Bild".to_vec(),
            "JPEG, PNG, GIF oder WebP",
        ),
        ("riesig.jpg", vec![0; 15 * 1024 * 1024 + 1], "15 MB"),
    ] {
        let (s, e) = app.upload(&chef, name, &data, "").await;
        assert_eq!(s, 400, "{name}: {e}");
        assert!(
            e["fehler"].as_str().unwrap().contains(expected),
            "{name}: {e}"
        );
    }
    let (s, e) = app
        .upload(&chef, "a.jpg", &handyfoto(), &"x".repeat(301))
        .await;
    assert_eq!(s, 400, "{e}");

    let (s, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(s, 200, "{list}");
    let media = list["media"].as_array().unwrap();
    assert_eq!(media.len(), 6, "{list}");
    assert_eq!(
        media[0]["filename"], "feuerwerk.jpg",
        "newest first: {list}"
    );
    let used: u64 = media.iter().map(|m| m["bytes"].as_u64().unwrap()).sum();
    assert_eq!(list["used_bytes"].as_u64(), Some(used), "{list}");
    assert_eq!(list["own_address"], true);

    let id = media[0]["id"].as_u64().unwrap();
    let (s, m) = app
        .k_post(
            &chef,
            1,
            &format!("media/{id}/alt-text"),
            json!({"alt_text": "Feuerwerk"}),
        )
        .await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(m["alt_text"], "Feuerwerk");
    let actions = app.audit_actions().await;
    assert_eq!(actions.iter().filter(|a| a.0 == "media.upload").count(), 6);
    assert_eq!(
        actions.last().unwrap(),
        &("media.alt_text".into(), "web".into())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn md_old_photos_move_to_media_and_their_links_keep_working() {
    let app = start().await;
    let token = "A".repeat(43);
    let jpeg = encoded(&solid(300, 200), image::ImageFormat::Jpeg);
    // A row as the previous image writes it (also after a way back to it).
    sqlx::query(
        "INSERT INTO fotos (mandant_id, token, breite, hoehe, daten, created_at) VALUES (1, ?, 300, 200, ?, UTC_TIMESTAMP(3))",
    )
    .bind(&token)
    .bind(&jpeg)
    .execute(app.store.pool())
    .await
    .unwrap();
    let second = start_with(Some(app.db.clone()), None, &[]).await;
    for url in [
        format!("{}/photos/{token}.jpg", second.base),
        format!("{}/media/{token}/anything.jpg", second.base),
    ] {
        let (status, kind, data) = second.fetch(&url).await;
        assert_eq!((status, kind.as_str()), (200, "image/jpeg"), "{url}");
        assert_eq!(data, jpeg);
    }
    let chef = second.verwalter(&["Verwaltung"]).await;
    let (_, list) = second.customer_get(&chef, 1, "media").await;
    let media = list["media"].as_array().unwrap();
    assert_eq!(media.len(), 1, "{list}");
    assert!(
        media[0]["filename"].as_str().unwrap().starts_with("foto-"),
        "{list}"
    );

    // Deleted stays deleted, also after the next start (the old row goes too).
    let id = media[0]["id"].as_u64().unwrap();
    let (s, a) = second
        .k_post(&chef, 1, &format!("media/{id}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{a}");
    let third = start_with(Some(app.db.clone()), None, &[]).await;
    assert_eq!(
        third
            .fetch(&format!("{}/photos/{token}.jpg", third.base))
            .await
            .0,
        404
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn md_replace_and_delete_ask_before_they_change_sent_mail() {
    let app = start().await;
    let storage = chat_ablage().await;
    app.foto_quellen(&storage).await;
    let tester = unique("medien-pruefer");
    app.pruefadressen(&tester).await;
    app.kontakt(&unique("medien-leser"), "subscribed").await;
    let chef = app.verwalter(&["Verwaltung"]).await;

    let mut mcp = app.mcp(&[]);
    let (err, text, sent_photo) = mcp.werkzeug(
        "media_upload",
        json!({"link": format!("{storage}/anhang/foto.jpg")}),
    );
    assert!(!err, "{text}");
    assert!(
        text.contains("Beschreibung"),
        "asks for a description: {text}"
    );
    let id = sent_photo["id"].as_u64().unwrap();
    let url = sent_photo["url"].as_str().unwrap().to_string();
    assert!(url.starts_with(&format!("{}/media/", app.base)), "{url}");

    // The test mail shows the linked image.
    let subject = format!("Mit Bild {}", &tester[15..21]);
    let (err, text, draft) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": "Neu bei uns.",
               "html": format!("<p>Neu.</p>{}", sent_photo["html"].as_str().unwrap())}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": draft["id"]}));
    assert!(!err, "{text}");
    let test = app.mail_id(&tester, &format!("[Test] {subject}")).await;
    assert!(app.mail_html(&test).await.contains(&url));
    let (status, _, shown) = app.fetch(&url).await;
    assert_eq!((status, size(&shown)), (200, (1200, 1800)));
    let code = code_aus(&app.mail_text(&test).await);
    let (err, text, _) = mcp.werkzeug(
        "freigeben",
        json!({"id": draft["id"], "freigabe_code": code}),
    );
    assert!(!err, "{text}");

    // Replace: refused without confirm, names the mail; HTTP and MCP say the same.
    let new = encoded(&solid(640, 320), image::ImageFormat::Jpeg);
    let replace = json!({"filename": "anders.jpg", "data": b64(&new)});
    let (s, e) = app
        .k_post(&chef, 1, &format!("media/{id}/replace"), replace.clone())
        .await;
    assert_eq!(s, 409, "{e}");
    assert_eq!(e["confirm_needed"], true);
    assert_eq!(e["used_in"][0]["subject"], subject.as_str(), "{e}");
    let (err, text, _) = mcp.werkzeug(
        "media_replace",
        json!({"id": id, "link": format!("{storage}/anhang/neu.jpg")}),
    );
    assert!(
        err && text.contains(&subject) && text.contains("confirm"),
        "{text}"
    );
    assert_eq!(app.fetch(&url).await.2, shown, "unchanged");

    // A file that cannot be used is refused at once, before anyone is asked about the sent mail.
    let heic = [&[0u8, 0, 0, 24][..], b"ftypheic", &[0u8; 64]].concat();
    let (s, e) = app
        .k_post(
            &chef,
            1,
            &format!("media/{id}/replace"),
            json!({"filename": "IMG_1.HEIC", "data": b64(&heic)}),
        )
        .await;
    assert_eq!(s, 400, "{e}");
    assert!(e["fehler"].as_str().unwrap_or("").contains("HEIC"), "{e}");
    assert!(e.get("confirm_needed").is_none(), "{e}");

    let mut confirmed = replace.clone();
    confirmed["confirm"] = json!(true);
    let (s, m) = app
        .k_post(&chef, 1, &format!("media/{id}/replace"), confirmed)
        .await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(
        size(&app.fetch(&url).await.2),
        (640, 320),
        "same link, new image"
    );
    assert_eq!(m["previous"]["width"], 1200, "{m}");
    assert!(m["previous"]["expires_at"].is_string(), "{m}");

    let (s, m) = app
        .k_post(&chef, 1, &format!("media/{id}/restore"), json!({}))
        .await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(app.fetch(&url).await.2, shown, "previous version back");
    assert_eq!(m["previous"]["width"], 640, "{m}");
    let (err, text, d) = mcp.werkzeug("media_restore_previous", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(d["width"], 640);

    // Previous versions are kept 30 days.
    sqlx::query("UPDATE media SET replaced_at = UTC_TIMESTAMP(3) - INTERVAL 31 DAY WHERE id = ?")
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();
    app.store
        .purge_previous_media(chrono::Utc::now())
        .await
        .unwrap();
    let (s, m) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
    assert_eq!(s, 200, "{m}");
    assert!(m["previous"].is_null(), "{m}");
    assert_eq!(m["used_in"][0]["subject"], subject.as_str(), "{m}");
    // The tiles say in how many newsletters an image appears.
    let (s, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(s, 200, "{list}");
    assert_eq!(list["media"][0]["uses"], 1, "{list}");
    let (s, e) = app
        .k_post(&chef, 1, &format!("media/{id}/restore"), json!({}))
        .await;
    assert_eq!(s, 400, "{e}");

    // Delete: refused without confirm.
    let (s, e) = app
        .k_post(&chef, 1, &format!("media/{id}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{e}");
    assert_eq!(e["used_in"][0]["subject"], subject.as_str(), "{e}");
    let (err, text, _) = mcp.werkzeug("media_delete", json!({"id": id}));
    assert!(
        err && text.contains(&subject) && text.contains("confirm"),
        "{text}"
    );
    let (err, text, _) = mcp.werkzeug("media_delete", json!({"id": id, "confirm": true}));
    assert!(!err, "{text}");
    assert_eq!(app.fetch(&url).await.0, 404);
    let (s, _) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
    assert_eq!(s, 404);

    // A draft with a replaced image needs a new test mail.
    let (err, text, other) = mcp.werkzeug(
        "media_upload",
        json!({"link": format!("{storage}/anhang/foto.jpg"), "alt_text": WARTEZIMMER}),
    );
    assert!(!err, "{text}");
    let subject = format!("Entwurf {}", &tester[15..21]);
    let (_, _, draft) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": "Bald.", "html": other["html"]}),
    );
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": draft["id"]}));
    assert!(!err, "{text}");
    let test = app.mail_id(&tester, &format!("[Test] {subject}")).await;
    let code = code_aus(&app.mail_text(&test).await);
    let (err, text, _) = mcp.werkzeug(
        "media_replace",
        json!({"id": other["id"], "link": format!("{storage}/anhang/neu.jpg")}),
    );
    assert!(!err, "drafts need no confirm: {text}");
    assert!(text.contains("Test-Mail"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "freigeben",
        json!({"id": draft["id"], "freigabe_code": code}),
    );
    assert!(err, "old test mail no longer counts: {text}");

    let (err, text, list) = mcp.werkzeug("media_list", json!({}));
    assert!(!err, "{text}");
    assert_eq!(list["media"].as_array().unwrap().len(), 1, "{list}");
    assert!(list["used_bytes"].as_u64().unwrap() > 0);
    let (err, text, d) = mcp.werkzeug(
        "media_update",
        json!({"id": other["id"], "alt_text": "Empfang"}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["alt_text"], "Empfang");
    let (_, _, d) = mcp.werkzeug("media_get", json!({"id": other["id"]}));
    assert_eq!(d["used_in"][0]["subject"], subject.as_str(), "{d}");

    let actions = app.audit_actions().await;
    for (action, actor) in [
        ("media.upload", "mcp"),
        ("media.replace", "web"),
        ("media.replace", "mcp"),
        ("media.restore", "web"),
        ("media.delete", "mcp"),
        ("media.alt_text", "mcp"),
    ] {
        assert!(
            actions.contains(&(action.into(), actor.into())),
            "{action} {actor}: {actions:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn md_without_the_edit_right_media_can_only_be_viewed() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, m) = app.upload(&chef, "a.jpg", &handyfoto(), "Empfang").await;
    assert_eq!(s, 200, "{m}");
    let id = m["id"].as_u64().unwrap();

    sqlx::query("INSERT INTO roles (name, description) VALUES ('Nur ansehen', '')")
        .execute(app.store.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO role_rights (role_id, `right`) SELECT id, 'versand.lesen' FROM roles WHERE name = 'Nur ansehen'",
    )
    .execute(app.store.pool())
    .await
    .unwrap();
    let viewer = app.verwalter(&["Nur ansehen"]).await;
    let (s, list) = app.customer_get(&viewer, 1, "media").await;
    assert_eq!(s, 200, "{list}");
    assert_eq!(list["media"][0]["link"], m["link"]);
    for (path, body) in [
        (
            "media".to_string(),
            json!({"filename": "b.jpg", "data": b64(&handyfoto())}),
        ),
        (
            format!("media/{id}/replace"),
            json!({"filename": "b.jpg", "data": b64(&handyfoto())}),
        ),
        (format!("media/{id}/alt-text"), json!({"alt_text": "x"})),
        (format!("media/{id}/restore"), json!({})),
        (format!("media/{id}/delete"), json!({"confirm": true})),
    ] {
        let (s, e) = app.k_post(&viewer, 1, &path, body).await;
        assert_eq!(s, 403, "{path}: {e}");
    }

    // Another customer does not see the medium.
    let other =
        newsletter::customer::create(&app.store, "Beispielverein", None, chrono::Utc::now())
            .await
            .unwrap();
    let (s, e) = app.customer_get(&chef, other, &format!("media/{id}")).await;
    assert!(s == 403 || s == 404, "{s}: {e}");
    let (s, e) = app
        .k_post(
            &chef,
            other,
            &format!("media/{id}/delete"),
            json!({"confirm": true}),
        )
        .await;
    assert!(s == 403 || s == 404, "{s}: {e}");
    assert_eq!(
        app.customer_get(&chef, 1, &format!("media/{id}")).await.0,
        200
    );
}

/// Card 18296090: fetches per medium and day, never per person.
#[tokio::test(flavor = "multi_thread")]
async fn md_fetches_are_counted_per_day_without_a_person() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, m) = app
        .upload(
            &chef,
            "wartezimmer.jpg",
            &encoded(&solid(640, 320), image::ImageFormat::Jpeg),
            "",
        )
        .await;
    assert_eq!(s, 200, "{m}");
    let id = m["id"].as_u64().unwrap();
    let link = format!("{}{}", app.base, path_of(m["link"].as_str().unwrap()));

    // Never fetched: the page says so instead of drawing zeros.
    let (s, d) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["fetches"]["total"], 0, "{d}");
    assert!(d["fetches"]["last_at"].is_null(), "{d}");
    assert_eq!(d["fetches"]["per_day"].as_array().unwrap().len(), 30, "{d}");

    // Two readers fetch the link; the thumbnail of the administration (`?v=`) and a missing file do not count.
    for _ in 0..2 {
        assert_eq!(app.fetch(&link).await.0, 200);
    }
    assert_eq!(app.fetch(&format!("{link}?v=1")).await.0, 200);
    let missing = format!("{}/media/{}/x.jpg", app.base, "Z".repeat(43));
    assert_eq!(app.fetch(&missing).await.0, 404);

    let (_, d) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
    assert_eq!(d["fetches"]["total"], 2, "{d}");
    assert!(d["fetches"]["last_at"].is_string(), "{d}");
    let today = d["fetches"]["per_day"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(today["count"], 2, "{d}");
    let (_, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(list["media"][0]["fetches_total"], 2, "{list}");

    // The old photo link counts for the same medium (a photo from before the library).
    let token = m["link"]
        .as_str()
        .unwrap()
        .split('/')
        .nth_back(1)
        .unwrap()
        .to_string();
    assert_eq!(
        app.fetch(&format!("{}/photos/{token}.jpg", app.base))
            .await
            .0,
        200
    );
    let (_, d) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
    assert_eq!(d["fetches"]["total"], 3, "{d}");

    // The assistant gets the same numbers.
    let mut mcp = app.mcp(&[]);
    let (err, text, g) = mcp.werkzeug("media_get", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(g["fetches"]["total"], 3, "{g}");
    let (_, _, l) = mcp.werkzeug("media_list", json!({}));
    assert_eq!(l["media"][0]["fetches_total"], 3, "{l}");

    // Nothing in the table points to a person: medium, day, number and the time of the last fetch.
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT COLUMN_NAME FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = DATABASE() \
         AND TABLE_NAME = 'media_fetches' ORDER BY ORDINAL_POSITION",
    )
    .fetch_all(app.store.pool())
    .await
    .unwrap();
    assert_eq!(columns, ["media_id", "day", "fetches", "last_at"]);

    // Deleting the medium takes its numbers along.
    let (s, _) = app
        .k_post(&chef, 1, &format!("media/{id}/delete"), json!({}))
        .await;
    assert_eq!(s, 200);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM media_fetches")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
}

/// Replace and way back are all or nothing (card C239C2E6): an abort in the middle and calls at the same time leave
/// picture and previous version whole.
#[tokio::test(flavor = "multi_thread")]
async fn md_replace_and_restore_survive_an_abort_and_parallel_calls() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let jpeg = |width| encoded(&solid(width, 100), image::ImageFormat::Jpeg);
    let (s, m) = app.upload(&chef, "praxis.jpg", &jpeg(300), "Praxis").await;
    assert_eq!(s, 200, "{m}");
    let id = m["id"].as_u64().unwrap();
    let url = format!("{}{}", app.base, path_of(m["link"].as_str().unwrap()));
    let call = async |action: &str, body: Value| {
        app.k_post(&chef, 1, &format!("media/{id}/{action}"), body)
            .await
    };
    let new = |width| json!({"filename": "neu.jpg", "data": b64(&jpeg(width))});
    // Width of the served picture and of the previous version.
    let state = async || {
        let (s, m) = app.customer_get(&chef, 1, &format!("media/{id}")).await;
        assert_eq!(s, 200, "{m}");
        let served = size(&app.fetch(&url).await.2).0;
        assert_eq!(m["width"], served, "{m}");
        (served as u64, m["previous"]["width"].as_u64().unwrap())
    };
    assert_eq!(call("replace", new(400)).await.0, 200);
    assert_eq!(state().await, (400, 300));

    sqlx::raw_sql(
        "CREATE TRIGGER abort_media BEFORE UPDATE ON media FOR EACH ROW \
         BEGIN IF NOT (NEW.replaced_at <=> OLD.replaced_at) THEN \
         SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'abort'; END IF; END",
    )
    .execute(app.store.pool())
    .await
    .unwrap();
    assert_eq!(call("replace", new(500)).await.0, 503);
    assert_eq!(state().await, (400, 300), "aborted replace");
    assert_eq!(call("restore", json!({})).await.0, 503);
    assert_eq!(state().await, (400, 300), "aborted way back");
    sqlx::raw_sql("DROP TRIGGER abort_media")
        .execute(app.store.pool())
        .await
        .unwrap();

    for round in 0..5 {
        let before = state().await;
        let (a, b) = tokio::join!(call("restore", json!({})), call("restore", json!({})));
        assert_eq!((a.0, b.0), (200, 200), "{a:?} {b:?}");
        assert_eq!(state().await, before, "two ways back, round {round}");
        let (x, y) = (600 + 2 * round, 601 + 2 * round);
        let (a, b) = tokio::join!(call("replace", new(x)), call("replace", new(y)));
        assert_eq!((a.0, b.0), (200, 200), "{a:?} {b:?}");
        let after = state().await;
        assert!(
            after == (u64::from(x), u64::from(y)) || after == (u64::from(y), u64::from(x)),
            "two new files, round {round}: {after:?}"
        );
    }
}

/// The mail in Mailpit: its HTML and how many files (attached or inside) it carries.
async fn mail_with_files(app: &App, id: &str) -> (String, usize) {
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{id}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let files = ["Attachments", "Inline"]
        .iter()
        .map(|k| m[*k].as_array().map_or(0, Vec::len))
        .sum();
    (m["HTML"].as_str().unwrap().to_string(), files)
}

/// Card 72C5B292: a PDF is kept unchanged, gets a fixed link over the customer's address and is linked, never
/// attached.
#[tokio::test(flavor = "multi_thread")]
async fn md_pdf_is_kept_unchanged_and_linked_in_the_mail_never_attached() {
    let app = start().await;
    app.own_address().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("pdf-reader"), "subscribed").await;

    let pdf = example_pdf("Sommerfest");
    let (s, m) = app.upload(&chef, "Flyer Sommer.PDF", &pdf, "").await;
    assert_eq!(s, 200, "{m}");
    assert_eq!(m["mime"], "application/pdf", "{m}");
    assert_eq!(m["filename"], "flyer-sommer.pdf", "{m}");
    assert_eq!(m["bytes"].as_u64(), Some(pdf.len() as u64), "{m}");
    let link = m["link"].as_str().unwrap().to_string();
    assert!(
        link.starts_with(&format!("https://{HOST}/media/")),
        "{link}"
    );
    // What goes into a draft: the system address, replaced by the customer's when sending.
    let url = m["url"].as_str().unwrap().to_string();
    assert!(url.starts_with(&format!("{}/media/", app.base)), "{url}");

    let r = app
        .http
        .get(format!("{}{}", app.base, path_of(&link)))
        .header("host", HOST)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "application/pdf");
    assert_eq!(r.bytes().await.unwrap().to_vec(), pdf, "byte for byte");

    // Exactly 15 MB is accepted, one byte more and anything that is no PDF are refused.
    let mut full = pdf.clone();
    full.resize(15 * 1024 * 1024, b' ');
    let (s, big) = app.upload(&chef, "gross.pdf", &full, "").await;
    assert_eq!(s, 200, "{big}");
    assert_eq!(
        app.fetch(&format!("{}{}", app.base, big["preview"].as_str().unwrap()))
            .await
            .2
            .len(),
        full.len()
    );
    full.push(b' ');
    for (name, data, expected) in [
        ("zu-gross.pdf", full, "15 MB"),
        ("notiz.pdf", b"kein PDF".to_vec(), "PDF"),
        (
            "seite.pdf",
            b"<html><body>%PDF-</body></html>".to_vec(),
            "PDF",
        ),
    ] {
        let (s, e) = app.upload(&chef, name, &data, "").await;
        assert_eq!(s, 400, "{name}: {e}");
        assert!(e["fehler"].as_str().unwrap().contains(expected), "{e}");
    }

    // Linked from a text block and a button.
    let subject = unique("Sommerfest");
    let blocks = json!([
        {"type": "text", "text": format!("Alles dazu steht [im Flyer]({url}).")},
        {"type": "button", "label": "Flyer ansehen", "url": url},
    ]);
    let id = app
        .ok_post(
            &chef,
            "campaigns",
            json!({"betreff": subject, "text": "", "blocks": blocks}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    app.ok_post(&chef, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    let (html, files) = mail_with_files(&app, &mail).await;
    assert_eq!(files, 0, "a PDF is never attached");
    assert_eq!(
        html.matches(&format!("href=\"{link}\"")).count(),
        2,
        "{html}"
    );
    let (_, detail) = app
        .customer_get(&chef, 1, &format!("media/{}", m["id"]))
        .await;
    assert_eq!(
        detail["used_in"][0]["subject"],
        subject.as_str(),
        "{detail}"
    );

    // The audit log speaks of a file, not of a picture.
    let (s, log) = app.customer_get(&chef, 1, "audit-log?").await;
    assert_eq!(s, 200, "{log}");
    let log = log["entries"].to_string();
    assert!(log.contains("Datei hochgeladen"), "{log}");
    assert!(!log.contains("Bild hochgeladen"), "{log}");

    // A PDF is no picture: not in an image block, not as logo, and hand-written cid: does not attach it.
    let (s, e) = app
        .v_post(
            &chef,
            "campaigns",
            json!({"betreff": "Bild", "text": "", "blocks": [{"type": "image", "media": m["id"], "embed": true}]}),
        )
        .await;
    assert_eq!(s, 422, "{e}");
    let token = url.rsplit('/').nth(1).unwrap();
    let cid = unique("cid");
    let draft = app
        .ok_post(
            &chef,
            "campaigns",
            json!({"betreff": cid, "text": "x", "html": format!("<p><a href=\"cid:media-{token}@newsletter\">x</a></p>")}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    app.ok_post(&chef, &format!("campaigns/{draft}/test"), json!({}))
        .await;
    let mail = app.mail_id(&chef.email, &format!("[Test] {cid}")).await;
    assert_eq!(mail_with_files(&app, &mail).await.1, 0);

    // Replacing keeps the link; only a PDF can take the place of a PDF, only a picture that of a picture.
    let replace = |data: &[u8]| json!({"filename": "neu", "data": b64(data), "confirm": true});
    let path = format!("media/{}/replace", m["id"]);
    let (s, e) = app.k_post(&chef, 1, &path, replace(&handyfoto())).await;
    assert_eq!(s, 400, "{e}");
    let (_, photo) = app.upload(&chef, "a.jpg", &handyfoto(), "Empfang").await;
    let (s, e) = app
        .k_post(
            &chef,
            1,
            &format!("media/{}/replace", photo["id"]),
            replace(&pdf),
        )
        .await;
    assert_eq!(s, 400, "{e}");
    let newer = example_pdf("Herbstfest");
    let (s, n) = app.k_post(&chef, 1, &path, replace(&newer)).await;
    assert_eq!(s, 200, "{n}");
    assert_eq!(n["link"], m["link"]);
    assert_eq!(app.fetch(&url).await.2, newer);
}

/// Card 72C5B292: the same through the assistant.
#[tokio::test(flavor = "multi_thread")]
async fn md_pdf_through_the_assistant_is_linked_never_attached() {
    let app = start().await;
    let storage = chat_ablage().await;
    app.foto_quellen(&storage).await;
    let tester = unique("pdf-tester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);

    let (err, text, pdf) = mcp.werkzeug(
        "media_upload",
        json!({"link": format!("{storage}/anhang/flyer.pdf")}),
    );
    assert!(!err, "{text}");
    assert_eq!(pdf["mime"], "application/pdf", "{pdf}");
    assert_eq!(pdf["filename"], "flyer.pdf", "{pdf}");
    assert!(!text.contains("Beschreibung"), "a PDF needs none: {text}");
    let url = pdf["url"].as_str().unwrap().to_string();
    assert_eq!(app.fetch(&url).await.2, example_pdf("Flyer"));
    let html = pdf["html"].as_str().unwrap();
    assert!(html.starts_with(&format!("<a href=\"{url}\">")), "{html}");
    let (err, text, _) = mcp.werkzeug(
        "media_upload",
        json!({"link": format!("{storage}/anhang/notiz.txt")}),
    );
    assert!(err && text.contains("PDF"), "{text}");

    let subject = unique("Aushang");
    let (err, text, draft) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "blocks": [{"type": "button", "label": "Aushang ansehen", "url": url}]}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": draft["id"]}));
    assert!(!err, "{text}");
    let mail = app.mail_id(&tester, &format!("[Test] {subject}")).await;
    let (html, files) = mail_with_files(&app, &mail).await;
    assert_eq!(files, 0);
    assert!(html.contains(&format!("href=\"{url}\"")), "{html}");
    let (err, text, list) = mcp.werkzeug("media_list", json!({}));
    assert!(!err && text.contains("(PDF, "), "{text}");
    assert_eq!(list["media"].as_array().unwrap().len(), 1, "{list}");
}

/// A PDF of exactly `bytes` bytes (stored unchanged, so the size of a medium is known).
fn pdf_of(bytes: usize) -> Vec<u8> {
    let mut data = b"%PDF-1.4\n".to_vec();
    data.resize(bytes, b' ');
    data
}

/// Card 18296090: storage per newsletter with a limit; only who manages all newsletters changes it.
#[tokio::test(flavor = "multi_thread")]
async fn md_storage_limit_blocks_uploads_and_only_the_operator_changes_it() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(s, 200, "{list}");
    assert_eq!(list["storage_limit_bytes"], 500_000_000u64, "{list}");

    // Who does not manage all newsletters cannot change the limit, neither here nor through the assistant.
    let staff = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET superadmin = 0 WHERE email = ?")
        .bind(&staff.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let name = app.store.customer().await.unwrap().name;
    let change = json!({"name": name, "storage_limit_mb": 2});
    let (s, v) = app.k_post(&staff, 1, "customers/1", change.clone()).await;
    assert_eq!(s, 403, "{v}");
    let token = app.assistant_token(&staff.email).await;
    let (err, text, _) = app
        .tool(
            &token,
            "newsletter_settings_save",
            json!({"storage_limit_mb": 2}),
        )
        .await;
    assert!(err && text.contains("alle Newsletter"), "{text}");

    let (s, v) = app.k_post(&chef, 1, "customers/1", change).await;
    assert_eq!(s, 200, "{v}");
    for wrong in [0, 1_000_001] {
        let (s, v) = app
            .k_post(
                &chef,
                1,
                "customers/1",
                json!({"name": name, "storage_limit_mb": wrong}),
            )
            .await;
        assert_eq!(s, 422, "{v}");
        assert_eq!(v["field"], "storage_limit_mb", "{v}");
    }
    let (_, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(list["storage_limit_bytes"], 2_000_000u64, "{list}");

    // 1.5 of 2 MB are fine, a second file of that size does not fit and stores nothing.
    let (s, m) = app
        .upload(&chef, "preise.pdf", &pdf_of(1_500_000), "")
        .await;
    assert_eq!(s, 200, "{m}");
    let id = m["id"].as_u64().unwrap();
    let (s, v) = app.upload(&chef, "zweite.pdf", &pdf_of(600_000), "").await;
    assert_eq!(s, 400, "{v}");
    let message = v["fehler"].as_str().unwrap();
    assert!(
        message.contains("passt nicht mehr") && message.contains("Löschen Sie"),
        "{message}"
    );
    let (_, list) = app.customer_get(&chef, 1, "media").await;
    assert_eq!(list["media"].as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list["used_bytes"], 1_500_000u64, "{list}");

    // Replacing counts the kept previous version; a smaller file that makes it fit goes through.
    let replace = format!("media/{id}/replace");
    let file =
        |size| json!({"filename": "preise.pdf", "data": b64(&pdf_of(size)), "confirm": true});
    let (s, v) = app.k_post(&chef, 1, &replace, file(900_000)).await;
    assert_eq!(s, 400, "{v}");
    let (s, v) = app.k_post(&chef, 1, &replace, file(400_000)).await;
    assert_eq!(s, 200, "{v}");

    // Full to the last byte: nothing more, also through the assistant, with the same sentence.
    let (s, v) = app.upload(&chef, "rest.pdf", &pdf_of(100_000), "").await;
    assert_eq!(s, 200, "{v}");
    // Never replaced yet: replacing it keeps one more version, so it cannot free space.
    let rest = v["id"].as_u64().unwrap();
    let (s, v) = app.upload(&chef, "eins.pdf", &pdf_of(100), "").await;
    assert_eq!(s, 400, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("Speicher ist voll"),
        "{v}"
    );
    let chef_token = app.assistant_token(&chef.email).await;
    let (err, text, data) = app.tool(&chef_token, "media_list", json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(data["used_bytes"], 2_000_000u64, "{data}");
    assert_eq!(data["storage_limit_bytes"], 2_000_000u64, "{data}");
    let (err, text, data) = app.tool(&chef_token, "media_get", json!({"id": id})).await;
    assert!(!err, "{text}");
    assert_eq!(data["storage_limit_bytes"], 2_000_000u64, "{data}");

    // Uploading and replacing through the assistant are refused too and change nothing.
    let chat = chat_ablage().await;
    app.foto_quellen(&chat).await;
    let mut mcp = app.mcp(&[]);
    let link = format!("{chat}/anhang/flyer.pdf");
    for (tool, args) in [
        ("media_upload", json!({"link": link})),
        (
            "media_replace",
            json!({"id": rest, "link": link, "confirm": true}),
        ),
    ] {
        let (err, text, _) = mcp.werkzeug(tool, args);
        assert!(
            err && text.contains("Speicher ist voll") && text.contains("Gibt es keine"),
            "{tool}: {text}"
        );
    }
    let (_, _, data) = app.tool(&chef_token, "media_list", json!({})).await;
    assert_eq!(data["used_bytes"], 2_000_000u64, "{data}");

    // The assistant of the operator raises the limit; then it fits again.
    let (err, text, _) = app
        .tool(
            &chef_token,
            "newsletter_settings_save",
            json!({"storage_limit_mb": 3}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, text, data) = app
        .tool(&chef_token, "newsletter_settings", json!({}))
        .await;
    assert!(!err && data["storage_limit_mb"] == 3, "{text} {data}");
    let (s, v) = app.upload(&chef, "eins.pdf", &pdf_of(100), "").await;
    assert_eq!(s, 200, "{v}");
}

/// Two uploads at the same time do not both slip past the limit.
#[tokio::test(flavor = "multi_thread")]
async fn md_parallel_uploads_stay_within_the_storage_limit() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE mandanten SET storage_limit_mb = 1 WHERE id = 1")
        .execute(app.store.pool())
        .await
        .unwrap();
    let pdf = pdf_of(600_000);
    let (a, b, c, d) = tokio::join!(
        app.upload(&chef, "a.pdf", &pdf, ""),
        app.upload(&chef, "b.pdf", &pdf, ""),
        app.upload(&chef, "c.pdf", &pdf, ""),
        app.upload(&chef, "d.pdf", &pdf, "")
    );
    let stored = [a.0, b.0, c.0, d.0].iter().filter(|s| **s == 200).count();
    assert_eq!(stored, 1, "{} {} {} {}", a.1, b.1, c.1, d.1);
}

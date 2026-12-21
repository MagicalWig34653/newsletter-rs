//! The storage layer of the media (card C239C2E6): the bytes of an image are only read and written through
//! `MediaStorage`, the implementation here is the database. A later implementation (S3) changes no link, because
//! the link is made from the token and the file name.

use chrono::Utc;
use newsletter::media::storage::{MediaStorage, Slot};
use newsletter::rechte::Umfang;
use newsletter::store::testdb;

/// A small picture with the given color, as PNG with a transparent corner (so it stays PNG).
fn picture(shade: u8) -> Vec<u8> {
    let mut img = image::RgbaImage::from_pixel(40, 30, image::Rgba([shade, 80, 160, 255]));
    img.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    let mut out = Vec::new();
    image::DynamicImage::from(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

#[tokio::test]
async fn bytes_go_through_the_storage_layer() {
    let st = testdb::fresh().await;
    let storage = st.media_storage();
    let now = Utc::now();

    // Upload: the size on the medium is the size of what the storage holds.
    let m = st
        .add_medium("one.png", picture(10), "", now)
        .await
        .unwrap();
    let current = storage.read(m.id, Slot::Current).await.unwrap().unwrap();
    assert_eq!(m.bytes, current.len() as i64);
    assert_eq!(storage.read(m.id, Slot::Previous).await.unwrap(), None);
    assert_eq!(st.media_bytes().await.unwrap(), current.len() as i64);
    let served = st.public_medium(&m.token).await.unwrap().unwrap();
    assert_eq!(
        (served.0.as_str(), served.1.clone()),
        ("image/png", current.clone())
    );

    // Replace: the old bytes are the previous version, the new ones the current.
    let r = st
        .replace_medium(m.id, picture(200), true, &Umfang::Alle, now)
        .await
        .unwrap();
    let replaced = storage.read(m.id, Slot::Current).await.unwrap().unwrap();
    assert_ne!(replaced, current);
    assert_eq!(
        storage.read(m.id, Slot::Previous).await.unwrap(),
        Some(current.clone())
    );
    assert_eq!(r.bytes, replaced.len() as i64);
    assert_eq!(r.previous_bytes, Some(current.len() as i64));
    assert_eq!(
        st.media_bytes().await.unwrap(),
        (replaced.len() + current.len()) as i64
    );

    // Way back: both swap.
    let back = st.restore_medium(m.id, &Umfang::Alle, now).await.unwrap();
    assert_eq!(
        storage.read(m.id, Slot::Current).await.unwrap(),
        Some(current.clone())
    );
    assert_eq!(
        storage.read(m.id, Slot::Previous).await.unwrap(),
        Some(replaced.clone())
    );
    assert_eq!(back.bytes, current.len() as i64);

    // After 30 days the previous version goes, the current one stays.
    assert_eq!(
        st.purge_previous_media(now + chrono::Duration::days(31))
            .await
            .unwrap(),
        1
    );
    assert_eq!(storage.read(m.id, Slot::Previous).await.unwrap(), None);
    assert_eq!(
        storage.read(m.id, Slot::Current).await.unwrap(),
        Some(current)
    );
    assert_eq!(st.medium(m.id).await.unwrap().previous_bytes, None);

    // Delete: nothing is left to read.
    st.delete_medium(m.id, true, &Umfang::Alle).await.unwrap();
    assert_eq!(storage.read(m.id, Slot::Current).await.unwrap(), None);
}

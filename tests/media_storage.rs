//! The storage layer of the media (card C239C2E6): the bytes of an image are only read and written through
//! `MediaStorage`, the implementation here is the database. A later implementation (S3) changes no link, because
//! the link is made from the token and the file name.

use chrono::Utc;
use newsletter::media::storage::{MediaStorage, Slot};
use newsletter::rechte::Umfang;
use newsletter::store::{Store, testdb};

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
    let mut conn = st.pool().acquire().await.unwrap();
    let now = Utc::now();

    // Upload: the size on the medium is the size of what the storage holds.
    let m = st
        .add_medium("one.png", picture(10), "", now)
        .await
        .unwrap();
    let current = storage
        .read(&mut conn, m.id, Slot::Current)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(m.bytes, current.len() as i64);
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Previous).await.unwrap(),
        None
    );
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
    let replaced = storage
        .read(&mut conn, m.id, Slot::Current)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(replaced, current);
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Previous).await.unwrap(),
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
        storage.read(&mut conn, m.id, Slot::Current).await.unwrap(),
        Some(current.clone())
    );
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Previous).await.unwrap(),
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
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Previous).await.unwrap(),
        None
    );
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Current).await.unwrap(),
        Some(current)
    );
    assert_eq!(st.medium(m.id).await.unwrap().previous_bytes, None);

    // Delete: nothing is left to read.
    st.delete_medium(m.id, true, &Umfang::Alle).await.unwrap();
    assert_eq!(
        storage.read(&mut conn, m.id, Slot::Current).await.unwrap(),
        None
    );
}

/// A picture that differs by its width, so bytes and details of two versions cannot be confused.
fn wide(width: u32) -> Vec<u8> {
    let mut img = image::RgbaImage::from_pixel(width, 30, image::Rgba([90, 80, 160, 255]));
    img.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    let mut out = Vec::new();
    image::DynamicImage::from(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

type Version = (Option<Vec<u8>>, Option<u32>, Option<i64>);

/// Current and previous version as stored. Panics when bytes and details of a version do not belong together.
async fn versions(st: &Store, id: u64) -> [Option<u32>; 2] {
    let current: Version =
        sqlx::query_as("SELECT data, width, CAST(bytes AS SIGNED) FROM media WHERE id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap();
    let previous: Version = sqlx::query_as(
        "SELECT previous_data, previous_width, CAST(previous_bytes AS SIGNED) FROM media WHERE id = ?",
    )
    .bind(id)
    .fetch_one(st.pool())
    .await
    .unwrap();
    [current, previous].map(|(data, width, bytes)| {
        assert_eq!(data.as_ref().map(|d| d.len() as i64), bytes, "size");
        let actual = data.map(|d| image::load_from_memory(&d).unwrap().width());
        assert_eq!(actual, width, "picture and width");
        width
    })
}

/// A medium of width 40 whose previous version has width 30.
async fn replaced_once(st: &Store) -> u64 {
    let now = Utc::now();
    let m = st.add_medium("one.png", wide(30), "", now).await.unwrap();
    st.replace_medium(m.id, wide(40), true, &Umfang::Alle, now)
        .await
        .unwrap();
    m.id
}

/// The statement that stores the details of a swap or replace fails, as if the process died right there.
async fn break_the_last_write(st: &Store) {
    sqlx::raw_sql(
        "CREATE TRIGGER abort_media BEFORE UPDATE ON media FOR EACH ROW \
         BEGIN IF NOT (NEW.replaced_at <=> OLD.replaced_at) THEN \
         SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'abort'; END IF; END",
    )
    .execute(st.pool())
    .await
    .unwrap();
}

#[tokio::test]
async fn aborted_replace_keeps_the_old_state() {
    let st = testdb::fresh().await;
    let id = replaced_once(&st).await;
    break_the_last_write(&st).await;
    let later = Utc::now() + chrono::Duration::seconds(5);
    assert!(
        st.replace_medium(id, wide(50), true, &Umfang::Alle, later)
            .await
            .is_err()
    );
    assert_eq!(versions(&st, id).await, [Some(40), Some(30)]);
}

#[tokio::test]
async fn aborted_restore_keeps_the_old_state() {
    let st = testdb::fresh().await;
    let id = replaced_once(&st).await;
    break_the_last_write(&st).await;
    let later = Utc::now() + chrono::Duration::seconds(5);
    assert!(st.restore_medium(id, &Umfang::Alle, later).await.is_err());
    assert_eq!(versions(&st, id).await, [Some(40), Some(30)]);
}

#[tokio::test]
async fn concurrent_replace_and_restore_never_lose_a_version() {
    let st = testdb::fresh().await;
    let id = replaced_once(&st).await;
    let now = Utc::now();
    for round in 0..15 {
        // Two ways back at once swap twice: everything is as before.
        let before = versions(&st, id).await;
        let (a, b) = tokio::join!(
            st.restore_medium(id, &Umfang::Alle, now),
            st.restore_medium(id, &Umfang::Alle, now)
        );
        a.unwrap();
        b.unwrap();
        assert_eq!(versions(&st, id).await, before, "restore, round {round}");
        // Two new files at once: one is current, the other the previous version.
        let (x, y) = (100 + 2 * round, 101 + 2 * round);
        let (a, b) = tokio::join!(
            st.replace_medium(id, wide(x), true, &Umfang::Alle, now),
            st.replace_medium(id, wide(y), true, &Umfang::Alle, now)
        );
        a.unwrap();
        b.unwrap();
        let mut after = versions(&st, id).await;
        after.sort();
        assert_eq!(after, [Some(x), Some(y)], "replace, round {round}");
    }
}

/// The daily purge must not drop the previous version a replace has just made.
#[tokio::test]
async fn purge_spares_a_version_replaced_meanwhile() {
    let st = testdb::fresh().await;
    let id = replaced_once(&st).await;
    // Another call holds the row, as a replace does, and renews the previous version before it lets go.
    let mut other = st.pool().begin().await.unwrap();
    sqlx::query("UPDATE media SET replaced_at = ? WHERE id = ?")
        .bind((Utc::now() + chrono::Duration::days(40)).naive_utc())
        .bind(id)
        .execute(&mut *other)
        .await
        .unwrap();
    let purge = tokio::spawn({
        let st = st.clone();
        async move {
            st.purge_previous_media(Utc::now() + chrono::Duration::days(31))
                .await
        }
    });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    other.commit().await.unwrap();
    purge.await.unwrap().unwrap();
    assert_eq!(versions(&st, id).await, [Some(40), Some(30)]);
}

/// After a way back the previous image writes pictures without their sizes; the next start stores them again.
#[tokio::test]
async fn start_repairs_sizes_written_by_an_older_image() {
    let url = testdb::fresh_url().await;
    let st = Store::connect(&url).await.unwrap();
    let id = replaced_once(&st).await;
    // What the older image does on replace: it knows nothing of `bytes` and `previous_bytes`.
    sqlx::query("UPDATE media SET bytes = 0, previous_bytes = NULL WHERE id = ?")
        .bind(id)
        .execute(st.pool())
        .await
        .unwrap();
    let st = Store::connect(&url).await.unwrap();
    assert_eq!(versions(&st, id).await, [Some(40), Some(30)]);
}

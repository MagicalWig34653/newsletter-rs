//! The files for the customer's website (way A, card 9BE7E000): `newsletter.php` and the PHP library as one ZIP,
//! offered in the administration so nobody needs the repository.

use std::io::Write;

/// The SDK as shipped in the image (`sdk/php`).
#[derive(rust_embed::RustEmbed)]
#[folder = "sdk/php/"]
#[include = "src/*.php"]
#[include = "src/Exception/*.php"]
#[include = "examples/newsletter.php"]
#[include = "README.md"]
#[include = "LICENSE"]
struct Sdk;

/// ZIP with `newsletter.php` at the top and the library under `newsletter-sdk/`, as the page expects it.
pub fn archive() -> Result<Vec<u8>, zip::result::ZipError> {
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut names: Vec<_> = Sdk::iter().collect();
    names.sort();
    for name in names {
        let Some(file) = Sdk::get(&name) else {
            continue;
        };
        let target = match name.as_ref() {
            "examples/newsletter.php" => "newsletter.php".to_string(),
            other => format!("newsletter-sdk/{other}"),
        };
        zip.start_file(target, options)?;
        zip.write_all(&file.data)?;
    }
    zip.finish()?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    /// The library stays MIT while the program is AGPL: the download has to carry its own licence text.
    #[test]
    fn download_carries_the_mit_license_of_the_library() {
        let zip = zip::ZipArchive::new(std::io::Cursor::new(super::archive().unwrap()));
        let mut zip = zip.unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(
            &mut zip.by_name("newsletter-sdk/LICENSE").unwrap(),
            &mut text,
        )
        .unwrap();
        assert!(text.starts_with("MIT License"), "{text}");
    }
}

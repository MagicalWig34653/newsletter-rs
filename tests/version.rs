//! One version number everywhere: the program reports `CARGO_PKG_VERSION` (`--version`, health check, assistant
//! access), so the frontend package and the newest section of the change list have to carry the same number.

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn json(path: &str) -> serde_json::Value {
    serde_json::from_str(&read(path)).unwrap()
}

#[test]
fn frontend_package_has_the_program_version() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(json("frontend/package.json")["version"], version);
    let lock = json("frontend/package-lock.json");
    assert_eq!(lock["version"], version);
    assert_eq!(lock["packages"][""]["version"], version);
}

#[test]
fn newest_change_list_section_has_the_program_version() {
    let changelog = read("CHANGELOG.md");
    // "## [Unveröffentlicht]" is not a version; the first numbered heading is the newest release.
    let newest = changelog
        .lines()
        .filter_map(|l| l.strip_prefix("## [")?.split_once(']'))
        .map(|(name, _)| name)
        .find(|name| name.starts_with(|c: char| c.is_ascii_digit()));
    assert_eq!(newest, Some(env!("CARGO_PKG_VERSION")));
}

//! Farben der Seiten: aus der konfigurierten Akzentfarbe werden Varianten für hell und dunkel
//! abgeleitet, die jeweils mindestens 4,5:1 Kontrast zum Hintergrund haben.

/// Liest `#rrggbb`.
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

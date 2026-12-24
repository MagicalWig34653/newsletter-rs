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

/// Farben für eine Akzentfarbe: jeweils Akzent, Akzent beim Überfahren und Schrift auf dem Akzent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub light: [String; 3],
    pub dark: [String; 3],
}

/// Kartenhintergrund hell und dunkel (wie im Stylesheet).
pub const LIGHT_BG: [u8; 3] = [0xff, 0xff, 0xff];
pub const DARK_BG: [u8; 3] = [0x1d, 0x24, 0x2b];

/// Relative Leuchtdichte nach WCAG 2.
pub fn luminance(c: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Kontrastverhältnis nach WCAG 2.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn mix(c: [u8; 3], to: [u8; 3], t: f64) -> [u8; 3] {
    let m = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
    [m(c[0], to[0]), m(c[1], to[1]), m(c[2], to[2])]
}

fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Mischt `c` schrittweise in Richtung `to`, bis alle Bedingungen erfüllt sind.
fn shift_until(c: [u8; 3], to: [u8; 3], ok: impl Fn([u8; 3]) -> bool) -> [u8; 3] {
    (0..=50)
        .map(|i| mix(c, to, f64::from(i) / 50.0))
        .find(|&x| ok(x))
        .unwrap_or(to)
}

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
/// Schrift auf dem Akzent im dunklen Modus.
const DARK_INK: [u8; 3] = [0x0a, 0x1a, 0x2c];

/// Leitet die Farben für hell und dunkel ab.
pub fn palette(accent: &str) -> Palette {
    let a = parse_hex(accent).unwrap_or([0x00, 0x54, 0xa3]);
    // Hell: weiße Schrift auf dem Akzent, Akzent als Text auf weißem Grund; bei Bedarf abdunkeln.
    let ok_light = |x| contrast(x, LIGHT_BG) >= 4.5 && contrast(x, WHITE) >= 4.5;
    let light = shift_until(a, BLACK, ok_light);
    let light_hover = shift_until(mix(light, BLACK, 0.2), BLACK, ok_light);
    // Dunkel: dunkle Schrift auf dem Akzent, Akzent als Text auf dunklem Grund; bei Bedarf aufhellen.
    let ok_dark = |x| contrast(x, DARK_BG) >= 4.5 && contrast(x, DARK_INK) >= 4.5;
    let dark = shift_until(a, WHITE, ok_dark);
    let dark_hover = shift_until(mix(dark, WHITE, 0.25), WHITE, ok_dark);
    Palette {
        light: [to_hex(light), to_hex(light_hover), to_hex(WHITE)],
        dark: [to_hex(dark), to_hex(dark_hover), to_hex(DARK_INK)],
    }
}

/// Font choice of a newsletter. Every stack ends in a family each mail program knows.
pub const FONTS: [&str; 3] = ["sans", "serif", "verdana"];

/// Stack used in mails; `None` or unknown: the one mails always had.
pub fn mail_font(font: Option<&str>) -> &'static str {
    match font {
        Some("serif") => "Georgia,'Times New Roman',serif",
        Some("verdana") => "Verdana,Geneva,sans-serif",
        _ => crate::mail_blocks::FONT,
    }
}

/// Stylesheet of the reader pages: the colours, and the font only if one is chosen (otherwise the page's own).
pub fn reader_css(accent: &str, font: Option<&str>) -> String {
    let mut out = css(accent);
    if matches!(font, Some("serif" | "verdana")) {
        out.push_str(&format!(":root {{ --font-sans: {}; }}\n", mail_font(font)));
    }
    out
}

/// Stylesheet mit den abgeleiteten Farben als CSS-Variablen.
pub fn css(accent: &str) -> String {
    let p = palette(accent);
    let vars = |s: &[String; 3]| {
        format!(
            "--akzent: {}; --akzent-hover: {}; --auf-akzent: {};",
            s[0], s[1], s[2]
        )
    };
    format!(
        ":root {{ {} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {} }} }}\n",
        vars(&p.light),
        vars(&p.dark)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> [u8; 3] {
        parse_hex(s).unwrap()
    }

    #[test]
    fn kontrast_bekannte_werte() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast(hex("#0054a3"), LIGHT_BG) - 7.6).abs() < 0.2);
    }

    #[test]
    fn standardfarbe_bleibt_im_hellen_modus() {
        let p = palette("#0054a3");
        assert_eq!(p.light[0], "#0054a3");
        assert_eq!(p.light[2], "#ffffff");
    }

    #[test]
    fn alle_farben_haben_genug_kontrast() {
        for a in [
            "#0054a3", "#ffff00", "#000000", "#ffffff", "#e30613", "#7ab6ff", "#00a650", "#808080",
        ] {
            let p = palette(a);
            for (mode, set, bg) in [("hell", &p.light, LIGHT_BG), ("dunkel", &p.dark, DARK_BG)] {
                let akz = hex(&set[0]);
                let hov = hex(&set[1]);
                let auf = hex(&set[2]);
                assert!(
                    contrast(akz, bg) >= 4.5,
                    "{a} {mode}: Akzent {} auf Hintergrund",
                    set[0]
                );
                assert!(
                    contrast(akz, auf) >= 4.5,
                    "{a} {mode}: Schrift {} auf Akzent {}",
                    set[2],
                    set[0]
                );
                assert!(
                    contrast(hov, auf) >= 4.5,
                    "{a} {mode}: Schrift auf Hover {}",
                    set[1]
                );
                assert!(
                    contrast(hov, bg) >= 4.5,
                    "{a} {mode}: Hover {} auf Hintergrund",
                    set[1]
                );
            }
        }
    }

    #[test]
    fn font_only_changes_pages_when_chosen() {
        assert_eq!(reader_css("#0054a3", None), css("#0054a3"));
        assert_eq!(reader_css("#0054a3", Some("sans")), css("#0054a3"));
        assert!(reader_css("#0054a3", Some("serif")).contains("--font-sans: Georgia"));
        assert_eq!(mail_font(None), crate::mail_blocks::FONT);
    }

    #[test]
    fn stylesheet_enthaelt_beide_modi() {
        let c = css("#0054a3");
        assert!(c.contains("--akzent: #0054a3"), "{c}");
        assert!(c.contains("prefers-color-scheme: dark"), "{c}");
    }
}

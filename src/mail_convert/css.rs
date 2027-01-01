//! The little of CSS that mail programs show: inline styles, the simple selectors of `<style>` blocks and the old
//! presentational attributes. Read into the values the blocks know (`crate::mail_blocks::Look`).

use crate::html_read::Node;
use crate::mail_blocks::{Border, Font, LineStyle, Sides};
use std::collections::HashMap;

/// The declarations that apply to one element.
pub type Style = HashMap<String, String>;

struct Compound {
    tag: Option<String>,
    classes: Vec<String>,
    id: Option<String>,
}

struct Rule {
    /// Ancestors first, the element itself last.
    chain: Vec<Compound>,
    weight: (usize, usize, usize),
    declarations: Vec<(String, String)>,
}

impl Rule {
    fn matches(&self, n: &Node, ancestors: &[&Node]) -> bool {
        let mut chain = self.chain.iter().rev();
        if !chain.next().is_some_and(|c| c.matches(n)) {
            return false;
        }
        let mut up = ancestors.iter().rev();
        chain.all(|c| up.any(|a| c.matches(a)))
    }
}

#[derive(Default)]
pub struct Sheet {
    rules: Vec<Rule>,
    /// The rules for narrow screens (`@media (max-width: …)`); only their padding is read.
    narrow: Vec<Rule>,
}

fn declarations(text: &str) -> impl Iterator<Item = (String, String)> {
    text.split(';').filter_map(|d| {
        let (name, value) = d.split_once(':')?;
        let value = value.replace("!important", "");
        Some((name.trim().to_ascii_lowercase(), value.trim().to_string()))
    })
}

/// The rules of `css`; what an `@media (max-width: …)` block says goes to `narrow`.
fn rules(css: &str, out: &mut Vec<Rule>, mut narrow: Option<&mut Vec<Rule>>) {
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let selectors = rest[..open].rsplit(';').next().unwrap_or_default().trim();
        // The matching brace: an `@media` block holds rules of its own.
        let mut depth = 0;
        let mut close = rest.len();
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let body = &rest[open + 1..close];
        if selectors.starts_with('@') {
            if selectors.starts_with("@media")
                && selectors.contains("max-width")
                && let Some(narrow) = narrow.take()
            {
                rules(body, narrow, None);
                rules(&rest[(close + 1).min(rest.len())..], out, Some(narrow));
                return;
            }
        } else {
            for selector in selectors.split(',') {
                let chain: Option<Vec<_>> = selector.split_whitespace().map(compound).collect();
                let Some(chain) = chain.filter(|c| !c.is_empty()) else {
                    continue;
                };
                let weight = (
                    chain.iter().filter(|c| c.id.is_some()).count(),
                    chain.iter().map(|c| c.classes.len()).sum(),
                    chain.iter().filter(|c| c.tag.is_some()).count(),
                );
                out.push(Rule {
                    chain,
                    weight,
                    declarations: declarations(body).collect(),
                });
            }
        }
        rest = rest.get(close + 1..).unwrap_or_default();
    }
}

/// `tag.class#id`; `None` for anything with pseudo classes, attributes or combinators other than a space.
fn compound(s: &str) -> Option<Compound> {
    if s.is_empty() || s.contains([':', '[', '>', '+', '~', '*', '@']) {
        return None;
    }
    let mut c = Compound {
        tag: None,
        classes: Vec::new(),
        id: None,
    };
    let mut start = 0;
    let bytes = s.as_bytes();
    for i in 1..=s.len() {
        if i == s.len() || bytes[i] == b'.' || bytes[i] == b'#' {
            let part = &s[start..i];
            match part.chars().next() {
                Some('.') => c.classes.push(part[1..].to_string()),
                Some('#') => c.id = Some(part[1..].to_string()),
                _ => c.tag = Some(part.to_ascii_lowercase()),
            }
            start = i;
        }
    }
    Some(c)
}

impl Compound {
    fn matches(&self, n: &Node) -> bool {
        self.tag.as_deref().is_none_or(|t| n.name() == t)
            && self
                .id
                .as_deref()
                .is_none_or(|i| n.attribute("id") == Some(i))
            && self.classes.iter().all(|c| {
                n.attribute("class")
                    .is_some_and(|v| v.split_whitespace().any(|x| x == c))
            })
    }
}

impl Sheet {
    /// All `<style>` blocks of the mail; of the `@` rules only those for narrow screens are kept, apart.
    pub fn read(nodes: &[Node]) -> Sheet {
        let mut css = String::new();
        fn collect(nodes: &[Node], out: &mut String) {
            for n in nodes {
                if n.name() == "style" {
                    if let Some(Node::Text { text, .. }) = n.children().first() {
                        out.push_str(text);
                        out.push('\n');
                    }
                } else {
                    collect(n.children(), out);
                }
            }
        }
        collect(nodes, &mut css);
        while let (Some(a), Some(b)) = (css.find("/*"), css.find("*/")) {
            if b < a {
                break;
            }
            css.replace_range(a..b + 2, " ");
        }
        let mut sheet = Sheet::default();
        rules(&css, &mut sheet.rules, Some(&mut sheet.narrow));
        // Stable: among equal weights the later rule wins.
        sheet.rules.sort_by_key(|r| r.weight);
        sheet.narrow.sort_by_key(|r| r.weight);
        sheet
    }

    /// What applies to `n` on a narrow screen, given its style `s` otherwise; `None` when the mail says nothing for
    /// narrow screens about it.
    pub fn narrow_style(&self, n: &Node, ancestors: &[&Node], s: &Style) -> Option<Style> {
        let mut narrow = s.clone();
        let mut any = false;
        for rule in self.narrow.iter().filter(|r| r.matches(n, ancestors)) {
            for (k, v) in &rule.declarations {
                apply(&mut narrow, k, v);
                any = true;
            }
        }
        any.then_some(narrow)
    }

    /// What applies to `n` below `ancestors` (outermost first): attributes, then `<style>`, then `style`.
    pub fn style(&self, n: &Node, ancestors: &[&Node]) -> Style {
        let mut s = Style::new();
        let mut put = |k: &str, v: String| {
            s.insert(k.to_string(), v);
        };
        if let Some(v) = n.attribute("bgcolor") {
            put("background-color", v.to_string());
        }
        if let Some(v) = n.attribute("color") {
            put("color", v.to_string());
        }
        if let Some(v) = n.attribute("face") {
            put("font-family", v.to_string());
        }
        if n.name() == "font"
            && let Some(v) = n.attribute("size").and_then(|v| v.parse::<usize>().ok())
        {
            let px = [10, 13, 16, 18, 24, 32, 48][v.clamp(1, 7) - 1];
            put("font-size", format!("{px}px"));
        }
        if let Some(v) = n.attribute("width") {
            let v = if v.ends_with('%') {
                v.to_string()
            } else {
                format!("{v}px")
            };
            put("width", v);
        }
        if let Some(v) = n.attribute("align")
            && n.name() != "table"
            && n.name() != "img"
        {
            put("text-align", v.to_ascii_lowercase());
        }
        for rule in self.rules.iter().filter(|r| r.matches(n, ancestors)) {
            for (k, v) in &rule.declarations {
                apply(&mut s, k, v);
            }
        }
        if let Some(inline) = n.attribute("style") {
            for (k, v) in declarations(inline) {
                apply(&mut s, &k, &v);
            }
        }
        s
    }
}

/// Sets one declaration, with `margin`, `padding` and `background` split into the parts read later.
fn apply(s: &mut Style, name: &str, value: &str) {
    match name {
        "margin" | "padding" => {
            let v: Vec<&str> = value.split_whitespace().collect();
            let [t, r, b, l] = match v[..] {
                [a] => [a, a, a, a],
                [a, b] => [a, b, a, b],
                [a, b, c] => [a, b, c, b],
                [a, b, c, d] => [a, b, c, d],
                _ => return,
            };
            for (side, v) in [("top", t), ("right", r), ("bottom", b), ("left", l)] {
                s.insert(format!("{name}-{side}"), v.to_string());
            }
        }
        "background" => {
            if let Some(c) = value.split_whitespace().find_map(color) {
                s.insert("background-color".into(), c);
            }
        }
        _ => {
            s.insert(name.to_string(), value.to_string());
        }
    }
}

/// A colour as `#rrggbb`; `None` for `transparent`, `inherit` and anything not understood.
pub fn color(value: &str) -> Option<String> {
    let v = value.trim().to_ascii_lowercase();
    if let Some(hex) = v.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            6 => Some(v),
            3 => Some(format!(
                "#{}",
                hex.chars().flat_map(|c| [c, c]).collect::<String>()
            )),
            _ => None,
        };
    }
    if let Some(args) = v.strip_prefix("rgb(").and_then(|a| a.strip_suffix(')')) {
        let n: Vec<u8> = args
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        return match n[..] {
            [r, g, b] => Some(format!("#{r:02x}{g:02x}{b:02x}")),
            _ => None,
        };
    }
    let named = match v.as_str() {
        "white" => "#ffffff",
        "black" => "#000000",
        "red" => "#ff0000",
        "green" => "#008000",
        "blue" => "#0000ff",
        "yellow" => "#ffff00",
        "orange" => "#ffa500",
        "purple" => "#800080",
        "gray" | "grey" => "#808080",
        "silver" => "#c0c0c0",
        "navy" => "#000080",
        "teal" => "#008080",
        "maroon" => "#800000",
        _ => return None,
    };
    Some(named.to_string())
}

/// A length in pixels; `em` and `%` are relative to `base`.
pub fn px(value: &str, base: f32) -> Option<f32> {
    let v = value.trim().to_ascii_lowercase();
    let number = |unit: &str| {
        v.strip_suffix(unit)
            .and_then(|n| n.trim().parse::<f32>().ok())
    };
    let out = number("px")
        .or_else(|| number("pt").map(|p| p * 4.0 / 3.0))
        .or_else(|| number("rem").map(|e| e * 16.0))
        .or_else(|| number("em").map(|e| e * base))
        .or_else(|| number("%").map(|p| p * base / 100.0))
        .or_else(|| (v == "0").then_some(0.0))?;
    (out.is_finite() && out >= 0.0).then_some(out)
}

/// The mail font closest to a `font-family` list.
pub fn font(value: &str) -> Option<Font> {
    let families: Vec<String> = value
        .split(',')
        .map(|f| f.trim().trim_matches(['"', '\'']).to_ascii_lowercase())
        .collect();
    let known = |f: &str| match f {
        "arial" => Some(Font::Arial),
        "helvetica" | "helvetica neue" => Some(Font::Helvetica),
        "verdana" | "geneva" => Some(Font::Verdana),
        "tahoma" => Some(Font::Tahoma),
        "trebuchet ms" => Some(Font::Trebuchet),
        "georgia" => Some(Font::Georgia),
        "times new roman" | "times" => Some(Font::Times),
        "courier new" | "courier" => Some(Font::Courier),
        _ => None,
    };
    families.iter().find_map(|f| known(f)).or_else(|| {
        families.iter().find_map(|f| match f.as_str() {
            "serif" => Some(Font::Georgia),
            "sans-serif" => Some(Font::Arial),
            "monospace" => Some(Font::Courier),
            _ => None,
        })
    })
}

/// The border of one declaration like `3px dashed #ea580c`.
fn line(value: &str, sides: Sides) -> Option<Border> {
    let mut width = None;
    let mut style = None;
    let mut colour = None;
    for word in value.split_whitespace() {
        match word.to_ascii_lowercase().as_str() {
            "none" | "hidden" => return None,
            "solid" | "double" => style = Some(LineStyle::Solid),
            "dashed" => style = Some(LineStyle::Dashed),
            "dotted" => style = Some(LineStyle::Dotted),
            w => {
                if let Some(c) = color(w) {
                    colour = Some(c);
                } else if let Some(n) = px(w, 16.0) {
                    width = Some(n);
                }
            }
        }
    }
    let width = width.unwrap_or(if style.is_some() { 3.0 } else { 0.0 });
    let style = style?;
    (width >= 0.5).then(|| Border {
        width: width.round().clamp(1.0, 20.0) as u8,
        style,
        color: colour.unwrap_or_else(|| "#000000".into()),
        sides,
    })
}

pub fn border(s: &Style) -> Option<Border> {
    for (name, sides) in [
        ("border", Sides::All),
        ("border-left", Sides::Left),
        ("border-top", Sides::Top),
        ("border-bottom", Sides::Bottom),
    ] {
        // Long form: `border-top-width`, `-style` and `-color`.
        let long = |part: &str| s.get(&format!("{name}-{part}")).map(String::as_str);
        let joined = match s.get(name) {
            Some(v) => v.clone(),
            None if long("style").is_some() => format!(
                "{} {} {}",
                long("width").unwrap_or("3px"),
                long("style").unwrap_or_default(),
                long("color").unwrap_or("#000000")
            ),
            None => continue,
        };
        if let Some(b) = line(&joined, sides) {
            return Some(b);
        }
    }
    None
}

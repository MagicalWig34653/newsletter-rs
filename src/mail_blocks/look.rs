//! The look of blocks (card 1D3EA1A9): font and colour of the words, boxes around them (background, border,
//! corners, padding), columns side by side and the look of the whole mail.
//!
//! The list of blocks stays flat. Neighbouring blocks with the same box share one box, and neighbouring blocks with
//! a column number stand side by side. Every value is a number, a choice or a `#rrggbb` colour, so a block can
//! never carry markup or a style of its own.

use serde::{Deserialize, Serialize};

/// Most boxes around one block (a box in a box in a box).
pub const MAX_FRAMES: usize = 3;
pub const MAX_COLUMNS: u8 = 4;

/// Fonts every mail program knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    Arial,
    Helvetica,
    Verdana,
    Tahoma,
    Trebuchet,
    Georgia,
    Times,
    Courier,
}

impl Font {
    pub fn stack(self) -> &'static str {
        match self {
            Font::Arial => "Arial,Helvetica,sans-serif",
            Font::Helvetica => "Helvetica,Arial,sans-serif",
            Font::Verdana => "Verdana,Geneva,sans-serif",
            Font::Tahoma => "Tahoma,Geneva,sans-serif",
            Font::Trebuchet => "'Trebuchet MS',Arial,sans-serif",
            Font::Georgia => "Georgia,'Times New Roman',serif",
            Font::Times => "'Times New Roman',Times,serif",
            Font::Courier => "'Courier New',Courier,monospace",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl LineStyle {
    pub fn css(self) -> &'static str {
        match self {
            LineStyle::Solid => "solid",
            LineStyle::Dashed => "dashed",
            LineStyle::Dotted => "dotted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sides {
    #[default]
    All,
    Left,
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Border {
    pub width: u8,
    #[serde(default)]
    pub style: LineStyle,
    pub color: String,
    #[serde(default)]
    pub sides: Sides,
}

impl Border {
    pub fn css(&self) -> String {
        let side = match self.sides {
            Sides::All => "border",
            Sides::Left => "border-left",
            Sides::Top => "border-top",
            Sides::Bottom => "border-bottom",
        };
        format!(
            "{side}:{}px {} {}",
            self.width,
            self.style.css(),
            self.color
        )
    }
}

/// A box: background, border, rounded corners and space inside and below.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    /// Space inside on screens up to 480 px, when the mail says another one for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narrow: Option<[u8; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u8>,
    /// Top, right, bottom, left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<[u8; 4]>,
    /// Starts a new box although the one before looks the same.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub split: bool,
    /// Space below the box; 16 without a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<u8>,
}

impl Frame {
    /// Whether two blocks can share this box: they look the same (where a new one starts does not count).
    pub(crate) fn same_as(&self, other: &Frame) -> bool {
        Frame {
            split: false,
            ..self.clone()
        } == Frame {
            split: false,
            ..other.clone()
        }
    }

    /// Style of the cell the box is built from.
    pub(crate) fn css(&self) -> String {
        let mut css = Vec::new();
        if let Some(b) = &self.background {
            css.push(format!("background:{b}"));
        }
        if let Some(b) = &self.border {
            css.push(b.css());
        }
        if let Some(r) = self.radius {
            css.push(format!("border-radius:{r}px"));
        }
        if let Some([t, r, b, l]) = self.padding {
            css.push(format!("padding:{t}px {r}px {b}px {l}px"));
        }
        css.join(";")
    }

    pub(crate) fn around(&self, inner: &str) -> String {
        self.around_open(inner, [false; 4])
    }

    /// The CSS of the box as a piece of a longer one, without the edges (top, right, bottom, left) where a neighbour
    /// goes on.
    fn open_css(&self, open: [bool; 4]) -> String {
        let mut css = self.css();
        const SIDES: [(&str, [&str; 2]); 4] = [
            ("top", ["top-left", "top-right"]),
            ("right", ["top-right", "bottom-right"]),
            ("bottom", ["bottom-right", "bottom-left"]),
            ("left", ["top-left", "bottom-left"]),
        ];
        for ((side, corners), _) in SIDES.iter().zip(open).filter(|(_, open)| *open) {
            css.push_str(&format!(";border-{side}:none;padding-{side}:0"));
            for c in corners {
                css.push_str(&format!(";border-{c}-radius:0"));
            }
        }
        css
    }

    fn space_below(&self, open: [bool; 4]) -> u8 {
        if open[2] { 0 } else { self.space.unwrap_or(16) }
    }

    /// The same box as CSS for an element of the editor's canvas.
    pub(crate) fn canvas_css(&self, open: [bool; 4]) -> String {
        let space = self.space_below(open);
        format!("{};margin-bottom:{space}px", self.open_css(open))
    }

    pub(crate) fn around_open(&self, inner: &str, open: [bool; 4]) -> String {
        let css = self.open_css(open);
        let space = self.space_below(open);
        let bg = self
            .background
            .as_ref()
            .map_or_else(String::new, |b| format!(" bgcolor=\"{b}\""));
        let class = self.narrow.map_or_else(String::new, |p| {
            format!(" class=\"{}\"", narrow_class(p, open))
        });
        format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
             style=\"margin:0 0 {space}px;border-collapse:separate\"><tr><td{class}{bg} style=\"{css}\">\n{inner}</td></tr></table>\n"
        )
    }
}

/// The class of a box with its own space on narrow screens; the values stand in the name, the rule in the head
/// (`narrow_css`). An open side has no space there either.
pub(super) fn narrow_class(padding: [u8; 4], open: [bool; 4]) -> String {
    let [t, r, b, l] = std::array::from_fn(|i| if open[i] { 0 } else { padding[i] });
    format!("nl-n-{t}-{r}-{b}-{l}")
}

/// The `<style>` for the narrow-screen classes used in `body`; empty without any.
pub(crate) fn narrow_css(body: &str) -> String {
    let classes: std::collections::BTreeSet<&str> = body
        .match_indices("class=\"nl-n-")
        .filter_map(|(i, _)| body[i + 7..].split('"').next())
        .collect();
    if classes.is_empty() {
        return String::new();
    }
    let rules: String = classes
        .into_iter()
        .map(|class| {
            let px: Vec<String> = class[5..].split('-').map(|v| format!("{v}px")).collect();
            format!(".{class}{{padding:{}!important}}", px.join(" "))
        })
        .collect();
    format!("<style>@media (max-width:480px){{{rules}}}</style>\n")
}

/// How one block looks. Everything is optional: without a value a block looks as mails always did.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<Font>,
    /// Font size in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_color: Option<String>,
    /// Line height in percent of the font size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uppercase: Option<bool>,
    /// Space below the block in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<u8>,
    /// Boxes around the block, the outermost first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<Frame>,
    /// Column (1 to 4) of a row; `None`: the block takes the whole width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u8>,
    /// Width of the column in percent, read from its first block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column_width: Option<u8>,
    /// Space left and right of each column in pixels, read from the first block of the row; 8 without a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<u8>,
    /// How many of the boxes surround the whole row instead of the one column.
    #[serde(skip_serializing_if = "is_zero")]
    pub row_frames: u8,
    /// Starts a new row although the block before looks the same.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub split: bool,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl Look {
    pub fn is_plain(&self) -> bool {
        *self == Look::default()
    }

    /// The CSS of the words, only what is set, each with a leading `;`.
    pub(crate) fn words_css(&self) -> String {
        let mut css = String::new();
        if let Some(f) = self.font {
            css.push_str(&format!(";font-family:{}", f.stack()));
        }
        if let Some(s) = self.size {
            css.push_str(&format!(";font-size:{s}px"));
        }
        if let Some(h) = self.line_height {
            css.push_str(&format!(";line-height:{}", f64::from(h) / 100.0));
        }
        if let Some(c) = &self.color {
            css.push_str(&format!(";color:{c}"));
        }
        if let Some(b) = self.bold {
            css.push_str(if b {
                ";font-weight:bold"
            } else {
                ";font-weight:normal"
            });
        }
        if self.italic == Some(true) {
            css.push_str(";font-style:italic");
        }
        if self.uppercase == Some(true) {
            css.push_str(";text-transform:uppercase");
        }
        css
    }

    /// Whether every value is in range; the message is for people.
    pub(crate) fn check(&self) -> Result<(), String> {
        for c in [&self.color, &self.link_color].into_iter().flatten() {
            check_color(c)?;
        }
        if self.size.is_some_and(|s| !(8..=72).contains(&s)) {
            return Err("Die Schriftgröße muss zwischen 8 und 72 liegen.".into());
        }
        if self.line_height.is_some_and(|h| !(80..=300).contains(&h)) {
            return Err("Der Zeilenabstand muss zwischen 80 und 300 Prozent liegen.".into());
        }
        if self.frames.len() > MAX_FRAMES {
            return Err(format!("Höchstens {MAX_FRAMES} Kästen ineinander."));
        }
        for f in &self.frames {
            check_frame(f)?;
        }
        if self.column.is_some_and(|c| !(1..=MAX_COLUMNS).contains(&c)) {
            return Err(format!("Höchstens {MAX_COLUMNS} Spalten."));
        }
        if self.column_width.is_some_and(|w| !(1..=100).contains(&w)) {
            return Err("Die Spaltenbreite muss zwischen 1 und 100 Prozent liegen.".into());
        }
        Ok(())
    }
}

pub(crate) fn check_color(c: &str) -> Result<(), String> {
    let hex = c.strip_prefix('#').unwrap_or_default();
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err("Farben werden als #rrggbb angegeben.".into())
    }
}

pub(crate) fn check_frame(f: &Frame) -> Result<(), String> {
    if let Some(b) = &f.background {
        check_color(b)?;
    }
    if let Some(b) = &f.border {
        check_color(&b.color)?;
        if !(1..=20).contains(&b.width) {
            return Err("Ein Rahmen ist 1 bis 20 Pixel breit.".into());
        }
    }
    Ok(())
}

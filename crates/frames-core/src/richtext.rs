//! Text with styles inside it: paragraphs of runs, lists, and sizes in the frame's own pixels.
//!
//! Everything here has serde defaults, so text saved before it existed loads as it was: its plain
//! words and one box style. A box whose `rich` paragraphs are empty is drawn from its plain words,
//! one paragraph per line.

use crate::{Align, ContentScale, Ink, TextRole, TextSize, TextStyle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The smallest and largest font size, in frame pixels.
pub const MIN_PX: u16 = 8;
pub const MAX_PX: u16 = 1000;

/// The sizes the size list offers, the same on every frame.
pub const SIZE_LIST: [u16; 28] = [
    8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 44, 48, 56, 64, 72, 80, 96, 120, 144,
    160, 192, 240, 288, 360,
];

/// How the lines of a text are marked.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListStyle {
    #[default]
    None,
    /// • dots
    Dots,
    /// ◦ circles
    Circles,
    /// ▪ squares
    Squares,
    /// – dashes
    Dashes,
    /// 1. 2. 3.
    Numbers,
    /// a. b. c.
    LowerAlpha,
    /// A. B. C.
    UpperAlpha,
    /// i. ii. iii.
    Roman,
}

impl ListStyle {
    pub fn is_none(&self) -> bool {
        *self == ListStyle::None
    }

    pub fn is_bullets(self) -> bool {
        matches!(
            self,
            ListStyle::Dots | ListStyle::Circles | ListStyle::Squares | ListStyle::Dashes
        )
    }

    pub fn is_numbered(self) -> bool {
        matches!(
            self,
            ListStyle::Numbers | ListStyle::LowerAlpha | ListStyle::UpperAlpha | ListStyle::Roman
        )
    }

    /// The style one level in: numbers go 1. a. i., bullets • ◦ ▪, the rest stay as they are.
    pub fn at_level(self, level: u8) -> ListStyle {
        match (self, level % 3) {
            (ListStyle::Numbers, 1) => ListStyle::LowerAlpha,
            (ListStyle::Numbers, 2) => ListStyle::Roman,
            (ListStyle::Dots, 1) => ListStyle::Circles,
            (ListStyle::Dots, 2) => ListStyle::Squares,
            _ => self,
        }
    }

    /// The mark in front of the `n`th item (from 1) of a list.
    pub fn marker(self, n: usize) -> String {
        match self {
            ListStyle::None => String::new(),
            ListStyle::Dots => "\u{2022}".into(),
            ListStyle::Circles => "\u{25E6}".into(),
            ListStyle::Squares => "\u{25AA}".into(),
            ListStyle::Dashes => "\u{2013}".into(),
            ListStyle::Numbers => format!("{n}."),
            ListStyle::LowerAlpha => format!("{}.", alpha(n, false)),
            ListStyle::UpperAlpha => format!("{}.", alpha(n, true)),
            ListStyle::Roman => format!("{}.", roman(n)),
        }
    }
}

/// a, b, ... z, aa, ab, ...
fn alpha(mut n: usize, upper: bool) -> String {
    let mut letters = Vec::new();
    while n > 0 {
        n -= 1;
        let letter = b'a' + (n % 26) as u8;
        letters.push(if upper {
            letter.to_ascii_uppercase()
        } else {
            letter
        });
        n /= 26;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

/// i, ii, iii, iv, ... (lower case; past 3999 the number itself)
fn roman(mut n: usize) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, letters) in [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ] {
        while n >= value {
            out.push_str(letters);
            n -= value;
        }
    }
    out
}

/// What a run changes about the box's own style; what is `None` keeps the box's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct RunStyle {
    /// In frame pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ink: Option<Ink>,
}

impl RunStyle {
    pub fn is_plain(&self) -> bool {
        *self == RunStyle::default()
    }
}

/// Some words in one style.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Run {
    pub text: String,
    #[serde(skip_serializing_if = "RunStyle::is_plain")]
    pub style: RunStyle,
}

impl Run {
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_string(),
            style: RunStyle::default(),
        }
    }
}

/// One paragraph: its runs, and how it is aligned and listed. `None` keeps the box's.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<ListStyle>,
    /// How far in, from 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl Paragraph {
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    /// The list this paragraph is in, given the box's own.
    pub fn list_of(&self, style: &TextStyle) -> ListStyle {
        self.list.unwrap_or(style.list)
    }
}

/// The paragraphs of plain words: one per line, none styled by itself.
pub fn paragraphs_of(text: &str) -> Vec<Paragraph> {
    text.split('\n')
        .map(|line| Paragraph {
            runs: if line.is_empty() {
                Vec::new()
            } else {
                vec![Run::plain(line)]
            },
            ..Paragraph::default()
        })
        .collect()
}

/// The words of paragraphs, a line for each.
pub fn words_of(paragraphs: &[Paragraph]) -> String {
    paragraphs
        .iter()
        .map(Paragraph::text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The paragraphs after the words were typed again: a line keeps what its paragraph had (its
/// alignment, list and the style of its first run); lines past the old ones copy the last.
pub fn retext(old: &[Paragraph], text: &str) -> Vec<Paragraph> {
    text.split('\n')
        .enumerate()
        .map(|(i, line)| {
            let like = old.get(i).or_else(|| old.last());
            let style = like
                .and_then(|p| p.runs.first())
                .map(|r| r.style)
                .unwrap_or_default();
            Paragraph {
                runs: if line.is_empty() {
                    Vec::new()
                } else {
                    vec![Run {
                        text: line.to_string(),
                        style,
                    }]
                },
                align: like.and_then(|p| p.align),
                list: like.and_then(|p| p.list),
                level: like.map_or(0, |p| p.level),
            }
        })
        .collect()
}

/// The paragraphs to draw: the box's own, or the plain words' lines.
pub fn shown_paragraphs(text: &str, rich: &[Paragraph]) -> Vec<Paragraph> {
    if rich.is_empty() {
        paragraphs_of(text)
    } else {
        rich.to_vec()
    }
}

/// The marks of a list of paragraphs: numbers count the items of one list at one level, and start
/// again after a paragraph that is not in it.
pub fn markers(paragraphs: &[Paragraph], style: &TextStyle) -> Vec<String> {
    let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
    paragraphs
        .iter()
        .map(|p| {
            let list = p.list_of(style);
            if list.is_none() {
                counts.clear();
                return String::new();
            }
            // Going back out of a deeper level ends the deeper count.
            counts.retain(|level, _| *level <= p.level);
            let n = counts.entry(p.level).or_insert(0);
            *n += 1;
            list.at_level(p.level).marker(*n)
        })
        .collect()
}

/// A size in frame pixels as the toolbar shows it: what was set, or what S, M or L draw at today.
/// `role` is what the text is for; the scale follows the frame's pixels.
pub fn size_px(style: &TextStyle, role: TextRole, width: u32, height: u32) -> u16 {
    match style.px {
        Some(px) => px,
        None => legacy_px(style.size, role, width, height).round() as u16,
    }
}

/// What the old three sizes draw at on a frame of this size: the role's usual size times the
/// step (small 0.8, medium 1, large 1.25).
pub fn legacy_px(size: TextSize, role: TextRole, width: u32, height: u32) -> f64 {
    let scale = ContentScale::of(width, height);
    let usual = match role {
        TextRole::Heading | TextRole::Title => scale.heading,
        TextRole::Body => scale.subheading * 1.15,
        _ => scale.subheading,
    };
    usual * size.factor()
}

/// The size a button's words had before sizes were pixels: 28 times the step.
pub fn legacy_button_px(size: TextSize, width: u32, height: u32) -> f64 {
    28.0 * ContentScale::of(width, height).unit * size.factor()
}

/// A typed size, kept to the allowed range.
pub fn clamp_px(px: i64) -> u16 {
    px.clamp(i64::from(MIN_PX), i64::from(MAX_PX)) as u16
}

/// The next size in the list above `px` (or below it), for the arrow keys of the list.
pub fn step_px(px: u16, up: bool) -> u16 {
    clamp_px(i64::from(px) + if up { 1 } else { -1 })
}

/// Styles of card text by the role of the text, for a whole block: a change applies to the same
/// text on every card. Empty means the template's own look.
pub type RoleStyles = BTreeMap<String, TextStyle>;

/// Words of one card styled inside, by field name. Empty means the card's words are drawn plain.
pub type CardRuns = BTreeMap<String, Vec<Paragraph>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_a_b_c_and_roman() {
        assert_eq!(ListStyle::Numbers.marker(3), "3.");
        assert_eq!(ListStyle::LowerAlpha.marker(1), "a.");
        assert_eq!(ListStyle::LowerAlpha.marker(26), "z.");
        assert_eq!(ListStyle::LowerAlpha.marker(27), "aa.");
        assert_eq!(ListStyle::UpperAlpha.marker(2), "B.");
        assert_eq!(ListStyle::Roman.marker(1), "i.");
        assert_eq!(ListStyle::Roman.marker(4), "iv.");
        assert_eq!(ListStyle::Roman.marker(9), "ix.");
        assert_eq!(ListStyle::Roman.marker(14), "xiv.");
        assert_eq!(ListStyle::Dots.marker(5), "\u{2022}");
        assert_eq!(ListStyle::Dashes.marker(1), "\u{2013}");
    }

    #[test]
    fn numbering_restarts_after_a_break_and_per_level() {
        let style = TextStyle {
            list: ListStyle::UpperAlpha,
            ..TextStyle::default()
        };
        let mut paragraphs = paragraphs_of("one\ntwo\nthree\nfour\nfive");
        paragraphs[1].level = 1;
        paragraphs[3].list = Some(ListStyle::None);
        let got = markers(&paragraphs, &style);
        assert_eq!(got, ["A.", "A.", "B.", "", "A."]);
    }

    #[test]
    fn plain_words_are_one_paragraph_per_line() {
        let p = paragraphs_of("a\n\nb");
        assert_eq!(p.len(), 3);
        assert_eq!(words_of(&p), "a\n\nb");
        assert!(p.iter().all(|p| p.align.is_none() && p.list.is_none()));
    }

    #[test]
    fn old_sizes_map_to_pixels() {
        // A 1920 x 1080 frame: the numbers the toolbar shows for text saved before pixel sizes.
        let at = |size, role| legacy_px(size, role, 1920, 1080).round() as u16;
        assert_eq!(at(TextSize::S, TextRole::Plain), 24);
        assert_eq!(at(TextSize::M, TextRole::Plain), 30);
        assert_eq!(at(TextSize::L, TextRole::Plain), 38);
        assert_eq!(at(TextSize::S, TextRole::Heading), 48);
        assert_eq!(at(TextSize::M, TextRole::Heading), 60);
        assert_eq!(at(TextSize::L, TextRole::Heading), 75);
        assert_eq!(at(TextSize::M, TextRole::Body), 35);
        assert_eq!(legacy_button_px(TextSize::M, 1920, 1080).round() as u16, 28);
        // The same text on a bigger frame is bigger: the old sizes follow the frame.
        assert_eq!(
            legacy_px(TextSize::M, TextRole::Plain, 3840, 2160).round() as u16,
            60
        );
    }

    #[test]
    fn a_set_size_is_the_same_on_every_frame() {
        let style = TextStyle {
            px: Some(40),
            ..TextStyle::default()
        };
        for (w, h) in [(1920, 1080), (1080, 1920), (3840, 2160)] {
            assert_eq!(size_px(&style, TextRole::Plain, w, h), 40);
        }
    }

    #[test]
    fn sizes_stay_in_range() {
        assert_eq!(clamp_px(3), 8);
        assert_eq!(clamp_px(5000), 1000);
        assert_eq!(step_px(8, false), 8);
        assert_eq!(step_px(1000, true), 1000);
        assert_eq!(SIZE_LIST.len(), 28);
    }

    #[test]
    fn old_text_style_loads_unchanged() {
        let old = r#"{"size":"l","bold":true,"italic":true,"font":"heading","spacing":"wide","ink":"accent","align":"center"}"#;
        let style: TextStyle = serde_json::from_str(old).unwrap();
        assert_eq!(style.px, None);
        assert!(!style.underline);
        assert!(style.list.is_none());
        assert_eq!(style.size, TextSize::L);
        // And saves back as it was: nothing new is written for what was not used.
        let back = serde_json::to_string(&style).unwrap();
        assert!(!back.contains("px") && !back.contains("underline") && !back.contains("list"));
    }

    #[test]
    fn runs_keep_only_what_they_change() {
        let run = Run {
            text: "word".into(),
            style: RunStyle {
                bold: Some(true),
                ..RunStyle::default()
            },
        };
        let json = serde_json::to_string(&run).unwrap();
        assert_eq!(json, r#"{"text":"word","style":{"bold":true}}"#);
        let plain = serde_json::to_string(&Run::plain("x")).unwrap();
        assert_eq!(plain, r#"{"text":"x"}"#);
    }

    #[test]
    fn retyped_lines_keep_their_paragraphs() {
        let mut old = paragraphs_of("a\nb");
        old[0].list = Some(ListStyle::Dots);
        old[1].align = Some(Align::Right);
        old[1].runs[0].style.bold = Some(true);
        let now = retext(&old, "x\ny\nz");
        assert_eq!(words_of(&now), "x\ny\nz");
        assert_eq!(now[0].list, Some(ListStyle::Dots));
        assert_eq!(now[1].align, Some(Align::Right));
        assert_eq!(now[2].runs[0].style.bold, Some(true));
    }

    #[test]
    fn old_text_elements_and_buttons_load_and_save_unchanged() {
        use crate::{ButtonLook, SlideKind};
        let old = r#"{"kind":"text","text":"Hello world","style":{"size":"s","italic":true},"role":"body"}"#;
        let kind: SlideKind = serde_json::from_str(old).unwrap();
        match &kind {
            SlideKind::Text {
                text,
                rich,
                fixed,
                style,
                ..
            } => {
                assert_eq!(text, "Hello world");
                assert!(rich.is_empty() && !fixed);
                assert_eq!(style.size, TextSize::S);
            }
            _ => panic!("a text"),
        }
        let back = serde_json::to_string(&kind).unwrap();
        assert!(!back.contains("rich") && !back.contains("fixed") && !back.contains("px"));
        let button: ButtonLook = serde_json::from_str(r#"{"shape":"pill","size":"l"}"#).unwrap();
        assert!(button.text.is_plain());
        assert!(!serde_json::to_string(&button).unwrap().contains("text"));
    }
}

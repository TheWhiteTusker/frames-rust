//! Editing styled text as a model: paragraphs of runs, edited by a position (a paragraph and a
//! character in it). The typing surface in the editor turns every key, paste and style change into
//! one of these, so what is saved is exactly what was typed. Nothing here reads outside markup.

use crate::{Ink, ListStyle, Paragraph, Run, RunStyle, TextStyle};

/// A place in the text: paragraph `p`, `o` characters in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub p: usize,
    pub o: usize,
}

impl Pos {
    pub fn new(p: usize, o: usize) -> Self {
        Self { p, o }
    }
}

/// The two ends of a selection, first one first.
pub fn ordered(a: Pos, b: Pos) -> (Pos, Pos) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Nothing styled, aligned or listed by itself: the box's own style says it all.
pub fn is_plain(paragraphs: &[Paragraph]) -> bool {
    paragraphs.iter().all(|p| {
        p.align.is_none()
            && p.list.is_none()
            && p.level == 0
            && p.runs.iter().all(|r| r.style.is_plain())
    })
}

pub fn para_len(p: &Paragraph) -> usize {
    p.runs.iter().map(|r| r.text.chars().count()).sum()
}

/// The end of the text.
pub fn end_of(paragraphs: &[Paragraph]) -> Pos {
    let p = paragraphs.len().saturating_sub(1);
    Pos::new(p, paragraphs.get(p).map_or(0, para_len))
}

/// A position kept inside the text.
pub fn clamp(paragraphs: &[Paragraph], at: Pos) -> Pos {
    let p = at.p.min(paragraphs.len().saturating_sub(1));
    Pos::new(p, at.o.min(paragraphs.get(p).map_or(0, para_len)))
}

fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(byte, _)| byte)
}

/// Makes a run boundary `o` characters in; returns the index of the first run from there on.
fn cut(p: &mut Paragraph, o: usize) -> usize {
    let mut start = 0;
    for i in 0..p.runs.len() {
        let n = p.runs[i].text.chars().count();
        if o <= start {
            return i;
        }
        if o < start + n {
            let byte = byte_of(&p.runs[i].text, o - start);
            let rest = p.runs[i].text.split_off(byte);
            let style = p.runs[i].style;
            p.runs.insert(i + 1, Run { text: rest, style });
            return i + 1;
        }
        start += n;
    }
    p.runs.len()
}

/// Drops empty runs and joins neighbours that look the same.
pub fn normalize(p: &mut Paragraph) {
    p.runs.retain(|r| !r.text.is_empty());
    let mut out: Vec<Run> = Vec::with_capacity(p.runs.len());
    for run in p.runs.drain(..) {
        match out.last_mut() {
            Some(last) if last.style == run.style => last.text.push_str(&run.text),
            _ => out.push(run),
        }
    }
    p.runs = out;
}

/// The style of the words at a place: those just before it, or the first ones at the start.
pub fn style_at(paragraphs: &[Paragraph], at: Pos) -> RunStyle {
    let Some(p) = paragraphs.get(at.p) else {
        return RunStyle::default();
    };
    let mut start = 0;
    let mut found = p.runs.first().map(|r| r.style);
    for run in &p.runs {
        let n = run.text.chars().count();
        if at.o > start && at.o <= start + n {
            return run.style;
        }
        start += n;
        found = found.or(Some(run.style));
    }
    found.unwrap_or_default()
}

/// Changes the style of the characters between two places (and nothing else).
pub fn apply(paragraphs: &mut [Paragraph], a: Pos, b: Pos, f: impl Fn(&mut RunStyle)) {
    let (from, to) = ordered(a, b);
    for index in from.p..=to.p.min(paragraphs.len().saturating_sub(1)) {
        let p = &mut paragraphs[index];
        let lo = if index == from.p { from.o } else { 0 };
        let hi = if index == to.p { to.o } else { para_len(p) };
        if lo >= hi {
            continue;
        }
        let first = cut(p, lo);
        let last = cut(p, hi);
        p.runs[first..last].iter_mut().for_each(|r| f(&mut r.style));
        normalize(p);
    }
}

/// The paragraphs between two places get the same change (alignment, list, level).
pub fn each_paragraph(paragraphs: &mut [Paragraph], a: Pos, b: Pos, f: impl Fn(&mut Paragraph)) {
    let (from, to) = ordered(a, b);
    for p in paragraphs
        .iter_mut()
        .skip(from.p)
        .take(to.p.saturating_sub(from.p) + 1)
    {
        f(p);
    }
}

/// Splits a paragraph at a place; the second keeps the alignment, list and level.
fn split(paragraphs: &mut Vec<Paragraph>, at: Pos) -> Pos {
    let at = clamp(paragraphs, at);
    let p = &mut paragraphs[at.p];
    let i = cut(p, at.o);
    let tail = p.runs.split_off(i);
    let next = Paragraph {
        runs: tail,
        align: p.align,
        list: p.list,
        level: p.level,
    };
    paragraphs.insert(at.p + 1, next);
    Pos::new(at.p + 1, 0)
}

/// Types words at a place, in `style`; a new line starts a new paragraph. Returns where the
/// caret is after.
pub fn insert_text(paragraphs: &mut Vec<Paragraph>, at: Pos, text: &str, style: RunStyle) -> Pos {
    if paragraphs.is_empty() {
        paragraphs.push(Paragraph::default());
    }
    let mut at = clamp(paragraphs, at);
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            at = split(paragraphs, at);
        }
        if line.is_empty() {
            continue;
        }
        let p = &mut paragraphs[at.p];
        let i = cut(p, at.o);
        p.runs.insert(
            i,
            Run {
                text: line.to_string(),
                style,
            },
        );
        normalize(p);
        at.o += line.chars().count();
    }
    at
}

/// Takes out what is between two places; returns the place where they met.
pub fn delete_range(paragraphs: &mut Vec<Paragraph>, a: Pos, b: Pos) -> Pos {
    let (from, to) = ordered(clamp(paragraphs, a), clamp(paragraphs, b));
    if from == to {
        return from;
    }
    if from.p == to.p {
        let p = &mut paragraphs[from.p];
        let first = cut(p, from.o);
        let last = cut(p, to.o);
        p.runs.drain(first..last);
        normalize(p);
        return from;
    }
    let tail = {
        let p = &mut paragraphs[to.p];
        let i = cut(p, to.o);
        p.runs.split_off(i)
    };
    let head = &mut paragraphs[from.p];
    let i = cut(head, from.o);
    head.runs.truncate(i);
    head.runs.extend(tail);
    normalize(head);
    paragraphs.drain(from.p + 1..=to.p);
    from
}

/// Enter: a new paragraph. On an empty item of a list it ends the list instead.
pub fn enter(paragraphs: &mut Vec<Paragraph>, at: Pos, box_style: &TextStyle) -> Pos {
    let at = clamp(paragraphs, at);
    if let Some(p) = paragraphs.get_mut(at.p) {
        if para_len(p) == 0 && !p.list_of(box_style).is_none() {
            p.list = Some(ListStyle::None);
            p.level = 0;
            return at;
        }
    }
    split(paragraphs, at)
}

/// Backspace: at the start of a list item the mark goes first; at the start of a paragraph it
/// joins the one before; otherwise one character goes.
pub fn backspace(paragraphs: &mut Vec<Paragraph>, at: Pos, box_style: &TextStyle) -> Pos {
    let at = clamp(paragraphs, at);
    if at.o == 0 {
        if let Some(p) = paragraphs.get_mut(at.p) {
            if !p.list_of(box_style).is_none() {
                p.list = Some(ListStyle::None);
                p.level = 0;
                return at;
            }
        }
        if at.p == 0 {
            return at;
        }
        let here = paragraphs.remove(at.p);
        let before = &mut paragraphs[at.p - 1];
        let o = para_len(before);
        before.runs.extend(here.runs);
        normalize(before);
        return Pos::new(at.p - 1, o);
    }
    delete_range(paragraphs, Pos::new(at.p, at.o - 1), at)
}

/// Delete: one character forward, or the next paragraph joins this one.
pub fn delete_forward(paragraphs: &mut Vec<Paragraph>, at: Pos) -> Pos {
    let at = clamp(paragraphs, at);
    let len = paragraphs.get(at.p).map_or(0, para_len);
    if at.o < len {
        return delete_range(paragraphs, at, Pos::new(at.p, at.o + 1));
    }
    if at.p + 1 < paragraphs.len() {
        return delete_range(paragraphs, at, Pos::new(at.p + 1, 0));
    }
    at
}

/// Tab and Shift+Tab: list items go one level in or out. False when nothing was in a list.
pub fn indent(
    paragraphs: &mut [Paragraph],
    a: Pos,
    b: Pos,
    deeper: bool,
    box_style: &TextStyle,
) -> bool {
    let (from, to) = ordered(a, b);
    let mut changed = false;
    for p in paragraphs
        .iter_mut()
        .skip(from.p)
        .take(to.p.saturating_sub(from.p) + 1)
    {
        if p.list_of(box_style).is_none() {
            continue;
        }
        let level = if deeper {
            (p.level + 1).min(3)
        } else {
            p.level.saturating_sub(1)
        };
        changed |= level != p.level;
        p.level = level;
    }
    changed
}

/// Text pasted from outside: its words only, in the style at the place it goes. Line ends become
/// new paragraphs, tabs and other control characters are dropped.
pub fn plain_words(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter_map(|c| match c {
            '\t' => Some(' '),
            '\n' => Some('\n'),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Pastes outside text over a selection.
pub fn paste_plain(
    paragraphs: &mut Vec<Paragraph>,
    a: Pos,
    b: Pos,
    text: &str,
    style: RunStyle,
) -> Pos {
    let at = delete_range(paragraphs, a, b);
    insert_text(paragraphs, at, &plain_words(text), style)
}

/// What the box itself draws, to fill in what a run leaves unsaid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    pub size: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub ink: Ink,
}

/// What a selection shows in the panel: a value when all of it agrees, `None` when mixed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub size: Option<u16>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub ink: Option<Ink>,
}

/// The style at the caret (or the style typed next), or over a selection.
pub fn shown(
    paragraphs: &[Paragraph],
    a: Pos,
    b: Pos,
    base: &Base,
    pending: Option<RunStyle>,
) -> Shown {
    let (from, to) = ordered(a, b);
    let mut styles: Vec<RunStyle> = Vec::new();
    if from == to {
        styles.push(pending.unwrap_or_else(|| style_at(paragraphs, from)));
    } else {
        for (index, p) in paragraphs
            .iter()
            .enumerate()
            .skip(from.p)
            .take(to.p + 1 - from.p)
        {
            let lo = if index == from.p { from.o } else { 0 };
            let hi = if index == to.p { to.o } else { usize::MAX };
            let mut start = 0;
            for run in &p.runs {
                let end = start + run.text.chars().count();
                if start < hi && end > lo {
                    styles.push(run.style);
                }
                start = end;
            }
        }
        if styles.is_empty() {
            styles.push(RunStyle::default());
        }
    }
    let one = |get: &dyn Fn(&RunStyle) -> Option<bool>, default: bool| {
        let first = get(&styles[0]).unwrap_or(default);
        styles
            .iter()
            .all(|s| get(s).unwrap_or(default) == first)
            .then_some(first)
    };
    let size = styles[0].size.unwrap_or(base.size);
    let ink = styles[0].ink.unwrap_or(base.ink);
    Shown {
        size: styles
            .iter()
            .all(|s| s.size.unwrap_or(base.size) == size)
            .then_some(size),
        bold: one(&|s| s.bold, base.bold),
        italic: one(&|s| s.italic, base.italic),
        underline: one(&|s| s.underline, base.underline),
        ink: styles
            .iter()
            .all(|s| s.ink.unwrap_or(base.ink) == ink)
            .then_some(ink),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{markers, paragraphs_of, words_of};

    fn bold() -> RunStyle {
        RunStyle {
            bold: Some(true),
            ..RunStyle::default()
        }
    }

    #[test]
    fn one_bold_word_saves_and_loads() {
        let mut p = paragraphs_of("Hello big world");
        apply(&mut p, Pos::new(0, 6), Pos::new(0, 9), |s| {
            s.bold = Some(true)
        });
        assert_eq!(p[0].runs.len(), 3);
        assert_eq!(p[0].runs[1].text, "big");
        assert_eq!(p[0].runs[1].style.bold, Some(true));
        assert!(p[0].runs[0].style.is_plain() && p[0].runs[2].style.is_plain());
        let json = serde_json::to_string(&p).unwrap();
        let back: Vec<Paragraph> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
        assert_eq!(words_of(&back), "Hello big world");
        // The same change again over the same word leaves three runs, not more.
        apply(&mut p, Pos::new(0, 6), Pos::new(0, 9), |s| {
            s.bold = Some(true)
        });
        assert_eq!(p[0].runs.len(), 3);
    }

    #[test]
    fn typing_takes_the_style_at_the_caret() {
        let mut p = paragraphs_of("ab");
        apply(&mut p, Pos::new(0, 0), Pos::new(0, 2), |s| {
            s.bold = Some(true)
        });
        let style = style_at(&p, Pos::new(0, 2));
        let at = insert_text(&mut p, Pos::new(0, 2), "c", style);
        assert_eq!(at, Pos::new(0, 3));
        assert_eq!(p[0].runs.len(), 1);
        assert_eq!(p[0].runs[0].text, "abc");
    }

    #[test]
    fn list_levels_number_one_a_i() {
        let style = TextStyle {
            list: ListStyle::Numbers,
            ..TextStyle::default()
        };
        let mut p = paragraphs_of("one\ntwo\nthree\nfour\nfive");
        let none = Pos::new(0, 0);
        indent(&mut p[1..2], none, none, true, &style);
        indent(&mut p[2..3], none, none, true, &style);
        indent(&mut p[2..3], none, none, true, &style);
        assert_eq!(p[1].level, 1);
        assert_eq!(p[2].level, 2);
        assert_eq!(markers(&p, &style), ["1.", "a.", "i.", "2.", "3."]);
        // Out again.
        assert!(indent(&mut p[2..3], none, none, false, &style));
        assert_eq!(p[2].level, 1);
        // Bullets change their mark by level too.
        let dots = TextStyle {
            list: ListStyle::Dots,
            ..TextStyle::default()
        };
        assert_eq!(
            markers(&p[..3], &dots),
            ["\u{2022}", "\u{25E6}", "\u{25E6}"]
        );
    }

    #[test]
    fn enter_continues_a_list_and_ends_it_on_an_empty_item() {
        let style = TextStyle {
            list: ListStyle::Dots,
            ..TextStyle::default()
        };
        let mut p = paragraphs_of("a");
        let at = enter(&mut p, Pos::new(0, 1), &style);
        assert_eq!((p.len(), at), (2, Pos::new(1, 0)));
        assert!(p[1].list_of(&style).is_bullets());
        // Enter again on the empty item ends the list there.
        let at = enter(&mut p, at, &style);
        assert_eq!((p.len(), at), (2, Pos::new(1, 0)));
        assert!(p[1].list_of(&style).is_none());
        // Backspace at the start of a (new) empty item removes the bullet first.
        p[1].list = None;
        backspace(&mut p, Pos::new(1, 0), &style);
        assert!(p[1].list_of(&style).is_none() && p.len() == 2);
        let at = backspace(&mut p, Pos::new(1, 0), &style);
        assert_eq!((p.len(), at), (1, Pos::new(0, 1)));
    }

    #[test]
    fn pasted_text_drops_outside_formatting() {
        let mut p = paragraphs_of("some bold");
        apply(&mut p, Pos::new(0, 5), Pos::new(0, 9), |s| {
            s.bold = Some(true)
        });
        let style = style_at(&p, Pos::new(0, 9));
        // Markup and control characters arrive as plain words in the style at the cursor.
        let at = paste_plain(
            &mut p,
            Pos::new(0, 9),
            Pos::new(0, 9),
            "<b style=\"color:red\">x</b>\r\ntwo\tthree\u{7}",
            style,
        );
        assert_eq!(p.len(), 2);
        assert_eq!(p[1].text(), "two three");
        assert_eq!(p[0].text(), "some bold<b style=\"color:red\">x</b>");
        assert_eq!(at, Pos::new(1, 9));
        assert!(p
            .iter()
            .flat_map(|p| &p.runs)
            .all(|r| r.style.ink.is_none()));
        assert_eq!(p[0].runs[1].style.bold, Some(true));
    }

    #[test]
    fn a_selection_shows_one_style_or_mixed() {
        let base = Base {
            size: 30,
            bold: false,
            italic: false,
            underline: false,
            ink: Ink::Text,
        };
        let mut p = paragraphs_of("one two");
        apply(&mut p, Pos::new(0, 0), Pos::new(0, 3), |s| {
            s.bold = Some(true);
            s.size = Some(40);
        });
        let all = shown(&p, Pos::new(0, 0), Pos::new(0, 7), &base, None);
        assert_eq!((all.bold, all.size), (None, None));
        let word = shown(&p, Pos::new(0, 0), Pos::new(0, 3), &base, None);
        assert_eq!(
            (word.bold, word.size, word.italic),
            (Some(true), Some(40), Some(false))
        );
        let caret = shown(&p, Pos::new(0, 6), Pos::new(0, 6), &base, None);
        assert_eq!((caret.bold, caret.size), (Some(false), Some(30)));
        let next = shown(&p, Pos::new(0, 6), Pos::new(0, 6), &base, Some(bold()));
        assert_eq!(next.bold, Some(true));
    }

    #[test]
    fn deleting_across_paragraphs_joins_them() {
        let mut p = paragraphs_of("abc\ndef\nghi");
        let at = delete_range(&mut p, Pos::new(0, 1), Pos::new(2, 1));
        assert_eq!(at, Pos::new(0, 1));
        assert_eq!(words_of(&p), "ahi");
        let mut p = paragraphs_of("ab\ncd");
        assert_eq!(delete_forward(&mut p, Pos::new(0, 2)), Pos::new(0, 2));
        assert_eq!(words_of(&p), "abcd");
    }
}

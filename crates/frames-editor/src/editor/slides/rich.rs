//! The typing surface for text: a contenteditable box that looks like the result. Every key, paste
//! and style change is turned into an edit of the paragraphs (`frames_core::richedit`), and the
//! box is drawn again from them, so what is saved is what was typed.

use super::{measure, State};
use frames_core::{
    backspace, clamp, delete_forward, delete_range, end_of, enter, indent, insert_text, ordered,
    paste_plain, plain_words, shown, style_at, CardField, Paragraph, Pos, RunStyle, Shown,
    SlideKind, TextRole, TextStyle,
};
use leptos::{
    html,
    prelude::*,
    wasm_bindgen::{closure::Closure, JsCast},
    web_sys,
};
use uuid::Uuid;

type Snap = (Vec<Paragraph>, Pos, Pos);

/// The text being typed: its paragraphs, where the selection is, and what undo can go back to.
#[derive(Clone)]
pub(super) struct Rich {
    pub id: Uuid,
    /// A card's words, typed in place (the id is the card's; the nil id is the block's own words).
    pub field: Option<CardField>,
    /// What the words were when typing started, so a change can be told.
    pub start: Vec<Paragraph>,
    pub paras: Vec<Paragraph>,
    pub anchor: Pos,
    pub focus: Pos,
    /// Set by a style change with the caret between letters: the next words typed take it.
    pub pending: Option<RunStyle>,
    past: Vec<Snap>,
    future: Vec<Snap>,
    last_at: f64,
    last_typed: bool,
}

impl Rich {
    pub(super) fn new(id: Uuid, mut paras: Vec<Paragraph>) -> Self {
        if paras.is_empty() {
            paras.push(Paragraph::default());
        }
        let end = end_of(&paras);
        Self {
            id,
            field: None,
            start: Vec::new(),
            paras,
            anchor: end,
            focus: end,
            pending: None,
            past: Vec::new(),
            future: Vec::new(),
            last_at: 0.0,
            last_typed: false,
        }
    }

    /// The words of a card's field.
    pub(super) fn card(id: Uuid, field: CardField, paras: Vec<Paragraph>) -> Self {
        let mut r = Self::new(id, paras);
        r.field = Some(field);
        r.start = r.paras.clone();
        r
    }

    /// The words have changed since typing began.
    pub(super) fn changed(&self) -> bool {
        self.paras != self.start
    }

    pub(super) fn range(&self) -> (Pos, Pos) {
        ordered(self.anchor, self.focus)
    }

    fn style_here(&self) -> RunStyle {
        self.pending
            .unwrap_or_else(|| style_at(&self.paras, self.focus))
    }

    /// Starts a step of undo: typing goes on in the same step until a pause or the end of a word,
    /// anything else is a step of its own.
    fn step(&mut self, typing: bool, boundary: bool) {
        let now = js_sys::Date::now();
        let same = typing && self.last_typed && now - self.last_at < 1000.0 && !boundary;
        if !same {
            self.past
                .push((self.paras.clone(), self.anchor, self.focus));
            if self.past.len() > 300 {
                self.past.remove(0);
            }
            self.future.clear();
        }
        self.last_typed = typing;
        self.last_at = now;
    }

    pub(super) fn chars(&self) -> usize {
        self.paras.iter().map(frames_core::para_len).sum::<usize>()
            + self.paras.len().saturating_sub(1)
    }
}

fn put(r: &mut Rich, at: Pos) {
    r.anchor = at;
    r.focus = at;
}

/// A change to the text being typed, drawn again afterwards.
fn update(state: State, f: impl FnOnce(&mut Rich)) {
    state.rich.update(|r| {
        if let Some(r) = r {
            f(r);
        }
    });
    state.rich_rev.update(|n| *n += 1);
    // A card's words show in the deck at once, so the cards around it make room as it grows.
    state.live_card();
}

/// What the box itself looks like: its style and what it is for.
fn box_of(state: State, id: Uuid) -> (TextStyle, TextRole) {
    let field = state
        .rich
        .with_untracked(|r| r.as_ref().filter(|r| r.id == id).and_then(|r| r.field));
    if let Some(field) = field {
        let style = state
            .block_now()
            .map(|b| b.card_style(id, field))
            .unwrap_or_default();
        return (style, TextRole::Plain);
    }
    state
        .slide_now()
        .and_then(|s| match &s.element(id)?.kind {
            SlideKind::Text { style, role, .. } => Some((*style, *role)),
            _ => None,
        })
        .unwrap_or_default()
}

// ---- What the panel and the keys use ----

/// Text is being typed in `id`.
pub(super) fn typing_in(state: State, id: Uuid) -> bool {
    state.rich.with(|r| r.as_ref().is_some_and(|r| r.id == id))
}

/// A style change for the selected characters; with the caret between letters it is for the
/// words typed next.
pub(super) fn apply_style(state: State, f: impl Fn(&mut RunStyle)) {
    update(state, |r| {
        r.step(false, false);
        let (a, b) = r.range();
        if a == b {
            let mut style = r.style_here();
            f(&mut style);
            r.pending = Some(style);
        } else {
            frames_core::apply(&mut r.paras, a, b, f);
        }
    });
}

/// A change to the paragraphs the selection touches (alignment, list).
pub(super) fn apply_paragraphs(state: State, f: impl Fn(&mut Paragraph)) {
    update(state, |r| {
        r.step(false, false);
        let (a, b) = r.range();
        frames_core::each_paragraph(&mut r.paras, a, b, f);
    });
}

/// What the selection shows in the panel (mixed values are `None`).
pub(super) fn shown_now(state: State, id: Uuid) -> Option<Shown> {
    let base = super::words::base_of(state, id)?;
    state.rich.with(|r| {
        let r = r.as_ref().filter(|r| r.id == id)?;
        let (a, b) = r.range();
        Some(shown(&r.paras, a, b, &base, r.pending))
    })
}

/// The alignment and list of the paragraph at the caret, as set on it.
pub(super) fn paragraph_now(
    state: State,
    id: Uuid,
) -> Option<(Option<frames_core::Align>, Option<frames_core::ListStyle>)> {
    state.rich.with(|r| {
        let r = r.as_ref().filter(|r| r.id == id)?;
        let p = r.paras.get(r.focus.p)?;
        Some((p.align, p.list))
    })
}

/// Back into the box after something in the panel was used.
pub(super) fn focus(state: State) {
    let _ = state;
    if let Some(el) = leptos::prelude::document()
        .query_selector(".sd-rich")
        .ok()
        .flatten()
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = el.focus();
    }
}

// ---- Between the box's markup and the paragraphs ----

fn children_of(root: &web_sys::Element) -> Vec<web_sys::Element> {
    let list = root.children();
    (0..list.length()).filter_map(|i| list.item(i)).collect()
}

fn text_nodes(node: &web_sys::Node, out: &mut Vec<web_sys::Node>) {
    let kids = node.child_nodes();
    for i in 0..kids.length() {
        let Some(kid) = kids.item(i) else { continue };
        if kid.node_type() == web_sys::Node::TEXT_NODE {
            out.push(kid);
        } else if let Some(el) = kid.dyn_ref::<web_sys::Element>() {
            if !el.class_list().contains("rt-mark") {
                text_nodes(&kid, out);
            }
        }
    }
}

const SPACER: char = '\u{200B}';

fn real_chars(text: &str) -> usize {
    text.chars().filter(|c| *c != SPACER).count()
}

/// Where a point of the box's markup is in the text.
fn pos_of(root: &web_sys::Element, node: &web_sys::Node, offset: u32) -> Option<Pos> {
    let rows = children_of(root);
    if rows.is_empty() {
        return None;
    }
    if node.is_same_node(Some(root.as_ref())) {
        let p = (offset as usize).min(rows.len() - 1);
        let o = if offset as usize >= rows.len() {
            row_len(&rows[p])
        } else {
            0
        };
        return Some(Pos::new(p, o));
    }
    let mut cur = node.clone();
    loop {
        let parent = cur.parent_node()?;
        if parent.is_same_node(Some(root.as_ref())) {
            break;
        }
        cur = parent;
    }
    let p = rows.iter().position(|r| r.is_same_node(Some(&cur)))?;
    let range = leptos::prelude::document().create_range().ok()?;
    range.set_start(&rows[p], 0).ok()?;
    range.set_end(node, offset).ok()?;
    let seen: String = range.to_string().into();
    let mark = rows[p]
        .query_selector(".rt-mark")
        .ok()
        .flatten()
        .and_then(|m| m.text_content())
        .map_or(0, |t| t.chars().count());
    Some(Pos::new(p, real_chars(&seen).saturating_sub(mark)))
}

fn row_len(row: &web_sys::Element) -> usize {
    let mut nodes = Vec::new();
    text_nodes(row, &mut nodes);
    nodes
        .iter()
        .map(|n| real_chars(&n.node_value().unwrap_or_default()))
        .sum()
}

/// The point of the box's markup for a place in the text.
fn point_of(root: &web_sys::Element, at: Pos) -> Option<(web_sys::Node, u32)> {
    let rows = children_of(root);
    let row = rows.get(at.p.min(rows.len().checked_sub(1)?))?;
    let mut nodes = Vec::new();
    text_nodes(row, &mut nodes);
    let mut left = at.o;
    for node in &nodes {
        let text = node.node_value().unwrap_or_default();
        let n = real_chars(&text);
        if left <= n {
            // `left` letters in, counted in the units the browser uses.
            let mut seen = 0;
            let mut units = 0;
            for c in text.chars() {
                if seen == left {
                    break;
                }
                units += c.len_utf16();
                if c != SPACER {
                    seen += 1;
                }
            }
            return Some((node.clone(), units as u32));
        }
        left -= n;
    }
    Some((row.clone().into(), row.child_nodes().length()))
}

fn select_in(root: &web_sys::Element, anchor: Pos, focus: Pos) {
    let Some(selection) = window().get_selection().ok().flatten() else {
        return;
    };
    if let (Some((an, ao)), Some((fnode, fo))) = (point_of(root, anchor), point_of(root, focus)) {
        let _ = selection.set_base_and_extent(&an, ao, &fnode, fo);
    }
}

/// The box drawn from the paragraphs, with the selection put back.
fn draw(state: State, root: &web_sys::HtmlElement) {
    let Some((id, paras, anchor, focus)) = state.rich.with_untracked(|r| {
        r.as_ref()
            .map(|r| (r.id, r.paras.clone(), r.anchor, r.focus))
    }) else {
        return;
    };
    let (style, _) = box_of(state, id);
    let theme = state.deck.with_untracked(|d| d.theme.clone());
    let field = state
        .rich
        .with_untracked(|r| r.as_ref().and_then(|r| r.field));
    let drawn = match field {
        Some(f) => measure::part_element(id, f)
            .or_else(|| measure::all(".sd-stage .stage").into_iter().next()),
        None => measure::element_words(id),
    };
    let scale = drawn
        .and_then(|el| {
            let stage = el.closest(".stage").ok()??;
            let wide = stage.dyn_ref::<web_sys::HtmlElement>()?.offset_width();
            Some(stage.get_bounding_client_rect().width() / f64::from(wide.max(1)))
        })
        .unwrap_or(1.0);
    root.set_inner_html(&frames_render::paragraphs_html(
        &paras, &style, &theme, scale,
    ));
    select_in(root, anchor, focus);
}

/// The selection of the browser, as places in the text (when it is inside the box).
fn read_selection(root: &web_sys::Element) -> Option<(Pos, Pos)> {
    let selection = window().get_selection().ok().flatten()?;
    let (an, fnode) = (selection.anchor_node()?, selection.focus_node()?);
    if !root.contains(Some(&an)) || !root.contains(Some(&fnode)) {
        return None;
    }
    Some((
        pos_of(root, &an, selection.anchor_offset())?,
        pos_of(root, &fnode, selection.focus_offset())?,
    ))
}

// ---- Keys ----

fn type_words(state: State, words: &str, limit: usize, typing: bool) {
    let words = if typing {
        words.replace(['\n', '\r'], " ")
    } else {
        plain_words(words)
    };
    update(state, |r| {
        let boundary = words.chars().all(char::is_whitespace);
        r.step(typing, boundary);
        let (from, to) = r.range();
        let style = r.style_here();
        let at = if typing {
            let at = delete_range(&mut r.paras, from, to);
            let room = limit.saturating_sub(r.chars());
            let words: String = words.chars().take(room).collect();
            insert_text(&mut r.paras, at, &words, style)
        } else {
            let at = delete_range(&mut r.paras, from, to);
            let room = limit.saturating_sub(r.chars());
            let words: String = words.chars().take(room).collect();
            paste_plain(&mut r.paras, at, at, &words, style)
        };
        put(r, at);
        r.pending = None;
    });
}

fn press_enter(state: State, id: Uuid, limit: usize) {
    let (style, _) = box_of(state, id);
    update(state, |r| {
        r.step(false, false);
        let (from, to) = r.range();
        let at = delete_range(&mut r.paras, from, to);
        if r.chars() < limit {
            let at = enter(&mut r.paras, at, &style);
            put(r, at);
        } else {
            put(r, at);
        }
        r.pending = None;
    });
}

/// Backspace and Delete; `word` takes a whole word.
fn press_delete(state: State, id: Uuid, forward: bool, word: bool) {
    let (style, _) = box_of(state, id);
    update(state, |r| {
        r.step(false, false);
        let (from, to) = r.range();
        if from != to {
            let at = delete_range(&mut r.paras, from, to);
            put(r, at);
            return;
        }
        let at = r.focus;
        let new = if word {
            let line: Vec<char> = r
                .paras
                .get(at.p)
                .map(|p| p.text().chars().collect())
                .unwrap_or_default();
            let mut o = at.o.min(line.len());
            if forward {
                while o < line.len() && line[o].is_whitespace() {
                    o += 1;
                }
                while o < line.len() && !line[o].is_whitespace() {
                    o += 1;
                }
            } else {
                while o > 0 && line[o - 1].is_whitespace() {
                    o -= 1;
                }
                while o > 0 && !line[o - 1].is_whitespace() {
                    o -= 1;
                }
            }
            (o != at.o).then(|| {
                delete_range(
                    &mut r.paras,
                    Pos::new(at.p, o.min(at.o)),
                    Pos::new(at.p, o.max(at.o)),
                )
            })
        } else {
            None
        };
        let at = match new {
            Some(at) => at,
            None if forward => delete_forward(&mut r.paras, at),
            None => backspace(&mut r.paras, at, &style),
        };
        put(r, at);
        r.pending = None;
    });
}

fn press_tab(state: State, id: Uuid, deeper: bool) {
    let (style, _) = box_of(state, id);
    update(state, |r| {
        let (a, b) = r.range();
        let before = r.paras.clone();
        if indent(&mut r.paras, a, b, deeper, &style) {
            r.past.push((before, a, b));
            r.future.clear();
        }
    });
}

fn go_back(state: State, redo: bool) {
    update(state, |r| {
        let from = if redo { &mut r.future } else { &mut r.past };
        let Some((paras, anchor, focus)) = from.pop() else {
            return;
        };
        let now = (std::mem::replace(&mut r.paras, paras), r.anchor, r.focus);
        if redo {
            r.past.push(now);
        } else {
            r.future.push(now);
        }
        (r.anchor, r.focus) = (anchor, focus);
        r.pending = None;
        r.last_typed = false;
    });
}

/// The words after an input method (accents, other scripts) was used: the paragraph is read back
/// from the box, in the style it had.
fn read_back(state: State, root: &web_sys::Element) {
    let Some(at) = read_selection(root) else {
        return;
    };
    let rows = children_of(root);
    update(state, |r| {
        if r.paras.len() == rows.len() {
            for (p, row) in r.paras.iter_mut().zip(&rows) {
                let mut nodes = Vec::new();
                text_nodes(row, &mut nodes);
                let text: String = nodes
                    .iter()
                    .map(|n| n.node_value().unwrap_or_default().replace(SPACER, ""))
                    .collect();
                if text != p.text() {
                    let style = p.runs.first().map(|r| r.style).unwrap_or_default();
                    p.runs = if text.is_empty() {
                        Vec::new()
                    } else {
                        vec![frames_core::Run { text, style }]
                    };
                }
            }
        }
        r.anchor = clamp(&r.paras, at.0);
        r.focus = clamp(&r.paras, at.1);
    });
}

/// Makes the typing surface look like the words drawn under it, and hides those (they would show
/// through the see-through box). A card's box already is where its words are drawn.
fn fit_surface(
    id: Uuid,
    field: Option<CardField>,
    behind: &str,
    el: &web_sys::HtmlElement,
    wrap: Option<web_sys::HtmlElement>,
) {
    let drawn = match field {
        Some(f) => measure::part_element(id, f),
        None => measure::element_words(id),
    };
    // As the words are drawn; until they are, the nearest guess stays.
    let Some(drawn) = drawn else { return };
    if let Some(css) = measure::copied(&drawn, behind) {
        let _ = el.set_attribute("style", &format!("{css}min-height:1lh;"));
    }
    match field {
        Some(f) => {
            for piece in measure::part_elements(id, f) {
                let _ = piece.set_attribute("data-typing", "");
            }
        }
        None => {
            // The wrapper (surface and counter) sits where the words are drawn.
            if let Some(w) = wrap {
                if let Some(place) = measure::placed(&drawn, &w, true) {
                    let _ = w.set_attribute("style", &place);
                }
            }
            if let Ok(Some(own)) = drawn.closest("[data-fit]") {
                let _ = own.set_attribute("data-typing", "");
            }
        }
    }
}

/// The typing box for a text, drawn over it. `field` is set for a card's words; `multiline`: Enter
/// starts a new line (else it ends the typing).
pub(super) fn surface(
    state: State,
    id: Uuid,
    limit: usize,
    look: String,
    behind: String,
    field: Option<CardField>,
    multiline: bool,
) -> impl IntoView {
    let root = NodeRef::<html::Div>::new();
    let wrap = NodeRef::<html::Div>::new();
    let ready = StoredValue::new_local(false);
    let composing = StoredValue::new_local(false);
    on_cleanup(move || {
        for drawn in measure::all(&format!(".sd-stage [data-fit=\"{id}\"]")) {
            let _ = drawn.remove_attribute("data-typing");
        }
        for drawn in measure::all(".sd-stage [data-part][data-typing]") {
            let _ = drawn.remove_attribute("data-typing");
        }
    });
    let later = behind.clone();
    Effect::new(move |_| {
        state.rich_rev.track();
        let Some(el) = root.get() else { return };
        if ready.get_value() {
            draw(state, &el);
            return;
        }
        let behind = behind.clone();
        request_animation_frame(move || {
            fit_surface(
                id,
                field,
                &behind,
                &el,
                wrap.get_untracked().map(web_sys::HtmlElement::from),
            );
            draw(state, &el);
            ready.set_value(true);
            let _ = el.focus();
        });
    });
    // A card's words are drawn again when the deck changes (its neighbours move, it grows): the
    // surface follows, and the new words drawn there are hidden again.
    if field.is_some() {
        Effect::new(move |_| {
            state.deck.track();
            state.parts.track();
            let behind = later.clone();
            request_animation_frame(move || {
                if let (true, Some(el)) =
                    (ready.try_get_value().unwrap_or(false), root.get_untracked())
                {
                    fit_surface(id, field, &behind, &el, None);
                }
            });
        });
    }
    // The selection moves with the mouse and the arrow keys: the panel shows the style there.
    let watch = Closure::<dyn FnMut()>::new(move || {
        let Some(el) = root.get_untracked() else {
            return;
        };
        if composing.get_value() {
            return;
        }
        let Some((anchor, focus)) = read_selection(&el) else {
            return;
        };
        let moved = state.rich.with_untracked(|r| {
            r.as_ref()
                .is_some_and(|r| (r.anchor, r.focus) != (anchor, focus))
        });
        if moved {
            state.rich.update(|r| {
                if let Some(r) = r {
                    r.anchor = clamp(&r.paras, anchor);
                    r.focus = clamp(&r.paras, focus);
                    r.pending = None;
                }
            });
        }
    });
    let _ = document()
        .add_event_listener_with_callback("selectionchange", watch.as_ref().unchecked_ref());
    let watching = StoredValue::new_local(Some(watch));
    on_cleanup(move || {
        if let Some(watch) = watching.try_update_value(Option::take).flatten() {
            let _ = document().remove_event_listener_with_callback(
                "selectionchange",
                watch.as_ref().unchecked_ref(),
            );
        }
    });
    view! {
        <div class="sd-typing-wrap" node_ref=wrap style="left:0;top:0;width:100%;min-height:100%">
        <div
            class="sd-typed sd-rich"
            contenteditable="true"
            spellcheck="false"
            role="textbox"
            aria-multiline="true"
            style=look
            node_ref=root
            on:pointerdown=|e| e.stop_propagation()
            on:compositionstart=move |_| composing.set_value(true)
            on:compositionend=move |_| {
                composing.set_value(false);
                if let Some(el) = root.get_untracked() {
                    read_back(state, &el);
                }
            }
            on:beforeinput=move |e: web_sys::InputEvent| {
                if composing.get_value() || e.is_composing() {
                    return;
                }
                let kind = e.input_type();
                e.prevent_default();
                match kind.as_str() {
                    "insertText" | "insertReplacementText" => {
                        if let Some(words) = e.data() {
                            type_words(state, &words, limit, true);
                        }
                    }
                    "insertParagraph" | "insertLineBreak" => press_enter(state, id, limit),
                    "deleteContentBackward" => press_delete(state, id, false, false),
                    "deleteContentForward" => press_delete(state, id, true, false),
                    "deleteWordBackward" => press_delete(state, id, false, true),
                    "deleteWordForward" => press_delete(state, id, true, true),
                    "deleteByCut" => press_delete(state, id, false, false),
                    // Words from outside come in as plain text, in the style at the caret.
                    "insertFromPaste" | "insertFromPasteAsQuotation" => {
                        let words = e
                            .data_transfer()
                            .and_then(|d| d.get_data("text/plain").ok())
                            .or_else(|| e.data())
                            .unwrap_or_default();
                        if multiline {
                            type_words(state, &words, limit, false);
                        } else {
                            // One line: a new line becomes a space.
                            type_words(state, &words.replace(['\n', '\r'], " "), limit, true);
                        }
                    }
                    "historyUndo" => go_back(state, false),
                    "historyRedo" => go_back(state, true),
                    _ => {}
                }
            }
            on:blur=move |e: web_sys::FocusEvent| {
                // Into the panel (the size box, a list) is not leaving the words.
                let inside = e
                    .related_target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|t| t.closest(".sd-panel").ok().flatten().is_some());
                if !inside {
                    state.finish_typing();
                }
            }
            on:keydown=move |e| {
                e.stop_propagation();
                let key = e.key();
                if key == "Escape" {
                    e.prevent_default();
                    state.finish_typing();
                    return;
                }
                if key == "Enter" && !multiline {
                    e.prevent_default();
                    state.finish_typing();
                    return;
                }
                if key == "Tab" {
                    e.prevent_default();
                    press_tab(state, id, !e.shift_key());
                    return;
                }
                if e.ctrl_key() || e.meta_key() {
                    let face = match key.to_lowercase().as_str() {
                        "b" => Some(super::words::Face::Bold),
                        "i" => Some(super::words::Face::Italic),
                        "u" => Some(super::words::Face::Underline),
                        _ => None,
                    };
                    if let Some(face) = face {
                        e.prevent_default();
                        super::words::toggle_words(state, face);
                    } else if key.eq_ignore_ascii_case("z") {
                        e.prevent_default();
                        go_back(state, e.shift_key());
                    } else if key.eq_ignore_ascii_case("y") {
                        e.prevent_default();
                        go_back(state, true);
                    }
                }
            }
        ></div>
        <span class="sd-count">
            {move || {
                let used = state.rich.with(|r| r.as_ref().map_or(0, Rich::chars));
                format!("{used}/{limit}")
            }}
        </span>
        </div>
    }
}

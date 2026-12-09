//! Edit mode. The editor provides an `EditCtx` through Leptos context; the player never does, so
//! the same views render exactly as before there. Everything that exists only for editing
//! (handles, the + buttons, the toolbar, placeholders, contenteditable) is created only when
//! `edit_ctx()` returns `Some`.

use crate::{
    caret,
    layer::{layer_css, text_css, Box4, FrameLook},
};
use frames_core::ShowKind;
use frames_core::{contrast_ratio, Ink, Theme};
use frames_core::{ItemId, TextStyle};
use leptos::{html, prelude::*};
use uuid::Uuid;

/// A text field on a card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    /// The year or date label.
    Year,
    Title,
    Subtitle,
    /// A timeline item's short text (the styled timelines).
    Text,
    /// The longer text on an item's details.
    Body,
    /// A folder's two halves of that text: the points on the left, the words on the right.
    Points,
    More,
    // A case study.
    Client,
    Location,
    Challenge,
    Approach,
    Solution,
    ResultValue(u8),
    ResultLabel(u8),
    Quote,
    QuoteBy,
    // A feedback card or a guest; the title is the name.
    Words,
    Designation,
    Company,
}

/// Text that belongs to the screen and to no section.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenText {
    /// A feedback wall's words beside the QR code.
    QrTitle,
    QrLine,
    /// A welcome screen's own words.
    Headline,
    Line,
    /// The welcome loop's words.
    SlideHeadline(u8),
    SlideCaption(u8),
    Prompt,
}

/// A part of the frame that can be selected or edited on the canvas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodePath {
    /// The heading block's title.
    Heading,
    /// The line under the heading.
    Subtitle,
    Screen(ScreenText),
    Item(ItemId),
    ItemField(ItemId, Field),
    /// An item's attachment, by its position in the item's list.
    Attachment(ItemId, usize),
    /// The words of a free-hand text item.
    Layer(Uuid),
}

impl NodePath {
    pub fn item(self) -> Option<ItemId> {
        match self {
            NodePath::Heading | NodePath::Subtitle | NodePath::Screen(_) | NodePath::Layer(_) => {
                None
            }
            NodePath::Item(id) | NodePath::ItemField(id, _) | NodePath::Attachment(id, _) => {
                Some(id)
            }
        }
    }

    /// Where the frame keeps the style of this text; `None` for what has none of its own here.
    pub fn style_key(self) -> Option<String> {
        match self {
            NodePath::Heading => Some("heading".into()),
            NodePath::Subtitle => Some("subtitle".into()),
            NodePath::Screen(text) => Some(match text {
                ScreenText::QrTitle => "qr_title".into(),
                ScreenText::QrLine => "qr_line".into(),
                ScreenText::Headline => "headline".into(),
                ScreenText::Line => "line".into(),
                ScreenText::SlideHeadline(i) => format!("slide{i}.headline"),
                ScreenText::SlideCaption(i) => format!("slide{i}.caption"),
                ScreenText::Prompt => "prompt".into(),
            }),
            NodePath::ItemField(id, field) => {
                let name = match field {
                    Field::Year => "year",
                    Field::Title => "title",
                    Field::Subtitle => "subtitle",
                    Field::Text => "text",
                    Field::Body => "body",
                    Field::Points => "points",
                    Field::More => "more",
                    Field::Client => "client",
                    Field::Location => "location",
                    Field::Challenge => "challenge",
                    Field::Approach => "approach",
                    Field::Solution => "solution",
                    Field::ResultValue(i) => return Some(format!("{id}.result{i}.value")),
                    Field::ResultLabel(i) => return Some(format!("{id}.result{i}.label")),
                    Field::Quote => "quote",
                    Field::QuoteBy => "quote_by",
                    Field::Words => "words",
                    Field::Designation => "designation",
                    Field::Company => "company",
                };
                Some(format!("{id}.{name}"))
            }
            NodePath::Item(_) | NodePath::Attachment(..) | NodePath::Layer(_) => None,
        }
    }
}

impl NodePath {
    /// The most characters that can be typed here; `None` for free-hand text.
    pub fn limit(self, kind: ShowKind) -> Option<usize> {
        let title = match kind {
            ShowKind::Products => 60,
            _ => frames_core::CASE_TITLE_MAX,
        };
        Some(match self {
            NodePath::Heading => 60,
            NodePath::Subtitle => 100,
            NodePath::Screen(text) => match text {
                ScreenText::QrTitle | ScreenText::QrLine => frames_core::QR_WORDS_MAX,
                ScreenText::Headline => frames_core::HEADLINE_MAX,
                ScreenText::Line => frames_core::WELCOME_LINE_MAX,
                ScreenText::SlideHeadline(_) => 60,
                ScreenText::SlideCaption(_) => 120,
                ScreenText::Prompt => 40,
            },
            NodePath::ItemField(_, field) => match field {
                Field::Year => 24,
                Field::Title => title,
                Field::Subtitle => 100,
                Field::Text => 80,
                Field::Body => 1200,
                Field::Points => 400,
                Field::More => 800,
                Field::Client => frames_core::CLIENT_MAX,
                Field::Location => frames_core::LOCATION_MAX,
                Field::Challenge | Field::Approach | Field::Solution => frames_core::CASE_BLOCK_MAX,
                Field::ResultValue(_) => frames_core::RESULT_VALUE_MAX,
                Field::ResultLabel(_) => frames_core::RESULT_LABEL_MAX,
                Field::Quote => frames_core::QUOTE_MAX,
                Field::QuoteBy => frames_core::QUOTE_BY_MAX,
                Field::Words => frames_core::FEEDBACK_MAX,
                Field::Designation | Field::Company => frames_core::PERSON_MAX,
            },
            NodePath::Item(_) | NodePath::Attachment(..) | NodePath::Layer(_) => return None,
        })
    }

    /// Enter makes a new line here rather than ending the typing.
    pub fn multiline(self) -> bool {
        matches!(
            self,
            NodePath::ItemField(
                _,
                Field::Body
                    | Field::Points
                    | Field::More
                    | Field::Challenge
                    | Field::Approach
                    | Field::Solution
                    | Field::Quote
                    | Field::Words
            )
        )
    }
}

/// "32/40" under the right-hand end of the box being typed in; `None` takes it away.
fn counter(at: Option<(&web_sys::HtmlElement, usize, usize)>) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let old = document.query_selector(".fx-count").ok().flatten();
    let Some((field, typed, max)) = at else {
        if let Some(old) = old {
            old.remove();
        }
        return;
    };
    let shown = old.or_else(|| {
        let new = document.create_element("div").ok()?;
        new.set_class_name("fx-count");
        document.body()?.append_child(&new).ok()?;
        Some(new)
    });
    if let Some(shown) = shown {
        let rect = field.get_bounding_client_rect();
        let place = format!(
            "left:{:.0}px;top:{:.0}px",
            rect.right(),
            rect.bottom() + 6.0
        );
        let _ = shown.set_attribute("style", &place);
        shown.set_text_content(Some(&format!("{typed}/{max}")));
    }
}

fn length(field: &web_sys::HtmlElement) -> usize {
    field.inner_text().trim_end_matches('\n').chars().count()
}

/// The CSS for the style a piece of text was given; empty when it has none.
pub(crate) fn style_of(path: NodePath) -> String {
    use_context::<FrameLook>()
        .and_then(|l| {
            path.style_key()
                .and_then(|k| l.styles.get(&k).copied())
                .map(|style| field_css(path, style, &l.theme))
        })
        .unwrap_or_default()
}

/// The words a card has styled inside, when they still say `value`.
fn styled_inside(path: NodePath, value: &str) -> Option<Vec<frames_core::Paragraph>> {
    let look = use_context::<FrameLook>()?;
    let paras = look.runs.get(&path.style_key()?)?;
    (frames_core::words_of(paras).trim() == value.trim() && !frames_core::is_plain(paras))
        .then(|| paras.clone())
}

/// The paragraphs of a card's text that has styled words inside, to draw instead of the plain
/// value; `None` for a text that has none (the usual case).
pub(crate) fn field_paragraphs(path: NodePath, value: &str) -> Option<Vec<frames_core::Paragraph>> {
    styled_inside(path, value)
}

/// A card's words as drawn: in the style the card or its kind has, with the styled words inside.
pub(crate) fn field_words(path: NodePath, value: String) -> AnyView {
    let Some(paras) = styled_inside(path, &value) else {
        return styled_text(style_of(path), value);
    };
    let Some(look) = use_context::<FrameLook>() else {
        return styled_text(style_of(path), value);
    };
    let css = style_of(path);
    let style = path
        .style_key()
        .and_then(|k| look.styles.get(&k).copied())
        .unwrap_or_default();
    let one_line = paras.len() == 1 && paras[0].list.is_none() && paras[0].align.is_none();
    if one_line {
        view! { <span style=css>{crate::rich::runs_view(&paras[0], &look.theme)}</span> }.into_any()
    } else {
        view! { <div style=css>{crate::rich::paragraphs_view(&paras, &style, &look.theme)}</div> }
            .into_any()
    }
}

/// The CSS of a typed field's style. A colour that was picked is the user's choice and is used
/// whether or not it reads (the panel says when it is hard to read).
fn field_css(_path: NodePath, style: TextStyle, theme: &Theme) -> String {
    let mut css = text_css(style);
    if let Some(colour) = theme.ink(style.ink) {
        css.push_str(&format!("color:{};", crate::stage::css_safe(colour)));
    }
    css
}

/// Whether a brand colour reads (4.5:1) on every background the text at `path` is drawn on.
pub fn readable(path: NodePath, theme: &Theme, ink: Ink) -> bool {
    let Some(colour) = theme.ink(ink) else {
        return true;
    };
    let behind: Vec<&str> = match path {
        // The welcome loop's words are over its dark pictures.
        NodePath::Screen(
            ScreenText::SlideHeadline(_) | ScreenText::SlideCaption(_) | ScreenText::Prompt,
        ) => vec!["#101114"],
        // A section's words are on cards and on its own screen.
        NodePath::ItemField(..) => {
            let mut on = vec![theme.background.as_str(), theme.surface.as_str()];
            if !theme.plain_items {
                on.extend(theme.sequence.iter().map(String::as_str));
            }
            on
        }
        _ => vec![theme.background.as_str()],
    };
    behind
        .iter()
        .all(|b| contrast_ratio(colour, b).is_some_and(|r| r >= 4.5))
}

/// Text with the size, weight and slant it was given.
pub(crate) fn styled_text(css: String, value: String) -> AnyView {
    if css.is_empty() {
        value.into_any()
    } else {
        view! { <span style=css>{value}</span> }.into_any()
    }
}

/// The contents of an editable field: nothing when empty (so the placeholder shows).
fn words_html(css: &str, value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let text = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!("<span style=\"{css}\">{text}</span>")
}

/// Put the cursor where the click that started typing was. Without one it goes after the words,
/// unless it is already among them: a redraw rewrites the words and would otherwise leave the
/// cursor in front of them.
fn set_caret(field: &web_sys::HtmlElement) {
    if let Some(press) = caret::press() {
        caret::place_caret(field, press);
        return;
    }
    let among_the_words = web_sys::window()
        .and_then(|w| w.get_selection().ok().flatten())
        .and_then(|s| s.anchor_node())
        .is_some_and(|n| n != ***field && field.contains(Some(&n)));
    if !among_the_words {
        caret::caret_at_end(field);
    }
}

/// Everything the canvas needs to edit in place. All changes go back to the editor, which applies
/// them to the same content state and undo history as the properties panel.
#[derive(Clone, Copy)]
pub struct EditCtx {
    pub selected: Signal<Option<NodePath>>,
    /// An item the pointer is over in the structure tree.
    pub hover: Signal<Option<ItemId>>,
    /// The text field being typed in right now.
    pub editing: RwSignal<Option<NodePath>>,
    /// How far along the timeline the canvas is, kept here so it survives the canvas redrawing.
    pub scroll: RwSignal<f64>,
    /// How far it can be dragged and how much is in view (design pixels), set by the canvas.
    pub extent: RwSignal<(f64, f64)>,
    /// The selected item the canvas has already been scrolled to.
    pub revealed: RwSignal<Option<ItemId>>,
    pub on_select: Callback<Option<NodePath>>,
    pub on_commit_text: Callback<(NodePath, String)>,
    /// What has been typed so far, on every change, so nothing waits for the box to be left.
    pub on_input_text: Callback<(NodePath, String)>,
    /// Escape: take back what was typed.
    pub on_cancel_text: Callback<()>,
    /// Ctrl+B (true) or Ctrl+I (false) while typing.
    pub on_style_key: Callback<(NodePath, bool)>,
    pub on_insert_item: Callback<usize>,
    pub on_delete: Callback<NodePath>,
    pub on_move: Callback<(NodePath, isize)>,
    pub on_duplicate: Callback<NodePath>,
    pub on_pick_media: Callback<NodePath>,
    /// Add a picture or video to an item's gallery.
    pub on_add_media: Callback<ItemId>,
    /// Choose another file for this place in an item's gallery.
    pub on_change_media: Callback<(ItemId, usize)>,
    /// On the details screen: go to the item before (-1) or after (1).
    pub on_detail_step: Callback<isize>,
    /// Leave the details screen.
    pub on_detail_back: Callback<()>,
    /// Open an item's details screen.
    pub on_details: Callback<ItemId>,
    /// The size, weight and slant of the text being typed; saved with the text.
    pub typing_style: RwSignal<TextStyle>,
    /// The selected free-hand item.
    pub layer: Signal<Option<Uuid>>,
    pub on_layer_select: Callback<Option<Uuid>>,
    /// A free-hand item was moved or resized.
    pub on_layer_rect: Callback<(Uuid, Box4)>,
    /// A touchpoint was dropped: its place, and the element it is now on.
    pub on_touch_moved: Callback<(Uuid, Box4, Option<frames_core::TouchPin>)>,
    /// Start typing in a free-hand text item.
    pub on_layer_type: Callback<Uuid>,
}

/// Provided around the new editor's stills: what screens leave out for being empty is drawn.
#[derive(Clone, Copy)]
pub(crate) struct Hints;

/// Provided around a preview that sits inside the editor but must not be editable itself.
#[derive(Clone, Copy)]
pub struct EditOff;

pub fn edit_ctx() -> Option<EditCtx> {
    if use_context::<EditOff>().is_some() {
        return None;
    }
    use_context::<EditCtx>()
}

/// The mark on a card's words, by which the editor finds where each is drawn.
pub(crate) fn part_of(path: NodePath) -> Option<String> {
    match path {
        NodePath::ItemField(id, field) => Some(format!("{id}:{field:?}")),
        // The screen's own words go by the nil id.
        NodePath::Heading => Some(format!("{}:Heading", Uuid::nil())),
        NodePath::Subtitle => Some(format!("{}:Subtitle", Uuid::nil())),
        NodePath::Screen(text) => Some(format!("{}:{text:?}", Uuid::nil())),
        _ => None,
    }
}

/// Text on a card or in the heading. In the player it is plain text, and omitted when empty. In
/// the editor it is a click-to-type field: select the card first, then click the text.
#[component]
pub fn EditText(
    path: NodePath,
    value: String,
    placeholder: &'static str,
    class: &'static str,
) -> impl IntoView {
    let Some(ctx) = edit_ctx() else {
        if value.trim().is_empty() {
            return ().into_any();
        }
        return view! { <div class=class data-part=part_of(path)>{field_words(path, value)}</div> }
            .into_any();
    };

    let el = NodeRef::<html::Div>::new();
    let active = move || ctx.editing.get() == Some(path);
    let stored = style_of(path);
    let scale = use_context::<FrameLook>().map(|l| l.scale);
    let theme = use_context::<FrameLook>().map(|l| l.theme);
    // While typing, the style chosen so far shows at once. Free-hand text takes it on its box (its
    // size is not relative to anything), other text on the words.
    let free = matches!(path, NodePath::Layer(_));
    // The field's whole contents, written again on every redraw: the canvas reuses its elements,
    // and what was typed into one must not stay beside the new text.
    let html = words_html(&stored, &value);
    let restore = html.clone();
    Effect::new(move |_| {
        if !active() || free {
            return;
        }
        let style = ctx.typing_style.get();
        let css = theme
            .as_ref()
            .map_or_else(|| text_css(style), |theme| field_css(path, style, theme));
        if let Some(words) = el.get().and_then(|e| e.first_element_child()) {
            let _ = words.set_attribute("style", &css);
        }
    });
    let own = move || match (active(), free, scale) {
        (true, true, Some(scale)) => layer_css(ctx.typing_style.get(), &scale),
        _ => String::new(),
    };

    // Take the keyboard as soon as this becomes the field being edited (also right after the
    // canvas redraws, e.g. a new card whose title opens for typing).
    Effect::new(move |_| {
        if active() {
            if let Some(e) = el.get() {
                let _ = e.focus();
                // A canvas just redrawn is hidden until it has been measured, and a hidden box
                // cannot take the cursor: try again once it shows.
                request_animation_frame(move || {
                    let _ = e.focus();
                    set_caret(&e);
                });
            }
        }
    });

    let max = path.limit(use_context::<ShowKind>().unwrap_or(ShowKind::Products));
    Effect::new(move |_| {
        if let (true, Some(max), Some(field)) = (active(), max, el.get()) {
            counter(Some((&field, length(&field), max)));
        }
    });
    on_cleanup(move || {
        if ctx.editing.try_get_untracked().flatten() == Some(path) {
            counter(None);
        }
    });

    let commit = move || {
        if !active() {
            return;
        }
        counter(None);
        let text = el
            .get_untracked()
            .map(|e| e.inner_text())
            .unwrap_or_default();
        ctx.editing.set(None);
        caret::set_press(None);
        ctx.on_commit_text.run((path, text.trim().to_string()));
    };

    view! {
        <div
            node_ref=el
            class=format!("{class} tl2-field")
            class:tl2-typing=active
            contenteditable=move || active().then_some("plaintext-only")
            data-placeholder=placeholder
            title=move || active().then_some("Enter to finish · Esc to undo · Ctrl+B bold · Ctrl+I italic")
            style=own
            prop:innerHTML=html
            on:input=move |_| {
                if !active() {
                    return;
                }
                // Typing moves the cursor on from where the click put it.
                caret::set_press(None);
                if let Some(e) = el.get_untracked() {
                    let mut text = e.inner_text();
                    if let Some(max) = max {
                        // A paste can go past the end; typing is stopped before it does.
                        if length(&e) > max {
                            text = text.chars().take(max).collect();
                            e.set_inner_text(&text);
                            caret::caret_at_end(&e);
                        }
                        counter(Some((&e, length(&e), max)));
                    }
                    ctx.on_input_text.run((path, text));
                }
            }
            on:beforeinput=move |e| {
                let (Some(max), Some(field)) = (max, el.get_untracked()) else {
                    return;
                };
                let adds = matches!(
                    e.input_type().as_str(),
                    "insertText" | "insertParagraph" | "insertLineBreak"
                );
                let picked = web_sys::window()
                    .and_then(|w| w.get_selection().ok().flatten())
                    .is_some_and(|s| !s.is_collapsed());
                if active() && adds && !picked && length(&field) >= max {
                    e.prevent_default();
                }
            }
            on:click=move |e| {
                // A triple-click takes everything.
                if e.detail() >= 3 && ctx.editing.get_untracked() == Some(path) {
                    if let Some(field) = el.get_untracked() {
                        caret::select_all(&field);
                    }
                }
                // Free-hand text: its box decides what a click does.
                if matches!(path, NodePath::Layer(_)) {
                    return;
                }
                e.stop_propagation();
                // Already typing here: the click only places the cursor.
                if ctx.editing.get_untracked() == Some(path) {
                    return;
                }
                let owner = path.item();
                let selected_item = ctx.selected.get_untracked().and_then(NodePath::item);
                if matches!(
                    path,
                    NodePath::Heading | NodePath::Subtitle | NodePath::Screen(_)
                ) || (owner.is_some() && owner == selected_item)
                {
                    caret::set_press(Some(caret::Press {
                        x: e.client_x().into(),
                        y: e.client_y().into(),
                        word: e.detail() == 2,
                    }));
                    ctx.editing.set(Some(path));
                } else {
                    ctx.on_select.run(owner.map(NodePath::Item));
                }
            }
            // Straight to typing, also in a section that was not selected.
            on:dblclick=move |e| {
                if matches!(path, NodePath::Layer(_)) || ctx.editing.get_untracked() == Some(path) {
                    return;
                }
                e.stop_propagation();
                caret::set_press(Some(caret::Press {
                    x: e.client_x().into(),
                    y: e.client_y().into(),
                    word: true,
                }));
                ctx.editing.set(Some(path));
            }
            on:keydown=move |e| {
                if !active() {
                    return;
                }
                e.stop_propagation();
                if e.ctrl_key() || e.meta_key() {
                    let key = e.key().to_lowercase();
                    if key == "b" || key == "i" {
                        e.prevent_default();
                        ctx.on_style_key.run((path, key == "b"));
                    }
                    return;
                }
                match e.key().as_str() {
                    "Enter" => {
                        // Longer text has lines of its own, so Enter is a new line there.
                        if path.multiline() {
                            return;
                        }
                        e.prevent_default();
                        if !e.shift_key() {
                            if let Some(t) = el.get_untracked() {
                                let _ = t.blur();
                            }
                        }
                    }
                    "Escape" => {
                        e.prevent_default();
                        caret::set_press(None);
                        counter(None);
                        if let Some(t) = el.get_untracked() {
                            t.set_inner_html(&restore);
                        }
                        ctx.on_cancel_text.run(());
                        ctx.editing.set(None);
                    }
                    _ => {}
                }
            }
            on:blur=move |_| commit()
        ></div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cards_styled_words_show_only_while_they_still_match() {
        use frames_core::{Paragraph, Run, RunStyle};
        use leptos::tachys::view::RenderHtml;
        let owner = Owner::new();
        owner.set();
        let id = Uuid::new_v4();
        let mut runs = std::collections::BTreeMap::new();
        runs.insert(
            format!("{id}.title"),
            vec![Paragraph {
                runs: vec![
                    Run::plain("Hello "),
                    Run {
                        text: "world".into(),
                        style: RunStyle {
                            bold: Some(true),
                            ..RunStyle::default()
                        },
                    },
                ],
                ..Paragraph::default()
            }],
        );
        provide_context(
            FrameLook::new(&Theme::default(), 1920, 1080, Default::default()).with_runs(runs),
        );
        let path = NodePath::ItemField(id, Field::Title);
        let styled = field_words(path, "Hello world".into()).to_html();
        assert!(
            styled.contains("font-weight:700") && styled.contains("world"),
            "{styled}"
        );
        // The words were changed some other way: drawn plain, as an old card is.
        assert_eq!(field_words(path, "Changed".into()).to_html(), "Changed");
        // Another card has none of it.
        let other = NodePath::ItemField(Uuid::new_v4(), Field::Title);
        assert_eq!(
            field_words(other, "Hello world".into()).to_html(),
            "Hello world"
        );
    }

    #[test]
    fn typed_text_is_never_read_as_markup() {
        assert_eq!(words_html("", ""), "");
        assert_eq!(
            words_html("font-style:italic;", "<b> & co"),
            "<span style=\"font-style:italic;\">&lt;b&gt; &amp; co</span>"
        );
    }
}

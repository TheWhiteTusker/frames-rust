//! Edit mode. The editor provides an `EditCtx` through Leptos context; the player never does, so
//! the same views render exactly as before there. Everything that exists only for editing
//! (handles, the + buttons, the toolbar, placeholders, contenteditable) is created only when
//! `edit_ctx()` returns `Some`.

use crate::{
    caret,
    layer::{layer_css, text_css, Box4, FrameLook},
};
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
}

/// A part of the frame that can be selected or edited on the canvas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodePath {
    /// The heading block's title.
    Heading,
    /// The line under the heading.
    Subtitle,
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
            NodePath::Heading | NodePath::Subtitle | NodePath::Layer(_) => None,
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
            NodePath::ItemField(id, field) => {
                let name = match field {
                    Field::Year => "year",
                    Field::Title => "title",
                    Field::Subtitle => "subtitle",
                    Field::Text => "text",
                    Field::Body => "body",
                };
                Some(format!("{id}.{name}"))
            }
            NodePath::Item(_) | NodePath::Attachment(..) | NodePath::Layer(_) => None,
        }
    }
}

/// The CSS for the style a piece of text was given; empty when it has none.
pub(crate) fn style_of(path: NodePath) -> String {
    use_context::<FrameLook>()
        .and_then(|l| {
            path.style_key()
                .and_then(|k| l.styles.get(&k).copied())
                .map(text_css)
        })
        .unwrap_or_default()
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
    /// Open a free-hand item's menu under this rectangle of the window (`[left, top, bottom]`).
    pub on_layer_menu: Callback<(Uuid, [f64; 3])>,
    /// Open a section's menu under this rectangle.
    pub on_item_menu: Callback<(ItemId, [f64; 3])>,
}

/// Where the pressed button is on the window: `[left, top, bottom]`.
pub(crate) fn button_rect(e: &web_sys::MouseEvent) -> [f64; 3] {
    use leptos::wasm_bindgen::JsCast;
    e.target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .and_then(|t| t.closest("button").ok().flatten())
        .map_or(
            [
                e.client_x().into(),
                e.client_y().into(),
                e.client_y().into(),
            ],
            |b| {
                let r = b.get_bounding_client_rect();
                [r.left(), r.top(), r.bottom()]
            },
        )
}

/// Provided around a preview that sits inside the editor but must not be editable itself.
#[derive(Clone, Copy)]
pub struct EditOff;

pub fn edit_ctx() -> Option<EditCtx> {
    if use_context::<EditOff>().is_some() {
        return None;
    }
    use_context::<EditCtx>()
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
        return view! { <div class=class>{styled_text(style_of(path), value)}</div> }.into_any();
    };

    let el = NodeRef::<html::Div>::new();
    let active = move || ctx.editing.get() == Some(path);
    let stored = style_of(path);
    let scale = use_context::<FrameLook>().map(|l| l.scale);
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
        let css = text_css(ctx.typing_style.get());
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

    let commit = move || {
        if !active() {
            return;
        }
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
                    ctx.on_input_text.run((path, e.inner_text()));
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
                if matches!(path, NodePath::Heading | NodePath::Subtitle)
                    || (owner.is_some() && owner == selected_item)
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
                        // The longer text has paragraphs, so Enter is a new line there.
                        if matches!(path, NodePath::ItemField(_, Field::Body)) {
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
    fn typed_text_is_never_read_as_markup() {
        assert_eq!(words_html("", ""), "");
        assert_eq!(
            words_html("font-style:italic;", "<b> & co"),
            "<span style=\"font-style:italic;\">&lt;b&gt; &amp; co</span>"
        );
    }
}

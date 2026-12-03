//! Edit mode. The editor provides an `EditCtx` through Leptos context; the player never does, so
//! the same views render exactly as before there. Everything that exists only for editing
//! (handles, the + buttons, the toolbar, placeholders, contenteditable) is created only when
//! `edit_ctx()` returns `Some`.

use frames_core::{Extras, ItemId};
use leptos::{html, prelude::*};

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
}

impl NodePath {
    pub fn item(self) -> Option<ItemId> {
        match self {
            NodePath::Heading | NodePath::Subtitle => None,
            NodePath::Item(id) | NodePath::ItemField(id, _) | NodePath::Attachment(id, _) => {
                Some(id)
            }
        }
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
    /// Which kinds of attachment this frame's items may have.
    pub extras: Signal<Extras>,
    pub on_select: Callback<Option<NodePath>>,
    pub on_commit_text: Callback<(NodePath, String)>,
    pub on_insert_item: Callback<usize>,
    pub on_delete: Callback<NodePath>,
    pub on_move: Callback<(NodePath, isize)>,
    pub on_duplicate: Callback<NodePath>,
    pub on_add_attachment: Callback<(ItemId, &'static str)>,
    pub on_pick_media: Callback<NodePath>,
    /// Open the marker picker for an item, near this point of the window.
    pub on_open_marker: Callback<(ItemId, f64, f64)>,
    /// Add a picture or video to an item's gallery.
    pub on_add_media: Callback<ItemId>,
    /// Choose another file for this place in an item's gallery.
    pub on_change_media: Callback<(ItemId, usize)>,
    /// On the details screen: go to the item before (-1) or after (1).
    pub on_detail_step: Callback<isize>,
    /// Leave the details screen.
    pub on_detail_back: Callback<()>,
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
        return view! { <div class=class>{value}</div> }.into_any();
    };

    let el = NodeRef::<html::Div>::new();
    let active = move || ctx.editing.get() == Some(path);
    let original = value.clone();

    // Take the keyboard as soon as this becomes the field being edited (also right after the
    // canvas redraws, e.g. a new card whose title opens for typing).
    Effect::new(move |_| {
        if active() {
            if let Some(e) = el.get() {
                let _ = e.focus();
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
        ctx.on_commit_text.run((path, text.trim().to_string()));
    };

    view! {
        <div
            node_ref=el
            class=format!("{class} tl2-field")
            class:tl2-typing=active
            contenteditable=move || active().then_some("plaintext-only")
            data-placeholder=placeholder
            on:click=move |e| {
                e.stop_propagation();
                let owner = path.item();
                let selected_item = ctx.selected.get_untracked().and_then(NodePath::item);
                if matches!(path, NodePath::Heading | NodePath::Subtitle)
                    || (owner.is_some() && owner == selected_item)
                {
                    ctx.editing.set(Some(path));
                } else {
                    ctx.on_select.run(owner.map(NodePath::Item));
                }
            }
            on:keydown=move |e| {
                if !active() {
                    return;
                }
                e.stop_propagation();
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
                        if let Some(t) = el.get_untracked() {
                            t.set_inner_text(&original);
                        }
                        ctx.editing.set(None);
                    }
                    _ => {}
                }
            }
            on:blur=move |_| commit()
        >
            {value}
        </div>
    }
    .into_any()
}

//! The Design editor, in the same frame as the Interactive one: header with Edit | Preview, the
//! icon rail and its panels, a toolbar that follows the selection, and the page.

mod canvas;
mod geom;
mod ops;
mod pages;
mod panels;
mod state;
mod table;
mod toolbar;

use super::{
    fields::{Accept, MediaPicker},
    overlays,
    state::{follow_name, leave_doc, queue_name, send_name, Save},
};
use crate::{
    api::{FrameDoc, FrameItem},
    dialogs::PushDialog,
};
use frames_core::{Align, DesignFrame, ElementKind};
use geom::Edge;
use leptos::{ev, prelude::*, wasm_bindgen::JsCast, web_sys};
use state::DEd;
use uuid::Uuid;

/// What a picture or video is being chosen for.
#[derive(Clone, Copy)]
enum Target {
    Element(Uuid),
    Background,
}

/// A frame made before Design frames had content may lack its size; start it afresh.
pub fn load_design(doc: &FrameDoc) -> DesignFrame {
    serde_json::from_value::<DesignFrame>(doc.content.clone()).unwrap_or_else(|_| {
        let theme = serde_json::from_value(doc.content["theme"].clone()).unwrap_or_default();
        DesignFrame::new(doc.width, doc.height, theme)
    })
}

/// Whether a drag carries this kind of thing.
fn carries(e: &ev::DragEvent, kind: &str) -> bool {
    e.data_transfer()
        .is_some_and(|d| d.types().includes(&kind.into(), 0))
}

/// Change the size or alignment of the selected text.
fn text_key(ed: DEd, change: impl Fn(&mut u32, &mut Align)) {
    ed.edit_selected("", |el| {
        if let ElementKind::Text { size, align, .. } = &mut el.kind {
            change(size, align);
        }
    });
}

/// The size the canvas is drawn at, read off the page itself.
fn drawn_scale(ed: DEd) -> f64 {
    let width = ed.frame.with_untracked(|f| f64::from(f.width));
    document()
        .query_selector(".dc-surface")
        .ok()
        .flatten()
        .map_or(1.0, |el| f64::from(el.client_width()) / width)
}

/// Keys for the page. None of it applies while typing in a box.
fn key(ed: DEd, e: &ev::KeyboardEvent) -> bool {
    let key = e.key().to_lowercase();
    let selected = !ed.sel.with_untracked(Vec::is_empty);
    if e.ctrl_key() || e.meta_key() {
        match key.as_str() {
            "m" => ed.add_page(),
            "d" if e.shift_key() => ed.duplicate_page(),
            "delete" | "backspace" => ed.delete_page(),
            "0" => ed.zoom.set(None),
            "=" | "+" => ed.zoom_step(true, drawn_scale(ed)),
            "-" | "_" => ed.zoom_step(false, drawn_scale(ed)),
            "h" if e.shift_key() && selected => ed.toggle_hidden(),
            "l" if e.shift_key() && selected => text_key(ed, |_, a| *a = Align::Left),
            "e" if e.shift_key() && selected => text_key(ed, |_, a| *a = Align::Center),
            "r" if e.shift_key() && selected => text_key(ed, |_, a| *a = Align::Right),
            ">" | "." if e.shift_key() && selected => text_key(ed, |s, _| *s = (*s + 4).min(600)),
            "<" | "," if e.shift_key() && selected => {
                text_key(ed, |s, _| *s = s.saturating_sub(4).max(8))
            }
            "z" if e.shift_key() => ed.redo(),
            "z" => ed.undo(),
            "y" => ed.redo(),
            "a" => ed.select_all(),
            "c" if selected => ed.copy(),
            "v" if ed.has_clipboard() => ed.paste(),
            "d" if selected => ed.duplicate(),
            "g" if e.shift_key() => ed.ungroup(),
            "g" => ed.group(),
            "l" if selected => ed.toggle_lock(),
            "]" if selected => ed.restack(true),
            "[" if selected => ed.restack(false),
            "b" | "i" if selected => ed.edit_selected("", |el| {
                if let ElementKind::Text { bold, italic, .. } = &mut el.kind {
                    let flag = if key == "b" { bold } else { italic };
                    *flag = !*flag;
                }
            }),
            _ => return false,
        }
        return true;
    }
    if e.alt_key() {
        if !selected {
            return false;
        }
        match key.as_str() {
            "h" if e.shift_key() => ed.distribute(true),
            "v" if e.shift_key() => ed.distribute(false),
            "a" => ed.align(Edge::Left),
            "h" => ed.align(Edge::Centre),
            "d" => ed.align(Edge::Right),
            "w" => ed.align(Edge::Top),
            "v" => ed.align(Edge::Middle),
            "s" => ed.align(Edge::Bottom),
            _ => return false,
        }
        return true;
    }
    match key.as_str() {
        "pageup" => ed.turn_page(-1),
        "pagedown" => ed.turn_page(1),
        _ => return selected && selection_key(ed, &key, e.shift_key()),
    }
    true
}

/// Keys that act on what is selected.
fn selection_key(ed: DEd, key: &str, shift: bool) -> bool {
    let step = if shift { 10.0 } else { 1.0 };
    match key {
        "delete" | "backspace" => ed.delete(),
        "escape" => ed.select(Vec::new()),
        "arrowleft" => ed.nudge(-step, 0.0),
        "arrowright" => ed.nudge(step, 0.0),
        "arrowup" => ed.nudge(0.0, -step),
        "arrowdown" => ed.nudge(0.0, step),
        "enter" => match ed.sel.get_untracked().as_slice() {
            [one]
                if ed.page_now(|_, p| {
                    ops::find(p, *one)
                        .is_some_and(|e| !e.locked && matches!(e.kind, ElementKind::Text { .. }))
                }) =>
            {
                ed.editing.set(Some(*one))
            }
            _ => return false,
        },
        _ => return false,
    }
    true
}

#[component]
pub fn DesignWorkspace(doc: FrameDoc) -> impl IntoView {
    let ed = DEd::new(doc.id, load_design(&doc));
    on_cleanup(move || leave_doc(&ed.url()));
    provide_context(frames_render::MediaKinds::default());

    let name = RwSignal::new(doc.name.clone());
    let name_error = RwSignal::new(None::<String>);
    // The name saves as it is typed, so closing the tab with the box still open keeps it.
    let url = StoredValue::new(ed.url());
    follow_name(&url.get_value(), name_error);
    let type_name = move || queue_name(&url.get_value(), &name.get_untracked());
    let rename = move || {
        type_name();
        send_name(&url.get_value());
    };
    let pushing = RwSignal::new(false);
    let templating = RwSignal::new(false);
    let previewing = RwSignal::new(false);
    let want_preview = RwSignal::new(false);
    // The preview shows what is saved, so wait for any pending save first.
    Effect::new(move |_| {
        if want_preview.get() && ed.save.get() == Save::Saved {
            want_preview.set(false);
            previewing.set(true);
        }
    });
    let open_preview = move || {
        ed.editing.set(None);
        want_preview.set(true);
        if ed.save.get_untracked() != Save::Saved {
            ed.save_now();
        }
    };

    let panel = RwSignal::new(Some(panels::Panel::Elements));
    let widths = super::edges::widths();
    // Where the menu opens, and whether it is the short one under the mini bar's ⋯.
    let context = RwSignal::new(None::<([f64; 3], bool)>);
    let picking = RwSignal::new(None::<Target>);
    let touch = Memo::new(move |_| match ed.selected().as_slice() {
        [e] if matches!(e.kind, frames_core::ElementKind::Touch(_)) => Some(e.id),
        _ => None,
    });

    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            .is_some_and(|el| {
                el.is_content_editable()
                    || matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
            });
        if e.key() == "Escape" && previewing.get_untracked() {
            previewing.set(false);
            return;
        }
        let busy = previewing.get_untracked()
            || pushing.get_untracked()
            || templating.get_untracked()
            || picking.get_untracked().is_some()
            || document()
                .query_selector(".fx-modal, .fx-menu, .fx-popover")
                .ok()
                .flatten()
                .is_some();
        if typing || busy {
            return;
        }
        if (e.ctrl_key() || e.meta_key()) && e.key() == "Enter" {
            e.prevent_default();
            open_preview();
            return;
        }
        // Words left open (a toolbar button has the focus) are kept as they are.
        if e.key() == "Escape" && ed.editing.get_untracked().is_some() {
            ed.editing.set(None);
            return;
        }
        if key(ed, &e) {
            e.prevent_default();
        } else if e.key() == "Escape" && panel.get_untracked().is_some() {
            panel.set(None);
        }
    });
    on_cleanup(move || keys.remove());

    let push_item = FrameItem {
        brand_id: None,
        brand_name: None,
        theme_outdated: false,
        id: doc.id,
        name: doc.name.clone(),
        slug: doc.slug.clone(),
        kind: doc.kind,
        main_type: None,
        width: 0,
        height: 0,
        preview: serde_json::Value::Null,
        updated_at: String::new(),
    };
    // A template has no address of its own, so the player is told its id.
    let play_slug = if ed.template {
        format!("template:{}", doc.id)
    } else {
        doc.slug.clone()
    };
    let brand_id = doc.brand_id;

    let menu = move |(at, more): ([f64; 3], bool)| {
        let close = Callback::new(move |()| context.set(None));
        let row = move |words: &'static str, off: bool, run: fn(DEd)| {
            view! {
                <button
                    type="button"
                    role="menuitem"
                    disabled=off
                    on:click=move |_| {
                        context.set(None);
                        run(ed);
                    }
                >
                    {words}
                </button>
            }
        };
        let none = ed.sel.with_untracked(Vec::is_empty);
        let several = ed.sel.with_untracked(Vec::len) > 1;
        let locked = ed.all_locked();
        if more {
            return view! {
                <crate::ui::Menu on_close=close at>
                    {row(if locked { "Unlock (Ctrl+L)" } else { "Lock (Ctrl+L)" }, false, |ed| ed.toggle_lock())}
                    {row("Bring to front (Ctrl+])", false, |ed| ed.restack(true))}
                    {row("Send to back (Ctrl+[)", false, |ed| ed.restack(false))}
                    {row("Hide or show (Ctrl+Shift+H)", false, |ed| ed.toggle_hidden())}
                </crate::ui::Menu>
            }
            .into_any();
        }
        view! {
                <crate::ui::Menu on_close=close at>
                    {row("Duplicate (Ctrl+D)", none, |ed| ed.duplicate())}
                    {row("Copy (Ctrl+C)", none, |ed| ed.copy())}
                    {row("Paste (Ctrl+V)", !ed.has_clipboard(), |ed| ed.paste())}
                    {row("Delete (Del)", none || locked, |ed| ed.delete())}
                    {row(
                        if locked { "Unlock (Ctrl+L)" } else { "Lock (Ctrl+L)" },
                        none,
                        |ed| ed.toggle_lock(),
                    )}
                    {row("Bring to front (Ctrl+])", none, |ed| ed.restack(true))}
                    {row("Send to back (Ctrl+[)", none, |ed| ed.restack(false))}
                    {row("Hide or show (Ctrl+Shift+H)", none, |ed| ed.toggle_hidden())}
                    {row("Group (Ctrl+G)", !several, |ed| ed.group())}
                    {row("Ungroup (Ctrl+Shift+G)", none, |ed| ed.ungroup())}
                </crate::ui::Menu>
        }
        .into_any()
    };

    let chooser = move |target: Target| {
        let accept = match target {
            Target::Background => Accept::Any,
            Target::Element(id) => {
                let video = ed.page_now(|_, p| {
                    ops::find(p, id).is_some_and(|e| matches!(e.kind, ElementKind::Video { .. }))
                });
                if video {
                    Accept::Video
                } else {
                    Accept::Image
                }
            }
        };
        view! {
            <MediaPicker
                kinds=ed.kinds
                accept
                on_close=Callback::new(move |()| picking.set(None))
                on_pick=Callback::new(move |media| {
                    ed.refresh_kinds();
                    match target {
                        Target::Background => ed.edit_page("", |p| p.background_media = Some(media)),
                        Target::Element(id) => ed.set_picture(id, media),
                    }
                    picking.set(None);
                })
            />
        }
    };

    let switch = move || {
        view! {
            <overlays::ViewSwitch
                previewing
                want_preview
                on_preview=Callback::new(move |()| open_preview())
            />
        }
    };

    view! {
        <div class="fx-editor">
            <overlays::EditorHeader
                template=ed.template
                name
                on_type=Callback::new(move |()| type_name())
                on_rename=Callback::new(move |()| rename())
                can_undo=Signal::derive(move || ed.can_undo())
                can_redo=Signal::derive(move || ed.can_redo())
                on_undo=Callback::new(move |()| ed.undo())
                on_redo=Callback::new(move |()| ed.redo())
                save=ed.save
                on_retry=Callback::new(move |()| ed.save_now())
                on_save_template=Callback::new(move |()| templating.set(true))
                on_push=Callback::new(move |()| pushing.set(true))
            />
            {ed.template.then(|| view! { <overlays::TemplateBanner /> })}
            {move || {
                ed.save_error.get().or(name_error.get()).map(|e| view! { <p class="fx-error fx-bar-error" role="alert">{e}</p> })
            }}
            <div class="fx-editor-body">
                <div class="fx-editor-panes fx-v2" class:fx-no-panel=move || panel.get().is_none()
                    class:dc-no-right=move || touch.get().is_none()
                    style=move || widths.get().style()>
                    <panels::Rail open=panel />
                    {move || panel.get().map(|p| view! { <panels::RailPanel ed panel=p /> })}
                    <section class="fx-pane fx-pane-preview" aria-label="Canvas">
                        <div class="dc-top">
                            <div class="fx-context-bar">
                                <div></div>
                                <div class="fx-tool-middle">{switch()}</div>
                                <div class="fx-tool-side" role="toolbar" aria-label="Settings for what is selected">
                                    <toolbar::Options ed picking />
                                </div>
                            </div>
                            <toolbar::Toolbar ed picking />
                        </div>
                        <canvas::Canvas ed context picking />
                        <pages::PagesBar ed />
                    </section>
                    // Only a touchpoint has a panel here; everything else is set above the canvas.
                    {move || {
                        touch.get().map(|id| view! {
                            <aside class="fx-pane fx-pane-props" aria-label="Touchpoint settings">
                                <panels::TouchPane ed id />
                            </aside>
                        })
                    }}
                    <super::edges::Edges
                        widths
                        left=Signal::derive(move || panel.get().is_some())
                        right=Signal::derive(move || touch.get().is_some())
                    />
                </div>
                {move || {
                    previewing
                        .get()
                        .then(|| {
                            view! {
                                <div class="fx-preview-over">
                                    <div class="fx-preview-top">{switch()}</div>
                                    <overlays::PreviewFrame
                                        slug=play_slug.clone()
                                        on_close=Callback::new(move |()| previewing.set(false))
                                    />
                                </div>
                            }
                        })
                }}
            </div>
            {move || context.get().map(menu)}
            {move || picking.get().map(chooser)}
            {move || {
                templating
                    .get()
                    .then(|| {
                        view! {
                            <overlays::TemplateDialog
                                frame=doc.id
                                brand=brand_id
                                default_name=name.get_untracked()
                                on_close=Callback::new(move |()| templating.set(false))
                            />
                        }
                    })
            }}
            {move || {
                pushing
                    .get()
                    .then(|| {
                        let mut item = push_item.clone();
                        item.name = name.get_untracked();
                        view! { <PushDialog frame=item on_close=Callback::new(move |()| pushing.set(false)) /> }
                    })
            }}
        </div>
    }
}

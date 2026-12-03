//! The editor at `/edit/{slug}`: an icon rail with its panel, the canvas, and the properties of
//! whatever is selected.

mod design;
mod fields;
mod map_dialog;
mod marker;
mod model;
mod overlays;
mod pad;
mod props;
mod rail;
mod state;
mod tree;

use crate::{
    api::{self, FrameDoc, FrameItem},
    dialogs::PushDialog,
    icons::Icon,
};
use frames_core::{FrameKind, InteractiveFrame};
use frames_render::{EditCtx, Field, NodePath, Still, StillScreen};
use leptos::{ev, prelude::*, task::spawn_local, wasm_bindgen::JsCast};
use leptos_router::hooks::use_params_map;
use props::Props;
/// What a media choice on the canvas is for.
#[derive(Clone, Copy)]
enum PickFor {
    Cover,
    Marker,
    Gallery,
    /// The gallery file at this place.
    Replace(usize),
}

use state::{BrandNote, Editor, Save, Sel, TemplateMode};

/// Opens a loaded frame (or template) in the editor that suits its kind.
fn open_doc(d: FrameDoc) -> AnyView {
    if d.kind == FrameKind::Design {
        return view! { <design::DesignWorkspace doc=d /> }.into_any();
    }
    match serde_json::from_value::<InteractiveFrame>(d.content.clone()) {
        Ok(frame) => view! { <Workspace doc=d frame /> }.into_any(),
        Err(e) => view! {
            <section class="fx-editor-note">
                <p class="fx-error" role="alert">
                    {format!("This frame's content could not be read ({e}).")}
                </p>
                <a class="fx-btn" href="/frames">"Back to frames"</a>
            </section>
        }
        .into_any(),
    }
}

fn loading() -> AnyView {
    view! { <p class="fx-hint fx-editor-note" role="status">"Loading…"</p> }.into_any()
}

fn load_failed(e: String, back: &str) -> AnyView {
    view! {
        <section class="fx-editor-note">
            <p class="fx-error" role="alert">{e}</p>
            <a class="fx-btn" href=back.to_string()>"Back"</a>
        </section>
    }
    .into_any()
}

#[component]
pub fn EditPage() -> impl IntoView {
    let params = use_params_map();
    let slug = move || params.with(|p| p.get("slug")).unwrap_or_default();
    let doc = RwSignal::new(None::<Result<FrameDoc, String>>);
    Effect::new(move |_| {
        let slug = slug();
        doc.set(None);
        spawn_local(async move {
            doc.set(Some(api::frame_by_slug(&slug).await));
        });
    });

    move || match doc.get() {
        None => loading(),
        Some(Err(e)) => load_failed(e, "/frames"),
        Some(Ok(d)) => open_doc(d),
    }
}

/// The editor open on a template (from the Templates tab). Saves go to the template.
#[component]
pub fn EditTemplatePage() -> impl IntoView {
    provide_context(TemplateMode);
    let params = use_params_map();
    let doc = RwSignal::new(None::<Result<FrameDoc, String>>);
    Effect::new(move |_| {
        let id = params
            .with(|p| p.get("id"))
            .and_then(|i| i.parse::<uuid::Uuid>().ok());
        doc.set(None);
        spawn_local(async move {
            let Some(id) = id else {
                doc.set(Some(Err("There is no template at this address.".into())));
                return;
            };
            doc.set(Some(api::template(id).await.map(|t| {
                let side = |k: &str| t.content[k].as_u64().unwrap_or(1920) as u32;
                FrameDoc {
                    id: t.id,
                    name: t.name.clone(),
                    slug: String::new(),
                    kind: if t.kind == "design" {
                        FrameKind::Design
                    } else {
                        FrameKind::Interactive
                    },
                    brand_id: t.brand_id,
                    theme_id: None,
                    brand_name: None,
                    width: side("width"),
                    height: side("height"),
                    theme_outdated: false,
                    content: t.content,
                }
            })));
        });
    });
    move || match doc.get() {
        None => loading(),
        Some(Err(e)) => load_failed(e, "/frames/templates"),
        Some(Ok(d)) => open_doc(d),
    }
}

fn save_label(save: Save) -> &'static str {
    match save {
        Save::Saved => "Saved",
        Save::Waiting => "Unsaved changes…",
        Save::Saving => "Saving…",
        Save::Failed => "Could not save",
    }
}

#[component]
fn Workspace(doc: FrameDoc, frame: InteractiveFrame) -> impl IntoView {
    let mut frame = frame;
    // Frames saved before items kept their colour get one before anything can move.
    frame.assign_colours();
    let ed = Editor::new(doc.id, frame);
    provide_context(BrandNote {
        brand: RwSignal::new(doc.brand_id.filter(|_| !ed.template)),
        brand_name: RwSignal::new(doc.brand_name.clone().unwrap_or_default()),
        theme: RwSignal::new(doc.theme_id.filter(|_| !ed.template)),
        outdated: RwSignal::new(doc.theme_outdated),
    });
    let main_type = ed.frame.with_untracked(InteractiveFrame::main_type);

    let name = RwSignal::new(doc.name.clone());
    let name_error = RwSignal::new(None::<String>);
    let rename = move || {
        let value = name.get_untracked().trim().to_string();
        if value.is_empty() {
            return;
        }
        spawn_local(async move {
            name_error.set(if ed.template {
                api::rename_template(doc.id, &value).await.err()
            } else {
                api::rename(doc.id, &value).await.err()
            });
        });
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
    let open_preview = move |_| {
        want_preview.set(true);
        if ed.save.get_untracked() != Save::Saved {
            ed.save_now();
        }
    };

    // Which rail panel is pinned open, and whether the canvas shows the selected item's details.
    let panel = RwSignal::new(Some(rail::Panel::Items));
    let details = RwSignal::new(false);

    // ---- Editing on the canvas ----
    let zoom = RwSignal::new(None::<f64>);
    let picking = RwSignal::new(None::<(uuid::Uuid, PickFor)>);
    // The map being edited on the canvas: its item and place in the media.
    let mapping = RwSignal::new(None::<(uuid::Uuid, usize)>);
    let extent = RwSignal::new((0.0f64, 0.0f64));
    let revealed = RwSignal::new(None::<uuid::Uuid>);
    let toast = RwSignal::new(false);
    let toast_gen = StoredValue::new(0u32);
    let editing = RwSignal::new(None::<NodePath>);
    // The item whose marker is being chosen, and where on the window to show the choices.
    let marking = RwSignal::new(None::<(uuid::Uuid, f64, f64)>);
    let scroll = RwSignal::new(0.0f64);

    let selected_item = move || match ed.valid_sel() {
        Sel::Item(id) | Sel::Attach(id, _) => Some(id),
        _ => None,
    };
    let select = move |path: Option<NodePath>| {
        editing.set(None);
        ed.select(match path {
            None | Some(NodePath::Heading | NodePath::Subtitle) => Sel::Main,
            Some(NodePath::Item(id) | NodePath::ItemField(id, _)) => Sel::Item(id),
            Some(NodePath::Attachment(id, n)) => Sel::Attach(id, n),
        });
    };
    let delete = move |path: NodePath| match path {
        NodePath::Heading | NodePath::Subtitle => {}
        NodePath::Attachment(id, n) => {
            ed.edit_detail("", id, |d| {
                if n < d.attachments.len() {
                    d.attachments.remove(n);
                }
            });
            ed.select(Sel::Item(id));
        }
        NodePath::Item(id) | NodePath::ItemField(id, _) => {
            ed.edit("", |f| model::remove_item(f, id));
            ed.select(Sel::Main);
            toast.set(true);
            toast_gen.update_value(|g| *g += 1);
            let mine = toast_gen.get_value();
            set_timeout(
                move || {
                    if toast_gen.get_value() == mine {
                        toast.set(false);
                    }
                },
                std::time::Duration::from_secs(6),
            );
        }
    };
    let move_by =
        move |id: uuid::Uuid, delta: isize| ed.edit("", |f| model::move_item(f, id, delta));
    let duplicate = move |id: uuid::Uuid| {
        let mut copy = None;
        ed.edit("", |f| copy = model::duplicate_item(f, id));
        if let Some(copy) = copy {
            ed.select(Sel::Item(copy));
        }
    };
    let commit_text = move |(path, text): (NodePath, String)| match path {
        NodePath::Subtitle => {
            if ed.frame.with_untracked(|f| f.subtitle != text) {
                ed.edit("", |f| f.subtitle = text);
            }
        }
        // A frame with its own heading changes that; otherwise the heading is the name.
        NodePath::Heading if ed.frame.with_untracked(|f| !f.heading.is_empty()) => {
            if ed.frame.with_untracked(|f| f.heading != text) {
                ed.edit("", |f| f.heading = text);
            }
        }
        NodePath::Heading => {
            if !text.is_empty() && name.get_untracked() != text {
                name.set(text);
                rename();
            }
        }
        NodePath::ItemField(id, Field::Year) => {
            ed.edit("", |f| model::set_year_text(f, id, &text));
        }
        NodePath::ItemField(id, Field::Title)
            if ed.read_detail(id, |d| d.title != text) == Some(true) =>
        {
            ed.edit_detail("", id, |d| d.title = text);
        }
        NodePath::ItemField(id, Field::Text) => {
            ed.edit("", |f| model::set_text(f, id, &text));
        }
        NodePath::ItemField(id, Field::Body)
            if ed.read_detail(id, |d| d.body != text) == Some(true) =>
        {
            ed.edit_detail("", id, |d| d.body = text);
        }
        NodePath::ItemField(id, Field::Subtitle)
            if ed.read_detail(id, |d| d.subtitle != text) == Some(true) =>
        {
            ed.edit_detail("", id, |d| d.subtitle = text);
        }
        _ => {}
    };
    let insert = move |index: usize| {
        let mut id = None;
        ed.edit("", |f| id = Some(model::insert_item(f, index)));
        if let Some(id) = id {
            ed.select(Sel::Item(id));
            editing.set(Some(NodePath::ItemField(id, Field::Title)));
        }
    };

    provide_context(EditCtx {
        selected: Signal::derive(move || match ed.valid_sel() {
            Sel::Item(id) => Some(NodePath::Item(id)),
            Sel::Attach(id, n) => Some(NodePath::Attachment(id, n)),
            _ => None,
        }),
        hover: Signal::derive(move || match ed.hover.get() {
            Some(Sel::Item(id) | Sel::Attach(id, _)) => Some(id),
            _ => None,
        }),
        editing,
        scroll,
        extent,
        revealed,
        extras: Signal::derive(move || ed.frame.with(|f| f.extras)),
        on_select: Callback::new(select),
        on_commit_text: Callback::new(commit_text),
        on_insert_item: Callback::new(insert),
        on_delete: Callback::new(delete),
        on_move: Callback::new(move |(path, delta): (NodePath, isize)| {
            if let Some(id) = path.item() {
                move_by(id, delta);
            }
        }),
        on_duplicate: Callback::new(move |path: NodePath| {
            if let Some(id) = path.item() {
                duplicate(id);
            }
        }),
        on_add_attachment: Callback::new(move |(id, kind): (uuid::Uuid, &'static str)| {
            model::add_attachment(ed, id, kind);
        }),
        on_pick_media: Callback::new(move |path: NodePath| {
            picking.set(path.item().map(|id| (id, PickFor::Cover)));
        }),
        on_open_marker: Callback::new(move |at: (uuid::Uuid, f64, f64)| marking.set(Some(at))),
        on_add_media: Callback::new(move |id: uuid::Uuid| {
            picking.set(Some((id, PickFor::Gallery)))
        }),
        on_change_media: Callback::new(move |(id, at): (uuid::Uuid, usize)| {
            let map = ed.read_detail(id, |d| d.media.get(at).is_some_and(|m| m.map.is_some()));
            if map == Some(true) {
                mapping.set(Some((id, at)));
            } else {
                picking.set(Some((id, PickFor::Replace(at))));
            }
        }),
        on_detail_step: Callback::new(move |by: isize| {
            let ids: Vec<_> = ed
                .frame
                .with_untracked(|f| model::items(f).into_iter().map(|x| x.0).collect());
            let next = selected_item()
                .and_then(|id| ids.iter().position(|i| *i == id))
                .and_then(|at| at.checked_add_signed(by))
                .and_then(|at| ids.get(at));
            if let Some(id) = next {
                editing.set(None);
                ed.select(Sel::Item(*id));
            }
        }),
        on_detail_back: Callback::new(move |()| {
            editing.set(None);
            details.set(false);
        }),
    });

    // Keyboard: Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo; arrows, Delete, Escape and Ctrl+D
    // work on the selected card. None of it applies while typing in a box (which has its own undo).
    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::HtmlElement>().ok())
            .is_some_and(|el| {
                el.is_content_editable()
                    || matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
            });
        if e.key() == "Escape" && previewing.get_untracked() {
            previewing.set(false);
            return;
        }
        if typing
            || previewing.get_untracked()
            || pushing.get_untracked()
            || templating.get_untracked()
            || picking.get_untracked().is_some()
            || marking.get_untracked().is_some()
            || document()
                .query_selector(".fx-modal")
                .ok()
                .flatten()
                .is_some()
        {
            return;
        }
        if e.ctrl_key() || e.meta_key() {
            match e.key().to_lowercase().as_str() {
                "z" if e.shift_key() => ed.redo(),
                "z" => ed.undo(),
                "y" => ed.redo(),
                "d" => {
                    let Some(id) = selected_item() else { return };
                    duplicate(id);
                }
                _ => return,
            }
            e.prevent_default();
            return;
        }
        if e.key() == "Escape" && panel.get_untracked().is_some() {
            panel.set(None);
            e.prevent_default();
            return;
        }
        let Some(id) = selected_item() else { return };
        let ids: Vec<_> = ed
            .frame
            .with(|f| model::items(f).into_iter().map(|x| x.0).collect());
        let Some(at) = ids.iter().position(|i| *i == id) else {
            return;
        };
        match e.key().as_str() {
            "ArrowLeft" | "ArrowRight" => {
                let step: isize = if e.key() == "ArrowLeft" { -1 } else { 1 };
                if e.alt_key() {
                    move_by(id, step);
                } else if let Some(next) = at.checked_add_signed(step).and_then(|n| ids.get(n)) {
                    ed.select(Sel::Item(*next));
                }
            }
            "Delete" | "Backspace" => delete(NodePath::Item(id)),
            "Escape" => ed.select(Sel::Main),
            _ => return,
        }
        e.prevent_default();
    });
    on_cleanup(move || keys.remove());

    // Which of the frame's screens the canvas shows.
    let screen = Memo::new(move |_| match ed.valid_sel() {
        Sel::Welcome => StillScreen::Welcome,
        Sel::Item(id) | Sel::Attach(id, _) if details.get() => ed
            .frame
            .with(|f| model::items(f).iter().position(|(i, _)| *i == id))
            .map_or(StillScreen::Main, StillScreen::Detail),
        _ => StillScreen::Main,
    });
    let show_welcome = move |_| {
        details.set(false);
        ed.select(Sel::Welcome);
    };
    let show_main = move |_| {
        details.set(false);
        if ed.valid_sel() == Sel::Welcome {
            ed.select(Sel::Main);
        }
    };
    let show_details = move |_| {
        details.set(true);
        if selected_item().is_none() {
            let first = ed
                .frame
                .with_untracked(|f| model::items(f).first().map(|x| x.0));
            if let Some(id) = first {
                ed.select(Sel::Item(id));
            }
        }
    };
    let main_name = match main_type {
        frames_core::MainType::Timeline => "Timeline",
        frames_core::MainType::Showcase => "Showcase",
    };

    let preview = move || {
        let frame = ed.frame.get();
        let title = name.get();
        // Outline the item that is selected, or hovered in the tree.
        let marked = Signal::derive(move || {
            let (Sel::Item(id) | Sel::Attach(id, _)) =
                ed.hover.get().unwrap_or_else(|| ed.valid_sel())
            else {
                return None;
            };
            ed.frame
                .with(|f| model::items(f).iter().position(|(i, _)| *i == id))
        });
        // Clicking an item in the preview selects it.
        let pick = Callback::new(move |ix: usize| {
            let id = ed
                .frame
                .with_untracked(|f| model::items(f).get(ix).map(|x| x.0));
            if let Some(id) = id {
                ed.select(Sel::Item(id));
            }
        });
        let zoom = zoom.get().unwrap_or(0.0);
        let screen = screen.get();
        view! { <Still frame title kinds=ed.kinds.get() on_pick=pick marked zoom screen /> }
    };

    let push_item = FrameItem {
        brand_id: None,
        brand_name: None,
        theme_outdated: false,
        id: doc.id,
        name: doc.name.clone(),
        slug: doc.slug.clone(),
        kind: doc.kind,
        main_type: Some(main_type),
        width: 0,
        height: 0,
        preview: serde_json::Value::Null,
    };
    let play_slug = doc.slug.clone();
    let brand_id = doc.brand_id;
    let size_text = move || ed.frame.with(|f| format!("{} × {}", f.width, f.height));

    view! {
        <div class="fx-editor">
            <header class="fx-editor-bar fx-v2">
                <div class="fx-bar-start">
                    <a
                        class="fx-icon-btn"
                        href=if ed.template { "/frames/templates" } else { "/frames" }
                        title=if ed.template { "Back to templates" } else { "Back to frames" }
                        aria-label=if ed.template { "Back to templates" } else { "Back to frames" }
                    >
                        <Icon name="back" />
                    </a>
                    <crate::ui::Input class="fx-editor-name"
                        attr:aria-label="Frame name"
                        attr:placeholder="Untitled"
                        attr:title=move || name.get()
                        prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e))
                        on:change=move |_| rename() {..} type="text" />
                    <button
                        type="button"
                        class="fx-icon-btn"
                        title="Undo (Ctrl+Z)"
                        aria-label="Undo"
                        disabled=move || !ed.can_undo()
                        on:click=move |_| ed.undo()
                    >
                        <Icon name="undo" />
                    </button>
                    <button
                        type="button"
                        class="fx-icon-btn"
                        title="Redo (Ctrl+Y)"
                        aria-label="Redo"
                        disabled=move || !ed.can_redo()
                        on:click=move |_| ed.redo()
                    >
                        <Icon name="redo" />
                    </button>
                </div>
                // A template has no screen of its own to preview.
                {(!ed.template)
                    .then(|| {
                        view! {
                            <div class="fx-switch" role="group" aria-label="Edit or preview">
                                <button
                                    type="button"
                                    class:on=move || !previewing.get() && !want_preview.get()
                                    on:click=move |_| {
                                        want_preview.set(false);
                                        previewing.set(false);
                                    }
                                >
                                    "Edit"
                                </button>
                                <button
                                    type="button"
                                    class:on=move || previewing.get()
                                    on:click=open_preview
                                >
                                    "Preview"
                                </button>
                            </div>
                        }
                    })}
                <div class="fx-bar-end">
                    <span
                        class="fx-save-icon"
                        class:fx-error=move || ed.save.get() == Save::Failed
                        class:spinning=move || ed.save.get() == Save::Saving
                        role="status"
                        title=move || save_label(ed.save.get())
                        aria-label=move || save_label(ed.save.get())
                    >
                        {move || {
                            let icon = match ed.save.get() {
                                Save::Saved => "saved",
                                Save::Failed => "warning",
                                Save::Waiting | Save::Saving => "saving",
                            };
                            view! { <Icon name=icon /> }
                        }}
                    </span>
                    {move || {
                        (ed.save.get() == Save::Failed)
                            .then(|| {
                                view! {
                                    <crate::ui::Button on:click=move |_| ed.save_now()>
                                        "Try again"
                                    </crate::ui::Button>
                                }
                            })
                    }}
                    <overlays::BarActions
                        template=ed.template
                        on_save_template=Callback::new(move |()| templating.set(true))
                        on_push=Callback::new(move |()| pushing.set(true))
                    />
                </div>
            </header>
            {ed.template.then(|| view! { <overlays::TemplateBanner /> })}
            {move || {
                ed.save_error.get().or(name_error.get()).map(|e| view! { <p class="fx-error fx-bar-error" role="alert">{e}</p> })
            }}
            <div class="fx-editor-body">
                <div class="fx-editor-panes fx-v2" class:fx-no-panel=move || panel.get().is_none()>
                    <rail::Rail
                        open=panel
                        timeline=main_type == frames_core::MainType::Timeline
                    />
                    {move || panel.get().map(|p| view! { <rail::RailPanel ed panel=p /> })}
                    <section class="fx-pane fx-pane-preview" aria-label="Canvas">
                        <div
                            class="fx-preview-stage"
                            on:click=move |e| {
                                if e.target() == e.current_target() {
                                    ed.select(Sel::Main);
                                }
                            }
                        >
                            {preview}
                        </div>
                        {move || {
                            let (max, _) = extent.get();
                            (max > 0.0 && screen.get() == StillScreen::Main)
                                .then(|| {
                                    view! {
                                        <input
                                            type="range"
                                            class="fx-pan-range"
                                            aria-label="Scroll the timeline"
                                            min="0"
                                            max=format!("{max:.0}")
                                            step="1"
                                            prop:value=move || format!("{:.0}", scroll.get())
                                            on:input=move |e| {
                                                if let Ok(v) = event_target_value(&e).parse::<f64>() {
                                                    scroll.set(v);
                                                }
                                            }
                                        />
                                    }
                                })
                        }}
                        <div class="fx-seg fx-screen-tabs" role="tablist" aria-label="Screens">
                            <button
                                type="button"
                                role="tab"
                                aria-selected=move || (screen.get() == StillScreen::Welcome).to_string()
                                on:click=show_welcome
                            >
                                "Welcome"
                            </button>
                            <button
                                type="button"
                                role="tab"
                                aria-selected=move || (screen.get() == StillScreen::Main).to_string()
                                on:click=show_main
                            >
                                {main_name}
                            </button>
                            <button
                                type="button"
                                role="tab"
                                aria-selected=move || {
                                    matches!(screen.get(), StillScreen::Detail(_)).to_string()
                                }
                                on:click=show_details
                            >
                                "Details"
                            </button>
                        </div>
                        <div class="fx-preview-caption">
                            <span>{size_text}</span>
                            <span class="fx-seg fx-zoom" role="group" aria-label="Zoom">
                                {[("Fit", None), ("50%", Some(0.5)), ("100%", Some(1.0))]
                                    .into_iter()
                                    .map(|(label, z)| {
                                        view! {
                                            <button
                                                type="button"
                                                class="fx-zoom-btn"
                                                class:on=move || zoom.get() == z
                                                on:click=move |_| zoom.set(z)
                                            >
                                                {label}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </span>
                        </div>
                    </section>
                    <aside class="fx-pane fx-pane-props" aria-label="Properties">
                        <Props ed />
                    </aside>
                </div>
                {move || {
                    previewing
                        .get()
                        .then(|| {
                            view! {
                                <iframe
                                    class="fx-preview-mode"
                                    src=format!("/play/{}", play_slug)
                                    title="Preview"
                                ></iframe>
                            }
                        })
                }}
            </div>
            {move || {
                toast
                    .get()
                    .then(|| {
                        view! {
                            <div class="fx-toast" role="status">
                                "Deleted · "
                                <button
                                    type="button"
                                    class="fx-toast-undo"
                                    on:click=move |_| {
                                        toast.set(false);
                                        ed.undo();
                                    }
                                >
                                    "Undo"
                                </button>
                            </div>
                        }
                    })
            }}
            {move || {
                marking
                    .get()
                    .map(|(id, x, y)| {
                        view! {
                            <marker::MarkerPicker
                                x
                                y
                                on_close=Callback::new(move |()| marking.set(None))
                                on_pick=Callback::new(move |m| {
                                    marking.set(None);
                                    ed.edit("", |f| model::set_marker(f, id, m));
                                })
                                on_image=Callback::new(move |()| {
                                    marking.set(None);
                                    picking.set(Some((id, PickFor::Marker)));
                                })
                            />
                        }
                    })
            }}
            {move || {
                mapping
                    .get()
                    .map(|(item, at)| {
                        view! {
                            <map_dialog::MapDialog
                                ed
                                item
                                at=Some(at)
                                on_close=Callback::new(move |()| mapping.set(None))
                            />
                        }
                    })
            }}
            {move || {
                picking
                    .get()
                    .map(|(id, purpose)| {
                        view! {
                            <fields::MediaPicker
                                kinds=ed.kinds
                                accept=match purpose {
                                    PickFor::Cover | PickFor::Marker => fields::Accept::Image,
                                    PickFor::Gallery | PickFor::Replace(_) => fields::Accept::Any,
                                }
                                on_close=Callback::new(move |()| picking.set(None))
                                on_pick=Callback::new(move |media| {
                                    ed.edit(
                                        "",
                                        |f| match purpose {
                                            PickFor::Cover => model::set_cover(f, id, media),
                                            PickFor::Marker => {
                                                model::set_marker(f, id, frames_core::Marker::Image(media));
                                            }
                                            PickFor::Gallery => model::add_media(f, id, media),
                                            PickFor::Replace(at) => {
                                                if let Some(m) = model::detail_mut(f, id)
                                                    .and_then(|d| d.media.get_mut(at))
                                                {
                                                    m.id = media;
                                                }
                                            }
                                        },
                                    );
                                    picking.set(None);
                                })
                            />
                        }
                    })
            }}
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

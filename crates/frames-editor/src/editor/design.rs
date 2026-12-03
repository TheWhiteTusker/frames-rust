//! The Design editor: pages on the left, the canvas in the middle, properties on the right.
//! Drag elements to move them, drag the corners to resize.

use super::{
    fields::{Accept, Check, ColorInput, MediaField, Num, Pick, Text},
    overlays::{self, PreviewOverlay},
    state::TemplateMode,
};
use crate::{
    api::{self, FrameDoc, FrameItem},
    dialogs::PushDialog,
};
use frames_core::{Align, DesignFrame, Element, ElementKind, Interaction, Page, ShapeKind};
use frames_render::{DesignPage, Letterbox, MediaKinds};
use leptos::{ev, html, prelude::*, task::spawn_local, wasm_bindgen::JsCast};
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Save {
    Saved,
    Waiting,
    Saving,
    Failed,
}

const GROUP_MS: f64 = 1000.0;
const MAX_UNDO: usize = 100;

#[derive(Clone, Copy, PartialEq)]
enum Corner {
    Nw,
    Ne,
    Sw,
    Se,
}

#[derive(Clone, Copy)]
enum Drag {
    Move {
        id: Uuid,
        from: (i32, i32),
        at: (f32, f32),
    },
    Resize {
        id: Uuid,
        corner: Corner,
        from: (i32, i32),
        rect: (f32, f32, f32, f32),
    },
}

#[derive(Clone, Copy)]
struct DEd {
    id: Uuid,
    frame: RwSignal<DesignFrame>,
    page: RwSignal<usize>,
    sel: RwSignal<Option<Uuid>>,
    save: RwSignal<Save>,
    save_error: RwSignal<Option<String>>,
    kinds: RwSignal<MediaKinds>,
    /// Saving goes to a template, not a frame.
    template: bool,
    undo: RwSignal<Vec<DesignFrame>>,
    redo: RwSignal<Vec<DesignFrame>>,
    last_edit: StoredValue<(f64, &'static str)>,
    generation: StoredValue<u32>,
}

impl DEd {
    fn new(id: Uuid, frame: DesignFrame) -> Self {
        let kinds = RwSignal::new(MediaKinds::default());
        spawn_local(async move { kinds.set(api::media_kinds().await) });
        Self {
            id,
            frame: RwSignal::new(frame),
            page: RwSignal::new(0),
            sel: RwSignal::new(None),
            template: use_context::<TemplateMode>().is_some(),
            save: RwSignal::new(Save::Saved),
            save_error: RwSignal::new(None),
            kinds,
            undo: RwSignal::new(Vec::new()),
            redo: RwSignal::new(Vec::new()),
            last_edit: StoredValue::new((0.0, "")),
            generation: StoredValue::new(0),
        }
    }

    /// The page being edited (kept in range as pages come and go).
    fn page_ix(&self) -> usize {
        let count = self.frame.with(|f| f.pages.len());
        self.page.get().min(count.saturating_sub(1))
    }

    fn edit(&self, key: &'static str, change: impl FnOnce(&mut DesignFrame)) {
        let now = js_sys::Date::now();
        let (at, last) = self.last_edit.get_value();
        if key.is_empty() || key != last || now - at > GROUP_MS {
            let snapshot = self.frame.get_untracked();
            self.undo.update(|u| {
                u.push(snapshot);
                if u.len() > MAX_UNDO {
                    u.remove(0);
                }
            });
        }
        self.last_edit.set_value((now, key));
        self.redo.update(Vec::clear);
        self.frame.update(change);
        self.touch();
    }

    fn undo(&self) {
        let Some(previous) = self.undo.try_update(|u| u.pop()).flatten() else {
            return;
        };
        let current = self.frame.get_untracked();
        self.redo.update(|r| r.push(current));
        self.frame.set(previous);
        self.after_history();
    }

    fn redo(&self) {
        let Some(next) = self.redo.try_update(|r| r.pop()).flatten() else {
            return;
        };
        let current = self.frame.get_untracked();
        self.undo.update(|u| u.push(current));
        self.frame.set(next);
        self.after_history();
    }

    fn after_history(&self) {
        self.last_edit.set_value((0.0, ""));
        self.touch();
    }

    fn touch(&self) {
        self.save.set(Save::Waiting);
        self.generation.update_value(|g| *g += 1);
        let mine = self.generation.get_value();
        let ed = *self;
        set_timeout(
            move || {
                if ed.generation.get_value() == mine {
                    ed.save_now();
                }
            },
            Duration::from_millis(800),
        );
    }

    fn save_now(&self) {
        let ed = *self;
        let mine = self.generation.get_value();
        let Ok(content) = serde_json::to_value(self.frame.get_untracked()) else {
            self.save.set(Save::Failed);
            return;
        };
        self.save.set(Save::Saving);
        self.save_error.set(None);
        spawn_local(async move {
            match api::save_doc(ed.template, ed.id, &content).await {
                Ok(()) => {
                    if ed.generation.get_value() == mine {
                        ed.save.set(Save::Saved);
                    }
                }
                Err(e) => {
                    ed.save_error.set(Some(e));
                    ed.save.set(Save::Failed);
                }
            }
        });
    }

    fn read_el<R>(&self, id: Uuid, read: impl FnOnce(&Element) -> R) -> Option<R> {
        self.frame.with(|f| {
            f.pages
                .iter()
                .flat_map(|p| p.elements.iter())
                .find(|e| e.id == id)
                .map(read)
        })
    }

    fn edit_el(&self, key: &'static str, id: Uuid, change: impl FnOnce(&mut Element)) {
        self.edit(key, |f| {
            if let Some(e) = f
                .pages
                .iter_mut()
                .flat_map(|p| p.elements.iter_mut())
                .find(|e| e.id == id)
            {
                change(e);
            }
        });
    }

    fn add_element(&self, kind: ElementKind) {
        let element = Element::new(kind);
        let id = element.id;
        let at = self.page_ix();
        self.edit("", |f| f.pages[at].elements.push(element));
        self.sel.set(Some(id));
    }

    fn delete_selected(&self) {
        let Some(id) = self.sel.get_untracked() else {
            return;
        };
        self.edit("", |f| {
            for p in &mut f.pages {
                p.elements.retain(|e| e.id != id);
            }
        });
        self.sel.set(None);
    }

    fn duplicate_selected(&self) {
        let Some(id) = self.sel.get_untracked() else {
            return;
        };
        let Some(mut copy) = self.read_el(id, Clone::clone) else {
            return;
        };
        copy.id = Uuid::new_v4();
        copy.x = (copy.x + 3.0).min(100.0 - copy.w);
        copy.y = (copy.y + 3.0).min(100.0 - copy.h);
        let new_id = copy.id;
        self.edit("", |f| {
            for p in &mut f.pages {
                if let Some(i) = p.elements.iter().position(|e| e.id == id) {
                    p.elements.insert(i + 1, copy);
                    break;
                }
            }
        });
        self.sel.set(Some(new_id));
    }

    /// Move the selected element up or down in the stack of layers.
    fn restack(&self, id: Uuid, delta: isize) {
        self.edit("", |f| {
            for p in &mut f.pages {
                if let Some(i) = p.elements.iter().position(|e| e.id == id) {
                    let to = i as isize + delta;
                    if to >= 0 && (to as usize) < p.elements.len() {
                        p.elements.swap(i, to as usize);
                    }
                    break;
                }
            }
        });
    }
}

fn is_text_field(e: &leptos::web_sys::KeyboardEvent) -> bool {
    e.target()
        .and_then(|t| t.dyn_into::<leptos::web_sys::HtmlElement>().ok())
        .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"))
}

fn save_label(save: Save) -> &'static str {
    match save {
        Save::Saved => "Saved",
        Save::Waiting => "Unsaved changes…",
        Save::Saving => "Saving…",
        Save::Failed => "Could not save",
    }
}

/// A frame made before Design frames had content may lack its size; start it afresh.
pub fn load_design(doc: &FrameDoc) -> DesignFrame {
    serde_json::from_value::<DesignFrame>(doc.content.clone()).unwrap_or_else(|_| {
        let theme = serde_json::from_value(doc.content["theme"].clone()).unwrap_or_default();
        DesignFrame::new(doc.width, doc.height, theme)
    })
}

#[component]
pub fn DesignWorkspace(doc: FrameDoc) -> impl IntoView {
    let frame = load_design(&doc);
    let ed = DEd::new(doc.id, frame);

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

    let keys = window_event_listener(ev::keydown, move |e| {
        if is_text_field(&e) {
            return;
        }
        let ctrl = e.ctrl_key() || e.meta_key();
        let step = if e.shift_key() { 5.0 } else { 1.0 };
        match (ctrl, e.key().to_lowercase().as_str()) {
            (true, "z") if e.shift_key() => ed.redo(),
            (true, "z") => ed.undo(),
            (true, "y") => ed.redo(),
            (true, "d") => ed.duplicate_selected(),
            (false, "delete" | "backspace") => ed.delete_selected(),
            (false, k @ ("arrowleft" | "arrowright" | "arrowup" | "arrowdown")) => {
                let Some(id) = ed.sel.get_untracked() else {
                    return;
                };
                let (dx, dy) = match k {
                    "arrowleft" => (-step, 0.0),
                    "arrowright" => (step, 0.0),
                    "arrowup" => (0.0, -step),
                    _ => (0.0, step),
                };
                ed.edit_el("nudge", id, |el| {
                    el.x = (el.x + dx).clamp(0.0, 100.0 - el.w);
                    el.y = (el.y + dy).clamp(0.0, 100.0 - el.h);
                });
            }
            _ => return,
        }
        e.prevent_default();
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
    };
    let play_slug = doc.slug.clone();
    let brand_id = doc.brand_id;

    view! {
        <div class="fx-editor">
            <header class="fx-editor-bar">
                <a class="fx-btn" href="/frames">"← Frames"</a>
                <crate::ui::Input class="fx-editor-name"
                    attr:aria-label="Frame name"
                    attr:placeholder="Untitled"
                    prop:value=move || name.get()
                    on:input=move |e| name.set(event_target_value(&e))
                    on:change=move |_| rename() {..} type="text" />
                <span class="fx-crumbs-line">
                    {move || {
                        format!(
                            "Design › Page {} of {}",
                            ed.page_ix() + 1,
                            ed.frame.with(|f| f.pages.len()),
                        )
                    }}
                </span>
                <span class="fx-bar-spacer"></span>
                <crate::ui::Button
                    attr:disabled=move || ed.undo.with(Vec::is_empty)
                    on:click=move |_| ed.undo()
                >
                    "Undo"
                </crate::ui::Button>
                <crate::ui::Button
                    attr:disabled=move || ed.redo.with(Vec::is_empty)
                    on:click=move |_| ed.redo()
                >
                    "Redo"
                </crate::ui::Button>
                <span
                    class="fx-save-status"
                    class:fx-error=move || ed.save.get() == Save::Failed
                    role="status"
                >
                    {move || save_label(ed.save.get())}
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
                    on_preview=Callback::new(move |()| open_preview(()))
                    on_save_template=Callback::new(move |()| templating.set(true))
                    on_push=Callback::new(move |()| pushing.set(true))
                />
            </header>
            {ed.template.then(|| view! { <overlays::TemplateBanner /> })}
            {move || {
                ed.save_error
                    .get()
                    .or(name_error.get())
                    .map(|e| view! { <p class="fx-error fx-bar-error" role="alert">{e}</p> })
            }}
            <div class="fx-editor-panes">
                <aside class="fx-pane fx-pane-tree" aria-label="Pages and layers">
                    <Pages ed />
                </aside>
                <section class="fx-pane fx-pane-preview" aria-label="Canvas">
                    <Toolbar ed />
                    <div class="fx-preview-stage">
                        <Canvas ed />
                    </div>
                    <p class="fx-preview-caption">
                        {move || ed.frame.with(|f| format!("{} × {}", f.width, f.height))}
                    </p>
                </section>
                <aside class="fx-pane fx-pane-props" aria-label="Properties">
                    <DesignProps ed />
                </aside>
            </div>
            {move || {
                previewing
                    .get()
                    .then(|| {
                        view! {
                            <PreviewOverlay
                                slug=play_slug.clone()
                                on_close=Callback::new(move |()| previewing.set(false))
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

// ----------------------------------------------------------------- Pages

#[component]
fn Pages(ed: DEd) -> impl IntoView {
    let count = Memo::new(move |_| ed.frame.with(|f| f.pages.len()));
    let pages = move || {
        (0..count.get())
            .map(|i| {
                let label = move || {
                    ed.frame.with(|f| {
                        f.pages.get(i).map_or(String::new(), |p| {
                            if p.name.trim().is_empty() {
                                format!("Page {}", i + 1)
                            } else {
                                p.name.clone()
                            }
                        })
                    })
                };
                view! {
                    <li class="fx-tree-row" class:fx-tree-selected=move || ed.page_ix() == i>
                        <button
                            type="button"
                            class="fx-tree-main"
                            aria-current=move || (ed.page_ix() == i).then_some("true")
                            on:click=move |_| {
                                ed.page.set(i);
                                ed.sel.set(None);
                            }
                        >
                            {label}
                        </button>
                        <span class="fx-tree-actions">
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Move page up"
                                disabled=i == 0
                                on:click=move |_| {
                                    ed.edit("", |f| if i > 0 && i < f.pages.len() { f.pages.swap(i, i - 1) });
                                    ed.page.set(i - 1);
                                }
                            >
                                "↑"
                            </button>
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Move page down"
                                disabled=move || count.get().saturating_sub(i + 1) == 0
                                on:click=move |_| {
                                    ed.edit("", |f| if i + 1 < f.pages.len() { f.pages.swap(i, i + 1) });
                                    ed.page.set(i + 1);
                                }
                            >
                                "↓"
                            </button>
                        </span>
                    </li>
                }
            })
            .collect_view()
    };

    let layers = move || {
        let at = ed.page_ix();
        let list: Vec<(Uuid, String)> = ed.frame.with(|f| {
            f.pages
                .get(at)
                .map(|p| p.elements.iter().rev().map(|e| (e.id, e.label())).collect())
                .unwrap_or_default()
        });
        list.into_iter()
            .map(|(id, label)| {
                view! {
                    <li class="fx-tree-row" class:fx-tree-selected=move || ed.sel.get() == Some(id)>
                        <button
                            type="button"
                            class="fx-tree-main"
                            aria-current=move || (ed.sel.get() == Some(id)).then_some("true")
                            on:click=move |_| ed.sel.set(Some(id))
                        >
                            {label}
                        </button>
                        <span class="fx-tree-actions">
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Bring forward"
                                on:click=move |_| ed.restack(id, 1)
                            >
                                "↑"
                            </button>
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Send backward"
                                on:click=move |_| ed.restack(id, -1)
                            >
                                "↓"
                            </button>
                        </span>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <nav class="fx-tree" aria-label="Pages">
            <h2 class="fx-props-sub">"Pages"</h2>
            <ul class="fx-tree-list">{pages}</ul>
            <div class="fx-button-row">
                <crate::ui::Button
                    on:click=move |_| {
                        let n = ed.frame.with(|f| f.pages.len()) + 1;
                        ed.edit("", |f| f.pages.push(Page::new(&format!("Page {n}"))));
                        ed.page.set(n - 1);
                        ed.sel.set(None);
                    }
                >
                    "Add page"
                </crate::ui::Button>
                <crate::ui::Button
                    on:click=move |_| {
                        let at = ed.page_ix();
                        ed.edit(
                            "",
                            |f| {
                                let mut copy = f.pages[at].clone();
                                copy.id = Uuid::new_v4();
                                for e in &mut copy.elements {
                                    e.id = Uuid::new_v4();
                                }
                                f.pages.insert(at + 1, copy);
                            },
                        );
                        ed.page.set(at + 1);
                        ed.sel.set(None);
                    }
                >
                    "Duplicate"
                </crate::ui::Button>
                <crate::ui::Button
                    attr:disabled=move || count.get() == 1
                    on:click=move |_| {
                        let at = ed.page_ix();
                        ed.edit("", |f| {
                            if f.pages.len() > 1 {
                                f.pages.remove(at);
                            }
                        });
                        ed.page.set(at.saturating_sub(1));
                        ed.sel.set(None);
                    }
                >
                    "Delete page"
                </crate::ui::Button>
            </div>
            <h2 class="fx-props-sub">"Layers on this page"</h2>
            <p class="fx-hint">"Top of the list is drawn in front."</p>
            <ul class="fx-tree-list">{layers}</ul>
        </nav>
    }
}

// --------------------------------------------------------------- Toolbar

#[component]
fn Toolbar(ed: DEd) -> impl IntoView {
    let add = move |kind: fn(&frames_core::Theme) -> ElementKind| {
        move |_| {
            let theme = ed.frame.with_untracked(|f| f.theme.clone());
            ed.add_element(kind(&theme));
        }
    };
    view! {
        <div class="fx-toolbar fx-canvas-tools" role="toolbar" aria-label="Add to the page">
            <crate::ui::Button
                on:click=add(|_| ElementKind::Text {
                    text: "Your text".into(),
                    size: 72,
                    bold: false,
                    align: Align::Left,
                    color: None,
                    heading: true,
                })
            >
                "+ Text"
            </crate::ui::Button>
            <crate::ui::Button
                on:click=add(|_| ElementKind::Image { media: None, radius: 0 })
            >
                "+ Picture"
            </crate::ui::Button>
            <crate::ui::Button
                on:click=add(|_| ElementKind::Video { media: None, looped: true })
            >
                "+ Video"
            </crate::ui::Button>
            <crate::ui::Button
                on:click=add(|t| ElementKind::Shape {
                    shape: ShapeKind::Rect,
                    fill: t.accent.clone(),
                    radius: 0,
                })
            >
                "+ Rectangle"
            </crate::ui::Button>
            <crate::ui::Button
                on:click=add(|t| ElementKind::Shape {
                    shape: ShapeKind::Ellipse,
                    fill: t.accent.clone(),
                    radius: 0,
                })
            >
                "+ Circle"
            </crate::ui::Button>
        </div>
    }
}

// ---------------------------------------------------------------- Canvas

#[component]
fn Canvas(ed: DEd) -> impl IntoView {
    let drag = RwSignal::new(None::<Drag>);
    let overlay = NodeRef::<html::Div>::new();

    // Redrawn when the frame changes; the overlay of handles is part of the same scaled surface.
    move || {
        let at = ed.page_ix();
        let (width, height, theme, page) = ed.frame.with(|f| {
            (
                f.width,
                f.height,
                f.theme.clone(),
                f.pages.get(at).cloned().unwrap_or_else(|| Page::new("")),
            )
        });
        provide_context(ed.kinds.get());
        let boxes = page
            .elements
            .iter()
            .map(|e| {
                let (id, x, y, w, h) = (e.id, e.x, e.y, e.w, e.h);
                let selected = move || ed.sel.get() == Some(id);
                let corner = move |c: Corner, class: &'static str| {
                    view! {
                        <span
                            class=format!("fx-handle {class}")
                            on:pointerdown=move |ev: ev::PointerEvent| {
                                ev.stop_propagation();
                                ev.prevent_default();
                                capture(overlay, &ev);
                                drag.set(
                                    Some(Drag::Resize {
                                        id,
                                        corner: c,
                                        from: (ev.client_x(), ev.client_y()),
                                        rect: (x, y, w, h),
                                    }),
                                );
                            }
                        ></span>
                    }
                };
                view! {
                    <div
                        class="fx-box"
                        class:fx-box-on=selected
                        style=format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%")
                        on:pointerdown=move |ev: ev::PointerEvent| {
                            ev.stop_propagation();
                            ev.prevent_default();
                            ed.sel.set(Some(id));
                            capture(overlay, &ev);
                            drag.set(
                                Some(Drag::Move {
                                    id,
                                    from: (ev.client_x(), ev.client_y()),
                                    at: (x, y),
                                }),
                            );
                        }
                    >
                        {move || {
                            selected()
                                .then(|| {
                                    view! {
                                        {corner(Corner::Nw, "fx-nw")}
                                        {corner(Corner::Ne, "fx-ne")}
                                        {corner(Corner::Sw, "fx-sw")}
                                        {corner(Corner::Se, "fx-se")}
                                    }
                                })
                        }}
                    </div>
                }
            })
            .collect_view();

        view! {
            <Letterbox width height theme>
                <DesignPage page />
                <div
                    class="fx-overlay"
                    node_ref=overlay
                    on:pointerdown=move |_| ed.sel.set(None)
                    on:pointermove=move |ev: ev::PointerEvent| apply_drag(ed, overlay, drag.get_untracked(), &ev)
                    on:pointerup=move |_| drag.set(None)
                    on:pointercancel=move |_| drag.set(None)
                >
                    {boxes}
                </div>
            </Letterbox>
        }
    }
}

fn capture(overlay: NodeRef<html::Div>, ev: &ev::PointerEvent) {
    if let Some(o) = overlay.get_untracked() {
        let _ = o.set_pointer_capture(ev.pointer_id());
    }
}

fn apply_drag(ed: DEd, overlay: NodeRef<html::Div>, drag: Option<Drag>, ev: &ev::PointerEvent) {
    let Some(drag) = drag else { return };
    let Some(o) = overlay.get_untracked() else {
        return;
    };
    let rect = o.get_bounding_client_rect();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let pct = |from: (i32, i32)| {
        (
            ((f64::from(ev.client_x() - from.0)) / rect.width() * 100.0) as f32,
            ((f64::from(ev.client_y() - from.1)) / rect.height() * 100.0) as f32,
        )
    };
    match drag {
        Drag::Move { id, from, at } => {
            let (dx, dy) = pct(from);
            ed.edit_el("drag", id, |e| {
                e.x = (at.0 + dx).clamp(0.0, 100.0 - e.w);
                e.y = (at.1 + dy).clamp(0.0, 100.0 - e.h);
            });
        }
        Drag::Resize {
            id,
            corner,
            from,
            rect: (x, y, w, h),
        } => {
            let (dx, dy) = pct(from);
            let min = 2.0;
            ed.edit_el("drag", id, |e| {
                let (nx, nw) = if matches!(corner, Corner::Nw | Corner::Sw) {
                    let nx = (x + dx).clamp(0.0, x + w - min);
                    (nx, x + w - nx)
                } else {
                    (x, (w + dx).clamp(min, 100.0 - x))
                };
                let (ny, nh) = if matches!(corner, Corner::Nw | Corner::Ne) {
                    let ny = (y + dy).clamp(0.0, y + h - min);
                    (ny, y + h - ny)
                } else {
                    (y, (h + dy).clamp(min, 100.0 - y))
                };
                (e.x, e.y, e.w, e.h) = (nx, ny, nw, nh);
            });
        }
    }
}

// ------------------------------------------------------------ Properties

fn num_text(v: f32) -> String {
    format!("{}", (v * 10.0).round() / 10.0)
}

#[component]
fn DesignProps(ed: DEd) -> impl IntoView {
    move || match ed.sel.get() {
        Some(id) if ed.read_el(id, |_| ()).is_some() => view! { <ElementProps ed id /> }.into_any(),
        _ => view! { <PageProps ed /> }.into_any(),
    }
}

#[component]
fn PageProps(ed: DEd) -> impl IntoView {
    let page_val = move |read: fn(&Page) -> String| {
        Signal::derive(move || {
            let at = ed.page_ix();
            ed.frame
                .with(|f| f.pages.get(at).map(read).unwrap_or_default())
        })
    };
    let mode = Signal::derive(move || {
        match ed.frame.with(|f| f.interaction) {
            Interaction::Touch => "touch",
            Interaction::AutoPlay => "auto_play",
            Interaction::Remote => "remote",
        }
        .to_string()
    });
    let bg_media = Signal::derive(move || {
        let at = ed.page_ix();
        ed.frame
            .with(|f| f.pages.get(at).and_then(|p| p.background_media))
    });
    view! {
        <h2 class="fx-props-title">"Page"</h2>
        <p class="fx-hint">"Click an element on the canvas to edit it."</p>
        <Text
            label="Page name"
            value=page_val(|p| p.name.clone())
            on_set=Callback::new(move |v: String| {
                let at = ed.page_ix();
                ed.edit("page_name", |f| {
                    if let Some(p) = f.pages.get_mut(at) {
                        p.name = v;
                    }
                })
            })
        />
        <ColorInput
            label="Background colour"
            value=Signal::derive(move || {
                let at = ed.page_ix();
                ed.frame.with(|f| {
                    f.pages
                        .get(at)
                        .and_then(|p| p.background.clone())
                        .unwrap_or_else(|| f.theme.background.clone())
                })
            })
            on_set=Callback::new(move |v: String| {
                let at = ed.page_ix();
                ed.edit("page_bg", |f| {
                    if let Some(p) = f.pages.get_mut(at) {
                        p.background = Some(v);
                    }
                })
            })
        />
        <MediaField
            kinds=ed.kinds
            label="Background picture"
            accept=Accept::Image
            value=bg_media
            on_set=Callback::new(move |v: Option<Uuid>| {
                let at = ed.page_ix();
                ed.edit("", |f| {
                    if let Some(p) = f.pages.get_mut(at) {
                        p.background_media = v;
                    }
                })
            })
        />
        <h3 class="fx-props-sub">"Whole frame"</h3>
        <Pick
            label="How it is used"
            value=mode
            options=vec![
                ("touch".to_string(), "Touch (tap arrows or swipe)".to_string()),
                ("auto_play".to_string(), "Auto-play (changes page by itself)".to_string()),
                ("remote".to_string(), "Remote (arrow keys)".to_string()),
            ]
            on_set=Callback::new(move |v: String| {
                ed.edit("", |f| {
                    f.interaction = match v.as_str() {
                        "auto_play" => Interaction::AutoPlay,
                        "remote" => Interaction::Remote,
                        _ => Interaction::Touch,
                    }
                })
            })
        />
        <Num
            label="Seconds per page in Auto-play"
            min="1"
            max="600"
            value=Signal::derive(move || ed.frame.with(|f| f.page_secs).to_string())
            on_set=Callback::new(move |v: String| {
                if let Ok(n) = v.trim().parse::<u32>() {
                    ed.edit("page_secs", |f| f.page_secs = n.clamp(1, 600));
                }
            })
        />
    }
}

fn el_num(
    ed: DEd,
    id: Uuid,
    label: &'static str,
    get: fn(&Element) -> f32,
    set: fn(&mut Element, f32),
    min: &'static str,
    max: &'static str,
) -> impl IntoView {
    view! {
        <Num
            label
            min
            max
            value=Signal::derive(move || ed.read_el(id, |e| num_text(get(e))).unwrap_or_default())
            on_set=Callback::new(move |v: String| {
                if let Ok(n) = v.trim().parse::<f32>() {
                    ed.edit_el("geometry", id, |e| set(e, n));
                }
            })
        />
    }
}

#[component]
fn ElementProps(ed: DEd, id: Uuid) -> impl IntoView {
    let kind_name = ed.read_el(id, Element::kind_name).unwrap_or("element");
    let title = match kind_name {
        "text" => "Text",
        "image" => "Picture",
        "video" => "Video",
        _ => "Shape",
    };

    let body = match kind_name {
        "text" => view! { <TextProps ed id /> }.into_any(),
        "image" | "video" => view! { <MediaElProps ed id /> }.into_any(),
        _ => view! { <ShapeProps ed id /> }.into_any(),
    };

    view! {
        <h2 class="fx-props-title">{title}</h2>
        {body}
        <h3 class="fx-props-sub">"Position and size (% of the page)"</h3>
        <div class="fx-form fx-form-grid">
            {el_num(ed, id, "Left", |e| e.x, |e, v| e.x = v.clamp(0.0, 100.0 - e.w), "0", "100")}
            {el_num(ed, id, "Top", |e| e.y, |e, v| e.y = v.clamp(0.0, 100.0 - e.h), "0", "100")}
            {el_num(ed, id, "Width", |e| e.w, |e, v| e.w = v.clamp(1.0, 100.0 - e.x), "1", "100")}
            {el_num(ed, id, "Height", |e| e.h, |e, v| e.h = v.clamp(1.0, 100.0 - e.y), "1", "100")}
        </div>
        <div class="fx-props-group fx-button-row">
            <crate::ui::Button on:click=move |_| ed.duplicate_selected()>
                "Duplicate"
            </crate::ui::Button>
            <crate::ui::Button on:click=move |_| ed.restack(id, 1)>
                "Bring forward"
            </crate::ui::Button>
            <crate::ui::Button on:click=move |_| ed.restack(id, -1)>
                "Send backward"
            </crate::ui::Button>
        </div>
        <crate::ui::Button danger=true on:click=move |_| ed.delete_selected()>
            "Delete"
        </crate::ui::Button>
    }
}

#[component]
fn TextProps(ed: DEd, id: Uuid) -> impl IntoView {
    let align = Signal::derive(move || {
        match ed.read_el(id, |e| match &e.kind {
            ElementKind::Text { align, .. } => *align,
            _ => Align::Left,
        }) {
            Some(Align::Center) => "center",
            Some(Align::Right) => "right",
            _ => "left",
        }
        .to_string()
    });
    view! {
        <Text
            label="Text"
            multiline=true
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Text { text, .. } => text.clone(),
                        _ => String::new(),
                    })
                    .unwrap_or_default()
            })
            on_set=Callback::new(move |v: String| {
                ed.edit_el("text", id, |e| {
                    if let ElementKind::Text { text, .. } = &mut e.kind {
                        *text = v;
                    }
                })
            })
        />
        <Num
            label="Size (px)"
            min="8"
            max="600"
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Text { size, .. } => size.to_string(),
                        _ => String::new(),
                    })
                    .unwrap_or_default()
            })
            on_set=Callback::new(move |v: String| {
                if let Ok(n) = v.trim().parse::<u32>() {
                    ed.edit_el("size", id, |e| {
                        if let ElementKind::Text { size, .. } = &mut e.kind {
                            *size = n.clamp(8, 600);
                        }
                    });
                }
            })
        />
        <Pick
            label="Align"
            value=align
            options=vec![
                ("left".to_string(), "Left".to_string()),
                ("center".to_string(), "Centre".to_string()),
                ("right".to_string(), "Right".to_string()),
            ]
            on_set=Callback::new(move |v: String| {
                ed.edit_el("", id, |e| {
                    if let ElementKind::Text { align, .. } = &mut e.kind {
                        *align = match v.as_str() {
                            "center" => Align::Center,
                            "right" => Align::Right,
                            _ => Align::Left,
                        };
                    }
                })
            })
        />
        <Check
            label="Bold"
            checked=Signal::derive(move || {
                ed.read_el(id, |e| matches!(e.kind, ElementKind::Text { bold: true, .. })).unwrap_or(false)
            })
            on_set=Callback::new(move |v| {
                ed.edit_el("", id, |e| {
                    if let ElementKind::Text { bold, .. } = &mut e.kind {
                        *bold = v;
                    }
                })
            })
        />
        <Check
            label="Use the heading font"
            checked=Signal::derive(move || {
                ed.read_el(id, |e| matches!(e.kind, ElementKind::Text { heading: true, .. })).unwrap_or(false)
            })
            on_set=Callback::new(move |v| {
                ed.edit_el("", id, |e| {
                    if let ElementKind::Text { heading, .. } = &mut e.kind {
                        *heading = v;
                    }
                })
            })
        />
        <ColorInput
            label="Colour"
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Text { color, .. } => color.clone(),
                        _ => None,
                    })
                    .flatten()
                    .unwrap_or_else(|| ed.frame.with(|f| f.theme.text.clone()))
            })
            on_set=Callback::new(move |v: String| {
                ed.edit_el("color", id, |e| {
                    if let ElementKind::Text { color, .. } = &mut e.kind {
                        *color = Some(v);
                    }
                })
            })
        />
    }
}

#[component]
fn MediaElProps(ed: DEd, id: Uuid) -> impl IntoView {
    let is_video = ed
        .read_el(id, |e| matches!(e.kind, ElementKind::Video { .. }))
        .unwrap_or(false);
    view! {
        <MediaField
            kinds=ed.kinds
            label=if is_video { "Video" } else { "Picture" }
            accept=if is_video { Accept::Video } else { Accept::Image }
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Image { media, .. } | ElementKind::Video { media, .. } => *media,
                        _ => None,
                    })
                    .flatten()
            })
            on_set=Callback::new(move |v: Option<Uuid>| {
                ed.edit_el("", id, |e| {
                    if let ElementKind::Image { media, .. } | ElementKind::Video { media, .. } = &mut e.kind {
                        *media = v;
                    }
                })
            })
        />
        {if is_video {
            view! {
                <Check
                    label="Loop"
                    checked=Signal::derive(move || {
                        ed.read_el(id, |e| matches!(e.kind, ElementKind::Video { looped: true, .. })).unwrap_or(false)
                    })
                    on_set=Callback::new(move |v| {
                        ed.edit_el("", id, |e| {
                            if let ElementKind::Video { looped, .. } = &mut e.kind {
                                *looped = v;
                            }
                        })
                    })
                />
            }
                .into_any()
        } else {
            view! {
                <Num
                    label="Rounded corners (px)"
                    min="0"
                    max="500"
                    value=Signal::derive(move || {
                        ed.read_el(id, |e| match &e.kind {
                                ElementKind::Image { radius, .. } => radius.to_string(),
                                _ => String::new(),
                            })
                            .unwrap_or_default()
                    })
                    on_set=Callback::new(move |v: String| {
                        if let Ok(n) = v.trim().parse::<u32>() {
                            ed.edit_el("radius", id, |e| {
                                if let ElementKind::Image { radius, .. } = &mut e.kind {
                                    *radius = n.min(500);
                                }
                            });
                        }
                    })
                />
            }
                .into_any()
        }}
    }
}

#[component]
fn ShapeProps(ed: DEd, id: Uuid) -> impl IntoView {
    let shape = Signal::derive(move || {
        match ed.read_el(id, |e| match &e.kind {
            ElementKind::Shape { shape, .. } => *shape,
            _ => ShapeKind::Rect,
        }) {
            Some(ShapeKind::Ellipse) => "ellipse",
            _ => "rect",
        }
        .to_string()
    });
    view! {
        <Pick
            label="Shape"
            value=shape
            options=vec![
                ("rect".to_string(), "Rectangle".to_string()),
                ("ellipse".to_string(), "Circle".to_string()),
            ]
            on_set=Callback::new(move |v: String| {
                ed.edit_el("", id, |e| {
                    if let ElementKind::Shape { shape, .. } = &mut e.kind {
                        *shape = if v == "ellipse" { ShapeKind::Ellipse } else { ShapeKind::Rect };
                    }
                })
            })
        />
        <ColorInput
            label="Fill"
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Shape { fill, .. } => fill.clone(),
                        _ => String::new(),
                    })
                    .unwrap_or_default()
            })
            on_set=Callback::new(move |v: String| {
                ed.edit_el("fill", id, |e| {
                    if let ElementKind::Shape { fill, .. } = &mut e.kind {
                        *fill = v;
                    }
                })
            })
        />
        <Num
            label="Rounded corners (px, rectangles)"
            min="0"
            max="500"
            value=Signal::derive(move || {
                ed.read_el(id, |e| match &e.kind {
                        ElementKind::Shape { radius, .. } => radius.to_string(),
                        _ => String::new(),
                    })
                    .unwrap_or_default()
            })
            on_set=Callback::new(move |v: String| {
                if let Ok(n) = v.trim().parse::<u32>() {
                    ed.edit_el("radius", id, |e| {
                        if let ElementKind::Shape { radius, .. } = &mut e.kind {
                            *radius = n.min(500);
                        }
                    });
                }
            })
        />
    }
}

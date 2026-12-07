//! The editor at `/edit/{slug}`: an icon rail with its panel, the canvas, and the properties of
//! whatever is selected.

pub use slides::SlidesPage;
mod design;
mod edges;
mod fields;
mod floating;
mod map_dialog;
mod marker;
mod model;
mod overlays;
pub(crate) use overlays::PreviewFrame;
mod pad;
mod props;
mod rail;
mod screens;
mod slides;
mod state;
mod toolbar;
pub(crate) mod touch;
mod tree;

use crate::{
    api::{self, FrameDoc, FrameItem},
    dialogs::PushDialog,
};
use frames_core::{FrameKind, InteractiveFrame, LayerItem, LayerKind, TextStyle};
use frames_render::{EditCtx, Field, NodePath, Still, StillScreen};
use leptos::{ev, prelude::*, task::spawn_local, wasm_bindgen::JsCast, web_sys};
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

/// What the toolbar above the canvas acts on and opens.
#[derive(Clone, Copy)]
struct CanvasUi {
    picking: RwSignal<Option<(uuid::Uuid, PickFor)>>,
    /// The free-hand picture a file is being chosen for.
    layer_picking: RwSignal<Option<uuid::Uuid>>,
    /// The item whose marker is being chosen, and where on the window to show the choices.
    marking: RwSignal<Option<(uuid::Uuid, f64, f64)>>,
    editing: RwSignal<Option<NodePath>>,
    typing_style: RwSignal<TextStyle>,
    selected_item: Signal<Option<uuid::Uuid>>,
    add: Callback<LayerItem>,
    /// Open a section's own screen.
    open: Callback<uuid::Uuid>,
}

/// The data type of a picture dragged from the Media panel.
pub const DRAGGED_MEDIA: &str = "application/x-frames-media";
/// A logo dragged from the Brand panel onto the screen.
pub const DRAGGED_LOGO: &str = "application/x-frames-logo";

/// Puts a version of the logo on the screen, at a place in percent or in the middle.
#[derive(Clone, Copy)]
pub struct AddLogo(pub Callback<(uuid::Uuid, Option<(f32, f32)>)>);

/// The element at or above an event's target that matches, with the id in its `attribute`.
fn under(e: &web_sys::Event, attribute: &str) -> Option<(web_sys::Element, uuid::Uuid)> {
    let target = e.target()?.dyn_into::<web_sys::Element>().ok()?;
    let found = target.closest(&format!("[{attribute}]")).ok()??;
    let id = found.get_attribute(attribute)?.parse().ok()?;
    Some((found, id))
}

/// Whether a click on the canvas landed on something rather than on empty space. On the details
/// screen the whole slide is the section, so the section there is not "something".
fn on_element(e: &web_sys::MouseEvent, details: bool) -> bool {
    let mut find =
        "[data-layer],.tl2-field,.tl2-toolbar,.car-stage,button,a,input,select,video".to_string();
    if !details {
        find.push_str(",[data-item]");
    }
    e.target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|t| t.closest(&find).ok().flatten().is_some())
}

/// When zoomed, the canvas shows only a part of the screen: bring the row that is being moved
/// into it.
fn show_track() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let find = |q: &str| document.query_selector(q).ok().flatten();
    let (Some(area), Some(track)) = (
        find(".fx-preview-stage .still-area"),
        find(".fx-preview-stage .still-area .pan"),
    ) else {
        return;
    };
    let (a, t) = (
        area.get_bounding_client_rect(),
        track.get_bounding_client_rect(),
    );
    // A row that runs across is centred from top to bottom; one that runs down, from side to side.
    if track.class_list().contains("pan-vertical") {
        let off = (t.x() + t.width() / 2.0) - (a.x() + a.width() / 2.0);
        area.set_scroll_left(area.scroll_left() + off.round() as i32);
    } else {
        let off = (t.y() + t.height() / 2.0) - (a.y() + a.height() / 2.0);
        area.set_scroll_top(area.scroll_top() + off.round() as i32);
    }
}

fn carries_media(e: &ev::DragEvent) -> bool {
    e.data_transfer()
        .is_some_and(|d| d.types().includes(&DRAGGED_MEDIA.into(), 0))
}

fn carries_logo(e: &web_sys::DragEvent) -> bool {
    e.data_transfer()
        .is_some_and(|d| d.types().includes(&DRAGGED_LOGO.into(), 0))
}

/// Where on the slide something was dropped, in percent.
fn place_on_stage(e: &web_sys::DragEvent) -> Option<(f32, f32)> {
    let stage = document()
        .query_selector(".fx-preview-stage .stage")
        .ok()
        .flatten()?
        .get_bounding_client_rect();
    let x = (f64::from(e.client_x()) - stage.left()) / stage.width() * 100.0;
    let y = (f64::from(e.client_y()) - stage.top()) / stage.height() * 100.0;
    Some((x as f32, y as f32))
}

/// The section whose card picture is under the pointer.
fn card_picture(e: &ev::MouseEvent, ed: Editor) -> Option<uuid::Uuid> {
    let target = e.target()?.dyn_into::<web_sys::Element>().ok()?;
    let shown = target.closest("img, video").ok()??;
    // The pictures on the details screen have their own tools.
    if shown.closest(".car-stage").ok()?.is_some() {
        return None;
    }
    let (_, id) = under(e, "data-item")?;
    let picture = ed.frame.with_untracked(|f| model::cover(f, id))?;
    if shown.get_attribute("src")? != frames_render::media_url(picture) {
        return None;
    }
    Some(id)
}

/// Whether the section is the selection, or something in it is.
fn section_selected(ed: Editor, id: uuid::Uuid) -> bool {
    ed.layer.get_untracked().is_none()
        && matches!(
            ed.sel_now(),
            Sel::Item(at) | Sel::Media(at, _) | Sel::Attach(at, _) if at == id
        )
}

/// What the right button was pressed on.
#[derive(Clone, Copy)]
enum Pointed {
    Item(uuid::Uuid),
    Layer(uuid::Uuid),
    /// Nothing in particular on the slide.
    Canvas,
}

use model::ScreenKey;
use state::{follow_name, queue_name, send_name, BrandNote, Editor, Save, Sel, TemplateMode};

/// Opens a loaded frame (or template) in the editor that suits its kind.
fn open_doc(mut d: FrameDoc) -> AnyView {
    let url = state::doc_url(use_context::<TemplateMode>().is_some(), d.id);
    state::restore(&url, &mut d.content, &mut d.name);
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

    let navigate = leptos_router::hooks::use_navigate();
    move || match doc.get() {
        None => loading(),
        Some(Err(e)) => load_failed(e, "/frames"),
        Some(Ok(d)) if in_new_editor(&d) => {
            let navigate = navigate.clone();
            let to = format!("/slides/{}", d.slug);
            request_animation_frame(move || {
                let options = leptos_router::NavigateOptions {
                    replace: true,
                    ..Default::default()
                };
                navigate(&to, options);
            });
            loading()
        }
        Some(Ok(d)) => open_doc(d),
    }
}

/// Off brings the old Interactive editor back.
const NEW_EDITOR: bool = true;

/// Interactive frames use the new editor, except those set to Auto-play, which it cannot do yet.
fn in_new_editor(d: &FrameDoc) -> bool {
    NEW_EDITOR
        && d.kind == FrameKind::Interactive
        && serde_json::from_value::<InteractiveFrame>(d.content.clone())
            .is_ok_and(|f| f.interaction != frames_core::Interaction::AutoPlay)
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
        Some(Err(e)) => load_failed(e, "/frames"),
        Some(Ok(d)) => open_doc(d),
    }
}

fn save_label(save: Save) -> &'static str {
    match save {
        Save::Saved => "Saved",
        Save::Waiting | Save::Saving => "Saving…",
        Save::Failed => "Not saved – retrying",
    }
}

/// A field being typed in on the canvas.
#[derive(Clone)]
struct Session {
    path: NodePath,
    before: InteractiveFrame,
    /// The frame's name before, which a frame without a heading shows as one.
    name: String,
    /// An Undo step has been kept for it.
    undoable: bool,
    changed: bool,
}

#[component]
fn Workspace(doc: FrameDoc, frame: InteractiveFrame) -> impl IntoView {
    let mut frame = frame;
    // Frames saved before items kept their colour get one before anything can move.
    frame.assign_colours();
    let ed = Editor::new(doc.id, frame);
    on_cleanup(move || ed.close());
    provide_context(BrandNote {
        brand: RwSignal::new(doc.brand_id.filter(|_| !ed.template)),
        brand_name: RwSignal::new(doc.brand_name.clone().unwrap_or_default()),
        theme: RwSignal::new(doc.theme_id.filter(|_| !ed.template)),
        outdated: RwSignal::new(doc.theme_outdated),
    });
    let main_type = ed.frame.with_untracked(InteractiveFrame::main_type);

    let name = RwSignal::new(doc.name.clone());
    let name_error = RwSignal::new(None::<String>);
    // The name saves as it is typed, so closing the tab with the box still open keeps it.
    let url = StoredValue::new(state::doc_url(ed.template, doc.id));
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
    let open_preview = move |()| {
        want_preview.set(true);
        if ed.save.get_untracked() != Save::Saved {
            ed.save_now();
        }
    };

    // Which rail panel is pinned open, and whether the canvas shows the selected item's details.
    let panel = RwSignal::new(true);
    let details = RwSignal::new(false);

    // ---- Editing on the canvas ----
    let zoom = RwSignal::new(None::<f64>);
    let widths = edges::widths();
    let picking = RwSignal::new(None::<(uuid::Uuid, PickFor)>);
    let mapping = RwSignal::new(None::<(uuid::Uuid, Option<usize>)>);
    let layer_picking = RwSignal::new(None::<uuid::Uuid>);
    let typing_style = RwSignal::new(TextStyle::default());
    // Where the menu opens (`[left, top, bottom]` on the window), and for what.
    let context = RwSignal::new(None::<([f64; 3], Pointed)>);
    let clipboard = StoredValue::new(None::<LayerItem>);
    let extent = RwSignal::new((0.0f64, 0.0f64));
    let revealed = RwSignal::new(None::<uuid::Uuid>);
    let toast = RwSignal::new(false);
    let toast_gen = StoredValue::new(0u32);
    let editing = RwSignal::new(None::<NodePath>);
    // The item whose marker is being chosen, and where on the window to show the choices.
    let marking = RwSignal::new(None::<(uuid::Uuid, f64, f64)>);
    let scroll = RwSignal::new(0.0f64);

    let selected_item = move || match ed.valid_sel() {
        Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _) => Some(id),
        _ => None,
    };
    let select = move |path: Option<NodePath>| {
        editing.set(None);
        ed.select(match path {
            Some(NodePath::Layer(id)) => return ed.layer.set(Some(id)),
            None | Some(NodePath::Heading | NodePath::Subtitle | NodePath::Screen(_)) => Sel::Main,
            Some(NodePath::Item(id) | NodePath::ItemField(id, _)) => Sel::Item(id),
            Some(NodePath::Attachment(id, n)) => Sel::Attach(id, n),
        });
    };
    let delete = move |path: NodePath| match path {
        NodePath::Heading | NodePath::Subtitle | NodePath::Screen(_) => {}
        // A locked item stays until it is unlocked.
        NodePath::Layer(id) => ed.edit("", |f| {
            if model::find_layer(f, id).is_some_and(|l| !l.locked) {
                model::remove_layer(f, id);
            }
        }),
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
    // The style a piece of text has now, which typing in it starts from.
    let style_now = move |path: NodePath| {
        ed.frame.with_untracked(|f| match path {
            NodePath::Layer(id) => match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Text { style, .. }) => *style,
                _ => TextStyle::default(),
            },
            _ => path
                .style_key()
                .and_then(|k| f.text_styles.get(&k).copied())
                .unwrap_or_default(),
        })
    };
    Effect::new(move |_| {
        if let Some(path) = editing.get() {
            typing_style.set(style_now(path));
        }
    });
    Effect::new(move |_| {
        let Some(NodePath::ItemField(id, _)) = editing.get() else {
            return;
        };
        let picture = ed.cover_picked.get_untracked()
            || matches!(ed.sel_now(), Sel::Media(at, _) if at == id);
        // On the details screen the selection says which picture is shown, so it stays.
        if picture && !details.get_untracked() {
            ed.select(Sel::Item(id));
        }
    });
    // The field being typed in: the content as it was, to apply each change to and to go back to.
    let session = StoredValue::new(None::<Session>);
    let shows_name = |s: &Session| s.path == NodePath::Heading && s.before.heading.is_empty();
    let finish_typing = move || {
        let Some(s) = session.try_update_value(Option::take).flatten() else {
            return;
        };
        if !s.changed {
            return;
        }
        if s.undoable && ed.frame.with_untracked(|f| model::same(f, &s.before)) {
            ed.forget();
        }
        // Now the canvas, the panels and the thumbnails catch up.
        ed.frame.notify();
        if shows_name(&s) {
            rename();
            name.notify();
        }
    };
    let type_text = move |(path, text): (NodePath, String)| {
        if session.with_value(|s| s.as_ref().is_some_and(|s| s.path != path)) {
            finish_typing();
        }
        let mut s = session
            .try_update_value(Option::take)
            .flatten()
            .unwrap_or_else(|| Session {
                path,
                before: ed.frame.get_untracked(),
                name: name.get_untracked(),
                undoable: false,
                changed: false,
            });
        let next = model::typed(&s.before, path, &text, typing_style.get_untracked());
        if !ed.frame.with_untracked(|f| model::same(f, &next)) {
            if !s.undoable {
                ed.remember(s.before.clone());
                s.undoable = true;
            }
            ed.type_into(next);
            s.changed = true;
        }
        // A frame without a heading of its own shows its name there.
        if shows_name(&s) {
            let to = match text.trim() {
                "" => s.name.clone(),
                words => words.to_string(),
            };
            if name.with_untracked(|n| *n != to) {
                name.update_untracked(|n| *n = to);
                type_name();
                s.changed = true;
            }
        }
        session.set_value(Some(s));
    };
    let commit_text = move |(path, text): (NodePath, String)| {
        type_text((path, text));
        finish_typing();
    };
    let cancel_typing = move || {
        let Some(s) = session.try_update_value(Option::take).flatten() else {
            return;
        };
        if !s.changed {
            return;
        }
        if s.undoable {
            ed.forget();
        }
        ed.type_into(s.before.clone());
        ed.frame.notify();
        if shows_name(&s) {
            name.set(s.name.clone());
            rename();
        }
    };
    // Typing can also end without the box being left (another screen opens, say).
    Effect::new(move |_| {
        let now = editing.get();
        if session.with_value(|s| s.as_ref().is_some_and(|s| Some(s.path) != now)) {
            finish_typing();
        }
    });
    let insert = move |index: usize| {
        let mut id = None;
        ed.edit("", |f| id = Some(model::insert_item(f, index)));
        if let Some(id) = id {
            ed.select(Sel::Item(id));
            editing.set(Some(NodePath::ItemField(id, Field::Title)));
        }
    };

    // ---- The screen being shown ----
    let wall = ed.frame.with_untracked(|f| {
        matches!(
            f.showcase.kind,
            frames_core::ShowKind::Feedback | frames_core::ShowKind::Welcome
        )
    });
    // A selected case study is shown open beside the wheel, however it was selected.
    let cases = ed
        .frame
        .with_untracked(|f| f.showcase.kind == frames_core::ShowKind::CaseStudies);
    let screen = Memo::new(move |_| match ed.valid_sel() {
        Sel::Welcome => StillScreen::Welcome,
        Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _)
            if (details.get() || cases) && !wall =>
        {
            ed.frame
                .with(|f| model::items(f).iter().position(|(i, _)| *i == id))
                .map_or(StillScreen::Main, StillScreen::Detail)
        }
        _ => StillScreen::Main,
    });
    let screen_key = Memo::new(move |_| match screen.get() {
        StillScreen::Welcome => ScreenKey::Welcome,
        StillScreen::Main => ScreenKey::Main,
        StillScreen::Detail(ix) => ed
            .frame
            .with(|f| model::items(f).get(ix).map(|i| i.0))
            .map_or(ScreenKey::Main, ScreenKey::Item),
    });
    let show_screen = move |to: StillScreen| {
        editing.set(None);
        ed.layer.set(None);
        match to {
            StillScreen::Welcome => {
                details.set(false);
                ed.select(Sel::Welcome);
            }
            StillScreen::Main => {
                details.set(false);
                if cases || ed.valid_sel() == Sel::Welcome {
                    ed.select(Sel::Main);
                }
            }
            StillScreen::Detail(ix) => {
                let id = ed
                    .frame
                    .with_untracked(|f| model::items(f).get(ix).map(|i| i.0));
                if let Some(id) = id {
                    details.set(true);
                    ed.select(Sel::Item(id));
                }
            }
        }
    };
    let open_details = move |id: uuid::Uuid| {
        editing.set(None);
        details.set(true);
        ed.select(Sel::Item(id));
    };

    provide_context(tree::ShowAttachment(Callback::new(move |sel: Sel| {
        editing.set(None);
        ed.layer.set(None);
        details.set(true);
        ed.select(sel);
    })));
    provide_context(tree::ShowSection(Callback::new(move |id: uuid::Uuid| {
        editing.set(None);
        ed.layer.set(None);
        details.set(false);
        revealed.set(None);
        ed.select(Sel::Item(id));
        // A timeline moves itself to the selection; a showcase grid is scrolled here.
        request_animation_frame(move || {
            let find = format!(".fx-preview-stage .showcase [data-item='{id}']");
            let Ok(Some(card)) = document().query_selector(&find) else {
                return;
            };
            let Ok(card) = card.dyn_into::<web_sys::HtmlElement>() else {
                return;
            };
            if let Ok(Some(grid)) = card.closest(".showcase") {
                if let Ok(grid) = grid.dyn_into::<web_sys::HtmlElement>() {
                    grid.set_scroll_top(card.offset_top() - grid.offset_top());
                }
            }
        });
    })));

    // ---- Free-hand items ----
    let add_layer = move |item: LayerItem| {
        let at = screen_key.get_untracked();
        let id = item.id;
        let (text, image) = (
            matches!(item.kind, LayerKind::Text { .. }),
            matches!(item.kind, LayerKind::Image { .. }),
        );
        ed.edit("", |f| {
            if let Some(list) = model::layer_mut(f, at) {
                list.push(item);
            }
        });
        ed.layer.set(Some(id));
        if text {
            editing.set(Some(NodePath::Layer(id)));
        }
        if image {
            layer_picking.set(Some(id));
        }
    };
    let copy_layer = move |id: uuid::Uuid| {
        clipboard.set_value(
            ed.frame
                .with_untracked(|f| model::find_layer(f, id).cloned()),
        );
    };
    let put_layer = move |item: LayerItem| {
        let at = screen_key.get_untracked();
        let mut id = None;
        ed.edit("", |f| id = model::paste_layer(f, at, &item));
        ed.layer.set(id);
    };
    let paste_layer = move || {
        if let Some(item) = clipboard.get_value() {
            put_layer(item);
        }
    };
    let duplicate_layer = move |id: uuid::Uuid| {
        let item = ed
            .frame
            .with_untracked(|f| model::find_layer(f, id).cloned());
        if let Some(item) = item {
            put_layer(item);
        }
    };
    let add_logo = Callback::new(move |(media, to): (uuid::Uuid, Option<(f32, f32)>)| {
        // The brand's own logo follows the brand; another version is that picture.
        let main = ed.frame.with_untracked(|f| f.theme.logo) == Some(media);
        let mut item = LayerItem::new(if main {
            LayerKind::Logo
        } else {
            LayerKind::Image { media: Some(media) }
        });
        let size = LayerItem::new(LayerKind::Logo);
        (item.w, item.h, item.x, item.y) = (size.w, size.h, size.x, size.y);
        if let Some((x, y)) = to {
            item.x = (x - item.w / 2.0).clamp(0.0, 100.0 - item.w);
            item.y = (y - item.h / 2.0).clamp(0.0, 100.0 - item.h);
        }
        let at = screen_key.get_untracked();
        let id = item.id;
        ed.edit("", |f| {
            if let Some(list) = model::layer_mut(f, at) {
                list.push(item);
            }
        });
        ed.layer.set(Some(id));
    });
    provide_context(AddLogo(add_logo));
    let ui = CanvasUi {
        picking,
        layer_picking,
        marking,
        editing,
        typing_style,
        selected_item: Signal::derive(selected_item),
        add: Callback::new(add_layer),
        open: Callback::new(open_details),
    };
    // The right panel shows a free-hand item's settings with the same controls as the toolbar.
    provide_context(ui);

    provide_context(EditCtx {
        selected: Signal::derive(move || match ed.valid_sel() {
            // A free-hand item has the attention while it is selected.
            _ if ed.layer.get().is_some() => None,
            Sel::Item(id) | Sel::Media(id, _) => Some(NodePath::Item(id)),
            Sel::Attach(id, n) => Some(NodePath::Attachment(id, n)),
            _ => None,
        }),
        hover: Signal::derive(move || match ed.hover.get() {
            Some(Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _)) => Some(id),
            _ => None,
        }),
        editing,
        scroll,
        extent,
        revealed,
        on_select: Callback::new(select),
        on_commit_text: Callback::new(commit_text),
        on_input_text: Callback::new(type_text),
        on_cancel_text: Callback::new(move |()| cancel_typing()),
        on_style_key: Callback::new(move |(path, bold): (NodePath, bool)| {
            typing_style.update(|s| *s = toolbar::toggled(path, *s, bold));
        }),
        on_insert_item: Callback::new(insert),
        on_delete: Callback::new(delete),
        on_move: Callback::new(move |(path, delta): (NodePath, isize)| {
            if let Some(id) = path.item() {
                move_by(id, delta);
            }
        }),
        on_duplicate: Callback::new(move |path: NodePath| {
            if let NodePath::Layer(id) = path {
                duplicate_layer(id);
            } else if let Some(id) = path.item() {
                duplicate(id);
            }
        }),
        on_pick_media: Callback::new(move |path: NodePath| {
            picking.set(path.item().map(|id| (id, PickFor::Cover)));
        }),
        on_add_media: Callback::new(move |id: uuid::Uuid| {
            picking.set(Some((id, PickFor::Gallery)))
        }),
        on_change_media: Callback::new(move |(id, at): (uuid::Uuid, usize)| {
            let map = ed.read_detail(id, |d| d.media.get(at).is_some_and(|m| m.map.is_some()));
            if map == Some(true) {
                mapping.set(Some((id, Some(at))));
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
            if cases {
                ed.select(Sel::Main);
            }
        }),
        on_details: Callback::new(open_details),
        typing_style,
        layer: ed.layer.into(),
        on_layer_select: Callback::new(move |id: Option<uuid::Uuid>| {
            // Finish any typing first, so its words are kept.
            if let Some(el) = document()
                .active_element()
                .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
                .filter(|el| el.is_content_editable())
            {
                let _ = el.blur();
            }
            // Typing in another item is over.
            if matches!(editing.get_untracked(), Some(NodePath::Layer(at)) if Some(at) != id) {
                editing.set(None);
            }
            ed.layer.set(id);
        }),
        on_layer_rect: Callback::new(move |(id, at): (uuid::Uuid, frames_render::Box4)| {
            ed.edit("", |f| {
                model::change_layer(f, id, |l| [l.x, l.y, l.w, l.h] = at)
            });
        }),
        on_layer_type: Callback::new(move |id| editing.set(Some(NodePath::Layer(id)))),
        on_touch_moved: Callback::new(
            move |(id, at, pin): (
                uuid::Uuid,
                frames_render::Box4,
                Option<frames_core::TouchPin>,
            )| {
                ed.edit("", |f| {
                    model::change_layer(f, id, |l| {
                        (l.x, l.y) = (at[0], at[1]);
                        if let LayerKind::Touch(t) = &mut l.kind {
                            t.pin = pin;
                        }
                    })
                });
            },
        ),
    });

    // Whether the right panel has something to show: the frame's brand or settings, or what cannot
    // be seen or edited on the canvas.
    let aside = Memo::new(move |_| {
        if ed.sheet.get().is_some() {
            return true;
        }
        if let Some(id) = ed.layer.get() {
            return ed.frame.with(|f| {
                matches!(
                    model::find_layer(f, id).map(|l| &l.kind),
                    Some(LayerKind::Touch(_))
                )
            });
        }
        let wanted = match ed.valid_sel() {
            Sel::Media(..) | Sel::Attach(..) => true,
            Sel::Item(_) => {
                let own_screen = ed.frame.with(|f| {
                    matches!(
                        f.showcase.kind,
                        frames_core::ShowKind::Products | frames_core::ShowKind::CaseStudies
                    )
                });
                own_screen && matches!(screen.get(), StillScreen::Detail(_))
            }
            Sel::Main => ed.qr_picked.get(),
            Sel::Welcome => false,
        };
        wanted && !ed.shut.get()
    });
    // ×, Esc and a click on empty canvas close it.
    let close_aside = move || {
        ed.sheet.set(None);
        ed.layer.set(None);
        if let Sel::Media(id, _) | Sel::Attach(id, _) = ed.sel_now() {
            ed.select(Sel::Item(id));
        }
        ed.shut.set(true);
    };
    // Picking something on the canvas puts the brand or settings away.
    Effect::new(move |_| {
        if ed.layer.get().is_some() {
            ed.sheet.set(None);
        }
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
                .query_selector(".fx-modal, .fx-menu, .fx-popover")
                .ok()
                .flatten()
                .is_some()
        {
            return;
        }
        if e.key() == "Escape" && aside.get_untracked() {
            close_aside();
            e.prevent_default();
            return;
        }
        let layer = ed.layer.get_untracked().filter(|id| {
            ed.frame
                .with_untracked(|f| model::find_layer(f, *id).is_some())
        });
        if e.ctrl_key() || e.meta_key() {
            match e.key().to_lowercase().as_str() {
                "c" => {
                    let Some(id) = layer else { return };
                    copy_layer(id);
                }
                "v" if clipboard.get_value().is_some() => paste_layer(),
                "d" if layer.is_some() => layer.into_iter().for_each(duplicate_layer),
                "z" if e.shift_key() => ed.redo(),
                "z" => ed.undo(),
                "y" => ed.redo(),
                "d" => {
                    let Some(id) = selected_item() else { return };
                    duplicate(id);
                }
                // Bold and italic for a selected free-hand text.
                key @ ("b" | "i") => {
                    let words = layer.filter(|id| {
                        ed.frame.with_untracked(|f| {
                            matches!(
                                model::find_layer(f, *id).map(|l| &l.kind),
                                Some(LayerKind::Text { .. })
                            )
                        })
                    });
                    let Some(id) = words else { return };
                    let bold = key == "b";
                    ed.edit("", |f| {
                        model::change_layer(f, id, |l| {
                            if let LayerKind::Text { style, .. } = &mut l.kind {
                                *style = toolbar::toggled(NodePath::Layer(id), *style, bold);
                            }
                        })
                    });
                }
                key @ ("]" | "[") => {
                    let Some(id) = layer else { return };
                    ed.edit("", |f| model::arrange_layer(f, id, key == "]"));
                }
                _ => return,
            }
            e.prevent_default();
            return;
        }
        if let Some(id) = layer {
            let step = if e.shift_key() { 2.0 } else { 0.25 };
            let nudge = |dx: f32, dy: f32| {
                ed.edit("nudge", |f| {
                    model::change_layer(f, id, |l| {
                        if l.locked {
                            return;
                        }
                        l.x += dx;
                        l.y += dy;
                        // A pinned touchpoint is placed on its element, so it moves along that.
                        if let LayerKind::Touch(t) = &mut l.kind {
                            if let Some(pin) = &mut t.pin {
                                pin.x += dx / 100.0;
                                pin.y += dy / 100.0;
                            }
                        }
                    })
                })
            };
            match e.key().as_str() {
                "Delete" | "Backspace" => {
                    delete(NodePath::Layer(id));
                    ed.layer.set(None);
                }
                "Escape" => ed.layer.set(None),
                "ArrowLeft" => nudge(-step, 0.0),
                "ArrowRight" => nudge(step, 0.0),
                "ArrowUp" => nudge(0.0, -step),
                "ArrowDown" => nudge(0.0, step),
                _ => return,
            }
            e.prevent_default();
            return;
        }
        if e.key() == "Escape" && context.get_untracked().is_some() {
            context.set(None);
            return;
        }
        // With the card picture selected, keys must not move or delete its section.
        if ed.cover_picked.get_untracked() {
            if e.key() == "Escape" {
                ed.cover_picked.set(false);
                e.prevent_default();
            }
            return;
        }
        // With an attachment selected, keys must not move or delete its whole section.
        if let Sel::Attach(id, _) | Sel::Media(id, _) = ed.valid_sel() {
            if e.key() == "Escape" {
                ed.select(Sel::Item(id));
                e.prevent_default();
            }
            return;
        }
        let Some(id) = selected_item() else {
            if e.key() == "Escape" && panel.get_untracked() {
                panel.set(false);
                e.prevent_default();
            }
            return;
        };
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

    let preview = move || {
        let frame = ed.frame.get();
        let title = name.get();
        // Outline the item that is selected, or hovered in the tree.
        let marked = Signal::derive(move || {
            let (Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _)) =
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
        // Whatever has a track says how long it is; nothing is left over from the view before.
        extent.set((0.0, 0.0));
        // The details screen shows the picture that is selected.
        provide_context(frames_render::ShownPicture(Signal::derive(
            move || match ed.valid_sel() {
                Sel::Media(_, i) => Some(i),
                _ => None,
            },
        )));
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
        updated_at: String::new(),
    };
    // A template has no address of its own, so the player is told its id.
    let play_slug = if ed.template {
        format!("template:{}", doc.id)
    } else {
        doc.slug.clone()
    };
    let brand_id = doc.brand_id;
    let size_text = move || ed.frame.with(|f| format!("{} × {}", f.width, f.height));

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
                on_preview=Callback::new(open_preview)
                on_sheet=Callback::new(move |sheet| ed.sheet.set(Some(sheet)))
            />
            {ed.template.then(|| view! { <overlays::TemplateBanner /> })}
            {move || {
                ed.save_error.get().or(name_error.get()).map(|e| view! { <p class="fx-error fx-bar-error" role="alert">{e}</p> })
            }}
            <div class="fx-editor-body">
                <div
                    class="fx-editor-panes fx-v2"
                    class:fx-no-panel=move || !panel.get()
                    class:dc-no-right=move || !aside.get()
                    style=move || widths.get().style()
                >
                    <rail::Rail open=panel guests=ed.frame.with_untracked(model::is_welcome) />
                    {move || panel.get().then(|| view! { <rail::RailPanel ed /> })}
                    <section class="fx-pane fx-pane-preview" aria-label="Canvas">
                        <toolbar::Toolbar ed ui screen=screen_key />
                        <floating::FloatBar
                            ed
                            ui
                            screen=screen_key
                            context
                            on_delete=Callback::new(delete)
                            on_duplicate=Callback::new(move |path: NodePath| match path {
                                NodePath::Layer(id) => duplicate_layer(id),
                                _ => path.item().into_iter().for_each(duplicate),
                            })
                        />
                        <div
                            class="fx-preview-stage"
                            class:fx-qr-picked=move || ed.qr_picked.get()
                            // Looked at before the card selects itself: only the picture of a
                            // section that already is selected gets selected.
                            on:click:capture=move |e| {
                                let qr = e
                                    .target()
                                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                    .is_some_and(|t| t.closest(".fb-qr").ok().flatten().is_some());
                                if qr {
                                    set_timeout(
                                        move || {
                                            ed.select(Sel::Main);
                                            ed.qr_picked.set(true);
                                        },
                                        std::time::Duration::ZERO,
                                    );
                                }
                                let Some(id) = card_picture(&e, ed).filter(|id| section_selected(ed, *id))
                                else {
                                    return;
                                };
                                set_timeout(
                                    move || {
                                        let timeline = ed.frame.with_untracked(|f| {
                                            matches!(f.main, frames_core::MainView::Timeline { .. })
                                        });
                                        editing.set(None);
                                        if timeline {
                                            ed.select(Sel::Media(id, 0));
                                        } else {
                                            ed.select(Sel::Item(id));
                                            ed.cover_picked.set(true);
                                        }
                                    },
                                    std::time::Duration::ZERO,
                                );
                            }
                            on:click=move |e| {
                                ed.layer.set(None);
                                let shown = screen.get_untracked();
                                if on_element(&e, matches!(shown, StillScreen::Detail(_))) {
                                    return;
                                }
                                // Empty space deselects: the screen's own settings are shown.
                                editing.set(None);
                                match (shown, ed.sel_now()) {
                                    (StillScreen::Main, _) => ed.select(Sel::Main),
                                    (StillScreen::Welcome, _) => ed.select(Sel::Welcome),
                                    (_, Sel::Media(id, _) | Sel::Attach(id, _)) => {
                                        ed.select(Sel::Item(id))
                                    }
                                    _ => {}
                                }
                                ed.sheet.set(None);
                                ed.shut.set(true);
                            }
                            // A double-click on a card opens its section. On words it types in
                            // them instead, and they keep the event to themselves.
                            on:dblclick=move |e| {
                                let screens = ed.frame.with_untracked(|f| {
                                    f.showcase.kind == frames_core::ShowKind::Products
                                });
                                if !screens
                                    || screen.get_untracked() != StillScreen::Main
                                    || under(&e, "data-layer").is_some()
                                {
                                    return;
                                }
                                if let Some((_, id)) = under(&e, "data-item") {
                                    open_details(id);
                                }
                            }
                            on:contextmenu=move |e| {
                                let pointed = under(&e, "data-layer")
                                    .map(|(_, id)| Pointed::Layer(id))
                                    .or_else(|| under(&e, "data-item").map(|(_, id)| Pointed::Item(id)));
                                let on_slide = e
                                    .target()
                                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                    .is_some_and(|t| {
                                        t.closest(".stage").ok().flatten().is_some()
                                            && t.closest("[contenteditable]").ok().flatten().is_none()
                                    });
                                let Some(pointed) = pointed.or(on_slide.then_some(Pointed::Canvas)) else {
                                    return;
                                };
                                e.prevent_default();
                                editing.set(None);
                                match pointed {
                                    Pointed::Item(id) => ed.select(Sel::Item(id)),
                                    Pointed::Layer(id) => ed.layer.set(Some(id)),
                                    Pointed::Canvas => {}
                                }
                                let (x, y) = (e.client_x().into(), e.client_y().into());
                                context.set(Some(([x, y, y], pointed)));
                            }
                            on:dragover=move |e| {
                                if carries_logo(&e)
                                    || carries_media(&e) && under(&e, "data-item").is_some()
                                {
                                    e.prevent_default();
                                }
                            }
                            on:drop=move |e| {
                                if carries_logo(&e) {
                                    e.prevent_default();
                                    let media = e
                                        .data_transfer()
                                        .and_then(|d| d.get_data(DRAGGED_LOGO).ok())
                                        .and_then(|v| v.parse::<uuid::Uuid>().ok());
                                    if let Some(media) = media {
                                        add_logo.run((media, place_on_stage(&e)));
                                    }
                                    return;
                                }
                                if !carries_media(&e) {
                                    return;
                                }
                                e.prevent_default();
                                let media = e
                                    .data_transfer()
                                    .and_then(|d| d.get_data(DRAGGED_MEDIA).ok())
                                    .and_then(|v| v.parse::<uuid::Uuid>().ok());
                                if let (Some((el, id)), Some(media)) = (under(&e, "data-item"), media) {
                                    // The detail pictures take another; a card takes it as its picture.
                                    let gallery = el.class_list().contains("car-stage");
                                    ed.edit(
                                        "",
                                        |f| {
                                            if gallery {
                                                model::add_media(f, id, media);
                                            } else {
                                                model::set_cover(f, id, media);
                                            }
                                        },
                                    );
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
                                                    show_track();
                                                }
                                            }
                                        />
                                    }
                                })
                        }}
                        // A welcome screen is one screen: there is nothing to switch between.
                        {(!ed.frame.with_untracked(model::is_welcome))
                            .then(|| {
                                view! {
                                    <screens::ScreensBar
                                        ed
                                        name
                                        current=screen
                                        on_pick=Callback::new(show_screen)
                                        on_duplicate=Callback::new(duplicate)
                                        on_delete=Callback::new(move |id| delete(NodePath::Item(id)))
                                    />
                                }
                            })}
                        <overlays::ZoomBar zoom size=Signal::derive(size_text) />
                    </section>
                    {move || {
                        aside
                            .get()
                            .then(|| {
                                view! {
                                    <aside class="fx-pane fx-pane-props" aria-label="Properties">
                                        <button
                                            type="button"
                                            class="fx-icon-btn"
                                            style="float:right"
                                            title="Close (Esc)"
                                            aria-label="Close panel"
                                            on:click=move |_| close_aside()
                                        >
                                            "×"
                                        </button>
                                        {move || match ed.sheet.get() {
                                            Some(state::Sheet::Brand) => {
                                                view! {
                                                    <h2 class="fx-props-title">"Brand"</h2>
                                                    <props::BrandPanel ed />
                                                }
                                                    .into_any()
                                            }
                                            Some(state::Sheet::Settings) => {
                                                view! {
                                                    <h2 class="fx-props-title">"Settings"</h2>
                                                    <props::SettingsPanel ed />
                                                }
                                                    .into_any()
                                            }
                                            None => view! { <Props ed /> }.into_any(),
                                        }}
                                    </aside>
                                }
                            })
                    }}
                    <edges::Edges
                        widths
                        left=Signal::derive(move || panel.get())
                        right=Signal::derive(move || aside.get())
                    />
                </div>
                {move || {
                    previewing
                        .get()
                        .then(|| {
                            view! {
                                <div class="fx-preview-over">
                                    <div class="fx-preview-top fx-preview-close">
                                        <button
                                            type="button"
                                            class="fx-icon-btn"
                                            title="Close preview (Esc)"
                                            aria-label="Close preview"
                                            on:click=move |_| previewing.set(false)
                                        >
                                            "×"
                                        </button>
                                    </div>
                                    <overlays::PreviewFrame
                                        slug=play_slug.clone()
                                        on_close=Callback::new(move |()| previewing.set(false))
                                    />
                                </div>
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
                context
                    .get()
                    .map(|(at, pointed)| {
                        let close = Callback::new(move |()| context.set(None));
                        let row = move |words: &'static str, off: bool, run: Callback<()>| {
                            view! {
                                <button
                                    type="button"
                                    role="menuitem"
                                    disabled=off
                                    on:click=move |_| {
                                        context.set(None);
                                        run.run(());
                                    }
                                >
                                    {words}
                                </button>
                            }
                        };
                        let paste = move || {
                            row(
                                "Paste (Ctrl+V)",
                                clipboard.with_value(Option::is_none),
                                Callback::new(move |()| paste_layer()),
                            )
                        };
                        let rows = match pointed {
                            Pointed::Canvas => view! { {paste()} }.into_any(),
                            Pointed::Item(id) => {
                                let (at, count) = ed
                                    .frame
                                    .with_untracked(|f| {
                                        let items = model::items(f);
                                        (items.iter().position(|i| i.0 == id).unwrap_or(0), items.len())
                                    });
                                view! {
                                    {row(
                                        "Move earlier (Alt+←)",
                                        at == 0,
                                        Callback::new(move |()| move_by(id, -1)),
                                    )}
                                    {row(
                                        "Move later (Alt+→)",
                                        at + 1 >= count,
                                        Callback::new(move |()| move_by(id, 1)),
                                    )}
                                }
                                    .into_any()
                            }
                            Pointed::Layer(id) => {
                                let locked = ed.frame.with_untracked(|f| {
                                    model::find_layer(f, id).is_some_and(|l| l.locked)
                                });
                                let step = move |words: &'static str, forward: bool| {
                                    row(
                                        words,
                                        false,
                                        Callback::new(move |()| {
                                            ed.edit("", |f| model::step_layer(f, id, forward))
                                        }),
                                    )
                                };
                                let align = move |words: &'static str, across: Option<u8>, down: Option<u8>| {
                                    row(
                                        words,
                                        locked,
                                        Callback::new(move |()| {
                                            ed.edit("", |f| model::align_layer(f, id, across, down))
                                        }),
                                    )
                                };
                                view! {
                                    {step("Bring forward", true)}
                                    {step("Send back", false)}
                                    <p class="fx-menu-head">"Align to page"</p>
                                    {align("Left", Some(0), None)}
                                    {align("Centre", Some(1), None)}
                                    {align("Right", Some(2), None)}
                                    {align("Top", None, Some(0))}
                                    {align("Middle", None, Some(1))}
                                    {align("Bottom", None, Some(2))}
                                }
                                    .into_any()
                            }
                        };
                        view! { <crate::ui::Menu on_close=close at>{rows}</crate::ui::Menu> }
                    })
            }}
            {move || {
                layer_picking
                    .get()
                    .map(|id| {
                        view! {
                            <fields::MediaPicker
                                kinds=ed.kinds
                                accept=fields::Accept::Image
                                on_close=Callback::new(move |()| layer_picking.set(None))
                                on_pick=Callback::new(move |picture| {
                                    ed.edit(
                                        "",
                                        |f| {
                                            model::change_layer(
                                                f,
                                                id,
                                                |l| {
                                                    // A logo given another picture is that picture.
                                                    if matches!(l.kind, LayerKind::Image { .. } | LayerKind::Logo) {
                                                        l.kind = LayerKind::Image { media: Some(picture) };
                                                    }
                                                },
                                            )
                                        },
                                    );
                                    layer_picking.set(None);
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
                            <props::SectionMap
                                ed
                                item
                                at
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

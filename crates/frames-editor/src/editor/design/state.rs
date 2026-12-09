//! The design being edited: content, selection, undo and redo, and every command.

use super::pages::ZOOMS;
use super::{
    geom::{self, Edge, Rect},
    ops,
};
use crate::{
    api,
    editor::state::{doc_url, follow, queue_content, send_content, Save, TemplateMode},
};
use frames_core::{DesignFrame, Element, ElementKind, Page, ShapeKind, Touch, LINE_SPACING};
use frames_render::PageTouches;
use frames_render::{MediaKinds, Press};
use leptos::{prelude::*, task::spawn_local, wasm_bindgen::JsCast};
use std::collections::HashMap;
use uuid::Uuid;

const GROUP_MS: f64 = 1000.0;
const MAX_UNDO: usize = 100;

/// Something a panel offers to put on the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Preset {
    Rectangle,
    Circle,
    Line,
    Arrow,
    Frame,
    RoundFrame,
    Heading,
    Subheading,
    Body,
    Logo,
}

impl Preset {
    pub const ALL: [Preset; 10] = [
        Preset::Rectangle,
        Preset::Circle,
        Preset::Line,
        Preset::Arrow,
        Preset::Frame,
        Preset::RoundFrame,
        Preset::Heading,
        Preset::Subheading,
        Preset::Body,
        Preset::Logo,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Preset::Rectangle => "Rectangle",
            Preset::Circle => "Circle",
            Preset::Line => "Line",
            Preset::Arrow => "Arrow",
            Preset::Frame => "Picture frame",
            Preset::RoundFrame => "Round frame",
            Preset::Heading => "Heading",
            Preset::Subheading => "Subheading",
            Preset::Body => "Body text",
            Preset::Logo => "Logo",
        }
    }

    pub fn named(words: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.words() == words)
    }

    /// The element, in the middle of the page, sized for this frame.
    pub fn element(self, f: &DesignFrame) -> Element {
        let (w, h) = (f64::from(f.width), f64::from(f.height));
        let unit = frames_core::ContentScale::of(f.width, f.height).unit;
        let side = w.min(h);
        let shape = |shape, weight| ElementKind::Shape {
            shape,
            fill: String::new(),
            ink: None,
            hollow: false,
            radius: 0,
            weight,
            border_ink: None,
            border_color: String::new(),
        };
        let picture = |round| ElementKind::Image {
            media: None,
            radius: 0,
            round,
            fill_frame: false,
        };
        let text = |words: &str, size: f64, heading: bool| ElementKind::Text {
            text: words.into(),
            size: (size * unit).round() as u32,
            bold: heading,
            align: Default::default(),
            color: None,
            ink: None,
            heading,
            font: None,
            italic: false,
            line_spacing: LINE_SPACING,
            letter_spacing: 0.0,
        };
        let scale = &f.theme.type_scale;
        let line_of = |size: f64| size * unit * f64::from(LINE_SPACING);
        let (kind, bw, bh) = match self {
            Preset::Rectangle => (shape(ShapeKind::Rect, 0), side * 0.4, side * 0.25),
            Preset::Circle => (shape(ShapeKind::Ellipse, 0), side * 0.3, side * 0.3),
            Preset::Line => (shape(ShapeKind::Line, 8), side * 0.4, 40.0 * unit),
            Preset::Arrow => (shape(ShapeKind::Arrow, 8), side * 0.4, 60.0 * unit),
            Preset::Frame => (picture(false), side * 0.48, side * 0.36),
            Preset::RoundFrame => (picture(true), side * 0.36, side * 0.36),
            Preset::Heading => (
                text("Add a heading", scale.heading.size, true),
                w * 0.6,
                line_of(scale.heading.size),
            ),
            Preset::Subheading => (
                text("Add a subheading", scale.subheading.size, true),
                w * 0.5,
                line_of(scale.subheading.size),
            ),
            Preset::Body => (
                text("Add a short text", scale.body.size, false),
                w * 0.4,
                line_of(scale.body.size),
            ),
            Preset::Logo => (ElementKind::Logo, side * 0.24, side * 0.12),
        };
        let mut e = Element::new(kind);
        ops::set_rect(
            (f.width, f.height),
            &mut e,
            Rect::new((w - bw) / 2.0, (h - bh) / 2.0, bw, bh),
        );
        e
    }
}

/// Where every touchpoint is, to tell which ones a change moved.
fn touch_places(f: &DesignFrame) -> HashMap<Uuid, (f32, f32)> {
    f.pages
        .iter()
        .flat_map(|p| &p.elements)
        .filter(|e| matches!(e.kind, ElementKind::Touch(_)))
        .map(|e| (e.id, (e.x, e.y)))
        .collect()
}

/// A touchpoint that was moved or added pins to what is under it now; the rest stay on their
/// elements, wherever those have gone.
fn settle_touches(f: &mut DesignFrame, before: &HashMap<Uuid, (f32, f32)>) {
    let size = (f.width, f.height);
    for page in &mut f.pages {
        let moved: Vec<Uuid> = page
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Touch(_)))
            .filter(|e| before.get(&e.id) != Some(&(e.x, e.y)))
            .map(|e| e.id)
            .collect();
        for id in moved {
            // A copy is the newest on its page.
            if !before.contains_key(&id) {
                let touches = PageTouches::of(page);
                let next = touches.iter().map(|t| t.order).max().unwrap_or(0) + 1;
                if let Some(ElementKind::Touch(t)) = page
                    .elements
                    .iter_mut()
                    .find(|e| e.id == id)
                    .map(|e| &mut e.kind)
                {
                    if touches.iter().filter(|o| o.order == t.order).count() > 1 {
                        t.order = next;
                    }
                }
            }
            page.pin_touch(id, size);
        }
        page.follow_pins(size);
    }
}

#[derive(Clone, Copy)]
pub struct DEd {
    pub id: Uuid,
    pub frame: RwSignal<DesignFrame>,
    pub page: RwSignal<usize>,
    pub sel: RwSignal<Vec<Uuid>>,
    /// The canvas's size as a multiple of the frame's; `None` fits it to the room there is.
    pub zoom: RwSignal<Option<f64>>,
    /// The click that is starting typing, so the cursor goes there.
    pub pressed: StoredValue<Option<Press>>,
    /// The text being typed in on the canvas.
    pub editing: RwSignal<Option<Uuid>>,
    /// The selected table cells: the one first pressed and the far corner.
    pub cell: RwSignal<Option<super::table::Picked>>,
    pub save: RwSignal<Save>,
    pub save_error: RwSignal<Option<String>>,
    pub kinds: RwSignal<MediaKinds>,
    /// Saving goes to a template, not a frame.
    pub template: bool,
    /// Counts uploads, so the Media panel knows to look again.
    pub uploads: RwSignal<u32>,
    pub upload_error: RwSignal<Option<String>>,
    undo: RwSignal<Vec<DesignFrame>>,
    redo: RwSignal<Vec<DesignFrame>>,
    last_edit: StoredValue<(f64, &'static str)>,
    clipboard: StoredValue<Vec<Element>>,
}

impl DEd {
    pub fn new(id: Uuid, frame: DesignFrame) -> Self {
        let ed = Self {
            id,
            frame: RwSignal::new(frame),
            page: RwSignal::new(0),
            sel: RwSignal::new(Vec::new()),
            zoom: RwSignal::new(None),
            pressed: StoredValue::new(None),
            editing: RwSignal::new(None),
            cell: RwSignal::new(None),
            save: RwSignal::new(Save::Saved),
            save_error: RwSignal::new(None),
            kinds: RwSignal::new(MediaKinds::default()),
            template: use_context::<TemplateMode>().is_some(),
            uploads: RwSignal::new(0),
            upload_error: RwSignal::new(None),
            undo: RwSignal::new(Vec::new()),
            redo: RwSignal::new(Vec::new()),
            last_edit: StoredValue::new((0.0, "")),
            clipboard: StoredValue::new(Vec::new()),
        };
        ed.refresh_kinds();
        follow(&ed.url(), ed.save, ed.save_error);
        ed
    }

    pub fn refresh_kinds(self) {
        let kinds = self.kinds;
        spawn_local(async move { kinds.set(api::media_kinds().await) });
    }

    pub fn url(&self) -> String {
        doc_url(self.template, self.id)
    }

    pub fn save_now(&self) {
        send_content(&self.url());
    }

    fn touch(&self) {
        queue_content(&self.url(), &self.frame.get_untracked());
    }

    // ---- Reading ----

    /// The page being edited (kept in range as pages come and go). Tracks.
    pub fn page_ix(&self) -> usize {
        let count = self.frame.with(|f| f.pages.len());
        self.page.get().min(count.saturating_sub(1))
    }

    fn page_ix_now(&self) -> usize {
        let count = self.frame.with_untracked(|f| f.pages.len());
        self.page.get_untracked().min(count.saturating_sub(1))
    }

    /// Read the current page, without tracking.
    pub fn page_now<R>(&self, read: impl FnOnce(&DesignFrame, &Page) -> R) -> R {
        let at = self.page_ix_now();
        self.frame.with_untracked(|f| read(f, &f.pages[at]))
    }

    /// Read the current page and be told of changes.
    pub fn page_with<R>(&self, read: impl FnOnce(&DesignFrame, &Page) -> R) -> R {
        let at = self.page_ix();
        self.frame
            .with(|f| read(f, &f.pages[at.min(f.pages.len() - 1)]))
    }

    pub fn element(&self, id: Uuid) -> Option<Element> {
        self.page_with(|_, p| ops::find(p, id).cloned())
    }

    /// The selected elements that are on this page.
    pub fn selected(&self) -> Vec<Element> {
        let ids = self.sel.get();
        self.page_with(|_, p| ops::picked(p, &ids))
    }

    fn selected_ids(&self) -> Vec<Uuid> {
        let ids = self.sel.get_untracked();
        self.page_now(|_, p| {
            p.elements
                .iter()
                .filter(|e| ids.contains(&e.id))
                .map(|e| e.id)
                .collect()
        })
    }

    pub fn can_undo(&self) -> bool {
        self.undo.with(|u| !u.is_empty())
    }

    pub fn can_redo(&self) -> bool {
        self.redo.with(|u| !u.is_empty())
    }

    pub fn has_clipboard(&self) -> bool {
        self.clipboard.with_value(|c| !c.is_empty())
    }

    // ---- Changing ----

    /// Make `snapshot` what Undo goes back to.
    pub fn remember(&self, snapshot: DesignFrame) {
        self.undo.update(|u| {
            u.push(snapshot);
            if u.len() > MAX_UNDO {
                u.remove(0);
            }
        });
        self.last_edit.set_value((0.0, ""));
        self.redo.update(Vec::clear);
    }

    pub fn forget(&self) {
        self.undo.update(|u| {
            u.pop();
        });
    }

    /// A change that is saved but is not an Undo step of its own (while dragging or typing).
    pub fn live(&self, change: impl FnOnce(&mut DesignFrame)) {
        self.frame.update(|f| {
            let before = touch_places(f);
            change(f);
            settle_touches(f, &before);
        });
        self.touch();
    }

    /// Edits with the same non-empty `key` made close together share one undo step.
    pub fn edit(&self, key: &'static str, change: impl FnOnce(&mut DesignFrame)) {
        let now = js_sys::Date::now();
        let (at, last) = self.last_edit.get_value();
        if key.is_empty() || key != last || now - at > GROUP_MS {
            self.remember(self.frame.get_untracked());
        }
        self.last_edit.set_value((now, key));
        self.redo.update(Vec::clear);
        self.live(change);
    }

    pub fn edit_page(&self, key: &'static str, change: impl FnOnce(&mut Page)) {
        let at = self.page_ix_now();
        self.edit(key, |f| change(&mut f.pages[at]));
    }

    pub fn edit_elements(&self, key: &'static str, ids: &[Uuid], change: impl Fn(&mut Element)) {
        self.edit_page(key, |p| {
            for e in p.elements.iter_mut().filter(|e| ids.contains(&e.id)) {
                change(e);
            }
        });
    }

    /// Change every selected element, then let text boxes catch up with their words.
    pub fn edit_selected(&self, key: &'static str, change: impl Fn(&mut Element)) {
        let ids = self.selected_ids();
        self.edit_elements(key, &ids, change);
        self.fit_text(ids);
    }

    /// Text boxes are as tall as their words: measured once the page has been drawn again.
    pub fn fit_text(&self, ids: Vec<Uuid>) {
        let ed = *self;
        request_animation_frame(move || {
            let tall: Vec<(Uuid, f64)> = ids
                .iter()
                .filter_map(|id| {
                    let el = document()
                        .query_selector(&format!(".dc-stage [data-el='{id}'] .dz-text"))
                        .ok()??
                        .dyn_into::<web_sys::HtmlElement>()
                        .ok()?;
                    Some((*id, f64::from(el.offset_height())))
                })
                .collect();
            if tall.is_empty() || ed.frame.try_get_untracked().is_none() {
                return;
            }
            let height = ed.frame.with_untracked(|f| f64::from(f.height));
            let at = ed.page_ix_now();
            let changed = ed.frame.with_untracked(|f| {
                tall.iter().any(|(id, px)| {
                    ops::find(&f.pages[at], *id)
                        .is_some_and(|e| (f64::from(e.h) / 100.0 * height - px).abs() > 1.5)
                })
            });
            if !changed {
                return;
            }
            ed.live(|f| {
                for (id, px) in &tall {
                    if let Some(e) = f.pages[at].elements.iter_mut().find(|e| e.id == *id) {
                        e.h = ((px / height * 100.0) as f32).clamp(0.5, 500.0);
                    }
                }
            });
        });
    }

    // ---- Commands ----

    pub fn select(&self, ids: Vec<Uuid>) {
        self.editing.set(None);
        self.cell.set(None);
        self.sel.set(ids);
    }

    pub fn show_page(&self, at: usize) {
        self.select(Vec::new());
        self.page.set(at);
    }

    // ---- Pages ----

    fn insert_page(&self, at: usize, page: Page) {
        self.edit("", |f| f.pages.insert(at.min(f.pages.len()), page));
        self.show_page(at);
    }

    pub fn add_page(&self) {
        let at = self.page_ix_now();
        let count = self.frame.with_untracked(|f| f.pages.len());
        self.insert_page(at + 1, Page::new(&format!("Page {}", count + 1)));
    }

    pub fn duplicate_page(&self) {
        let copy = self.page_now(|_, p| ops::copy_page(p));
        self.insert_page(self.page_ix_now() + 1, copy);
    }

    pub fn delete_page(&self) {
        let at = self.page_ix_now();
        if self.frame.with_untracked(|f| f.pages.len()) < 2 {
            return;
        }
        // Leave the page before the one going, so nothing still points past the end.
        self.show_page(at.saturating_sub(1));
        self.edit("", |f| {
            f.pages.remove(at);
        });
    }

    /// Move a page to where another is, and stay on it.
    pub fn move_page(&self, from: usize, to: usize) {
        let count = self.frame.with_untracked(|f| f.pages.len());
        if from == to || from >= count || to >= count {
            return;
        }
        self.edit("", |f| ops::move_item(&mut f.pages, from, to));
        self.show_page(to);
    }

    /// The page before or after this one.
    pub fn turn_page(&self, by: isize) {
        let count = self.frame.with_untracked(|f| f.pages.len());
        let at = self.page_ix_now();
        let to = at.saturating_add_signed(by);
        if to < count && to != at {
            self.show_page(to);
        }
    }

    pub fn set_page_secs(&self, secs: u32) {
        self.edit_page("secs", |p| p.secs = Some(secs.clamp(1, 600)));
    }

    /// Give every page this one's time.
    pub fn secs_for_all(&self) {
        let at = self.page_ix_now();
        self.edit("", |f| {
            f.page_secs = f.secs_for(at);
            f.pages.iter_mut().for_each(|p| p.secs = None);
        });
    }

    /// One step bigger or smaller than `now`, the size the canvas is drawn at.
    pub fn zoom_step(&self, bigger: bool, now: f64) {
        let next = if bigger {
            ZOOMS.iter().find(|z| **z > now + 0.001)
        } else {
            ZOOMS.iter().rev().find(|z| **z < now - 0.001)
        };
        if let Some(z) = next {
            self.zoom.set(Some(*z));
        }
    }

    // ---- Elements ----

    pub fn put(&self, element: Element) {
        let id = element.id;
        let text = matches!(element.kind, ElementKind::Text { .. });
        self.edit_page("", |p| p.elements.push(element));
        self.select(vec![id]);
        if text {
            self.fit_text(vec![id]);
        }
    }

    /// A new touchpoint in the middle of the page; it pins to whatever is under it.
    pub fn add_touch(&self) {
        let (w, h) = self.frame.with_untracked(|f| (f.width, f.height));
        let touch = Touch {
            order: self.page_now(|_, p| {
                PageTouches::of(p)
                    .iter()
                    .map(|t| t.order)
                    .max()
                    .unwrap_or(0)
                    + 1
            }),
            ..Touch::default()
        };
        let side = touch.px() as f32 * w.min(h) as f32 / 1080.0;
        let mut e = Element::new(ElementKind::Touch(Box::new(touch)));
        (e.w, e.h) = (side / w as f32 * 100.0, side / h as f32 * 100.0);
        (e.x, e.y) = (50.0 - e.w / 2.0, 50.0 - e.h / 2.0);
        self.put(e);
    }

    /// Add from a panel: in the middle, or centred on a point in the frame's pixels.
    pub fn add(&self, mut element: Element, at: Option<(f64, f64)>) {
        if let Some((x, y)) = at {
            let (size, r) = self
                .frame
                .with_untracked(|f| ((f.width, f.height), ops::rect(f, &element)));
            let to = Rect::new(x - r.w / 2.0, y - r.h / 2.0, r.w, r.h);
            ops::set_rect(size, &mut element, to);
        }
        self.put(element);
    }

    /// An empty table in the middle of the page, in the body font at the caption size.
    pub fn add_table(&self, rows: usize, cols: usize) {
        let element = self.frame.with_untracked(|f| {
            let (w, h) = (f64::from(f.width), f64::from(f.height));
            let size = f.theme.type_scale.caption.size;
            let table = frames_core::Table::new(rows, cols, size.round() as u32);
            let tall = (f64::from(table.size) * 2.4 * table.rows.len() as f64).min(h * 0.8);
            let mut e = Element::new(ElementKind::Table { table });
            ops::set_rect(
                (f.width, f.height),
                &mut e,
                Rect::new(w * 0.1, (h - tall) / 2.0, w * 0.8, tall),
            );
            e
        });
        self.add(element, None);
    }

    /// A bundled icon, square, in the middle of the page.
    pub fn add_icon(&self, name: &str) {
        let element = self.frame.with_untracked(|f| {
            let (w, h) = (f64::from(f.width), f64::from(f.height));
            let side = w.min(h) * 0.12;
            let mut e = Element::new(ElementKind::Icon {
                name: name.to_string(),
                ink: None,
            });
            ops::set_rect(
                (f.width, f.height),
                &mut e,
                Rect::new((w - side) / 2.0, (h - side) / 2.0, side, side),
            );
            e
        });
        self.add(element, None);
    }

    pub fn add_preset(&self, preset: Preset, at: Option<(f64, f64)>) {
        let element = self.frame.with_untracked(|f| preset.element(f));
        self.add(element, at);
    }

    /// A photo or video from the library: onto the picture frame under the pointer or selected
    /// empty frame, else as a new element of its own shape.
    pub fn add_media(&self, id: Uuid, video: bool, at: Option<(f64, f64)>) {
        if !video {
            let into = self.page_now(|f, p| match at {
                Some(point) => ops::frame_at(f, p, point),
                None => match self.sel.get_untracked().as_slice() {
                    [one] => ops::find(p, *one)
                        .filter(|e| matches!(e.kind, ElementKind::Image { media: None, .. }))
                        .map(|e| e.id),
                    _ => None,
                },
            });
            if let Some(into) = into {
                self.set_picture(into, id);
                return;
            }
        }
        let mut element = self.frame.with_untracked(|f| Preset::Frame.element(f));
        element.kind = if video {
            ElementKind::Video {
                media: Some(id),
                looped: true,
            }
        } else {
            ElementKind::Image {
                media: Some(id),
                radius: 0,
                round: false,
                fill_frame: false,
            }
        };
        let placed = element.id;
        self.add(element, at);
        if !video {
            self.shape_to_picture(placed, id);
        }
    }

    pub fn set_picture(&self, element: Uuid, picture: Uuid) {
        self.edit_elements("", &[element], |e| {
            if let ElementKind::Image { media, .. } | ElementKind::Video { media, .. } = &mut e.kind
            {
                *media = Some(picture);
            }
        });
        self.select(vec![element]);
    }

    /// A new picture's box takes the picture's own shape, inside the box it was given.
    fn shape_to_picture(&self, element: Uuid, picture: Uuid) {
        let Ok(image) = web_sys::HtmlImageElement::new() else {
            return;
        };
        let ed = *self;
        let loaded = image.clone();
        let done = leptos::wasm_bindgen::closure::Closure::once_into_js(move || {
            let (w, h) = (
                f64::from(loaded.natural_width()),
                f64::from(loaded.natural_height()),
            );
            if w <= 0.0 || h <= 0.0 || ed.frame.try_get_untracked().is_none() {
                return;
            }
            let at = ed.page_ix_now();
            ed.live(|f| {
                let size = (f.width, f.height);
                let Some(r) = ops::find(&f.pages[at], element).map(|e| ops::rect(f, e)) else {
                    return;
                };
                let k = (r.w / w).min(r.h / h);
                let (cx, cy) = r.centre();
                let to = Rect::new(cx - w * k / 2.0, cy - h * k / 2.0, w * k, h * k);
                if let Some(e) = f.pages[at].elements.iter_mut().find(|e| e.id == element) {
                    ops::set_rect(size, e, to);
                }
            });
        });
        image.set_onload(Some(done.unchecked_ref()));
        image.set_src(&frames_render::api_url(&format!("/media/{picture}")));
    }

    /// Upload files dropped from the computer, and put them on the page if `place` says where.
    pub fn upload(&self, files: Vec<web_sys::File>, place: Option<Option<(f64, f64)>>) {
        let ed = *self;
        ed.upload_error.set(None);
        spawn_local(async move {
            for file in files {
                let kind = file.type_();
                if !kind.starts_with("image/") && !kind.starts_with("video/") {
                    ed.upload_error
                        .set(Some(format!("{} is not a photo or a video.", file.name())));
                    continue;
                }
                match api::upload(&file).await {
                    Ok(m) => {
                        ed.kinds.set(api::media_kinds().await);
                        ed.uploads.update(|n| *n += 1);
                        if let Some(at) = place {
                            ed.add_media(m.id, kind.starts_with("video/"), at);
                        }
                    }
                    Err(e) => ed.upload_error.set(Some(e)),
                }
            }
        });
    }

    pub fn delete(&self) {
        let ids = self.selected_ids();
        let anything =
            self.page_now(|_, p| p.elements.iter().any(|e| ids.contains(&e.id) && !e.locked));
        if !anything {
            return;
        }
        self.edit_page("", |p| {
            ops::remove(p, &ids);
        });
        self.select(Vec::new());
    }

    pub fn copy(&self) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            return;
        }
        let elements = self.page_now(|_, p| ops::picked(p, &ids));
        self.clipboard.set_value(elements);
    }

    pub fn paste(&self) {
        let elements = self.clipboard.get_value();
        if elements.is_empty() {
            return;
        }
        let mut ids = Vec::new();
        self.edit_page("", |p| ids = ops::paste(p, &elements));
        self.select(ids);
    }

    pub fn duplicate(&self) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            return;
        }
        let elements = self.page_now(|_, p| ops::picked(p, &ids));
        let mut copies = Vec::new();
        self.edit_page("", |p| copies = ops::paste(p, &elements));
        self.select(copies);
    }

    /// Move the selection by pixels (the arrow keys). Locked elements stay.
    pub fn nudge(&self, dx: f64, dy: f64) {
        let ids = self.selected_ids();
        let size = self.frame.with_untracked(|f| (f.width, f.height));
        self.edit_page("nudge", |p| {
            for e in p
                .elements
                .iter_mut()
                .filter(|e| ids.contains(&e.id) && !e.locked)
            {
                e.x += (dx / f64::from(size.0) * 100.0) as f32;
                e.y += (dy / f64::from(size.1) * 100.0) as f32;
            }
        });
    }

    pub fn restack(&self, front: bool) {
        let ids = self.selected_ids();
        if !ids.is_empty() {
            self.edit_page("", |p| ops::restack(p, &ids, front));
        }
    }

    pub fn all_locked(&self) -> bool {
        let selected = self.selected();
        !selected.is_empty() && selected.iter().all(|e| e.locked)
    }

    pub fn toggle_lock(&self) {
        let ids = self.selected_ids();
        let lock = !self.page_now(|_, p| ops::picked(p, &ids).iter().all(|e| e.locked));
        self.edit_elements("", &ids, |e| e.locked = lock);
    }

    /// Hide or show the selection (hidden elements are still in the Layers list).
    pub fn toggle_hidden(&self) {
        let ids = self.selected_ids();
        let hide = !self.page_now(|_, p| ops::picked(p, &ids).iter().all(|e| e.hidden));
        self.edit_elements("", &ids, |e| e.hidden = hide);
    }

    /// Put one element where another is in the stacking order.
    pub fn reorder(&self, moving: Uuid, onto: Uuid) {
        let places = self.page_now(|_, p| {
            let at = |id| p.elements.iter().position(|e| e.id == id);
            at(moving).zip(at(onto))
        });
        if let Some((from, to)) = places.filter(|(from, to)| from != to) {
            self.edit_page("", |p| ops::move_item(&mut p.elements, from, to));
        }
    }

    pub fn group(&self) {
        let ids = self.selected_ids();
        if ids.len() > 1 {
            self.edit_page("", |p| ops::group(p, &ids));
        }
    }

    pub fn ungroup(&self) {
        let ids = self.selected_ids();
        if self.page_now(|_, p| ops::picked(p, &ids).iter().any(|e| e.group.is_some())) {
            self.edit_page("", |p| ops::ungroup(p, &ids));
        }
    }

    pub fn select_all(&self) {
        let ids = self.page_now(|_, p| {
            p.elements
                .iter()
                .filter(|e| !e.hidden && !e.locked)
                .map(|e| e.id)
                .collect()
        });
        self.select(ids);
    }

    /// Line the selected elements up on each other. A group moves as one.
    pub fn align(&self, edge: Edge) {
        self.shift_units(|rects| geom::align(rects, edge));
    }

    pub fn distribute(&self, across: bool) {
        self.shift_units(|rects| geom::distribute(rects, across));
    }

    fn shift_units(&self, by: impl Fn(&[Rect]) -> Vec<(f64, f64)>) {
        let ids = self.selected_ids();
        let (size, units) = self.page_now(|f, p| {
            let mut units: Vec<(Option<Uuid>, Vec<Uuid>, Vec<Rect>)> = Vec::new();
            for e in ops::picked(p, &ids).iter().filter(|e| !e.locked) {
                let r = ops::rect(f, e).turned(f64::from(e.rotation));
                match units
                    .iter_mut()
                    .find(|u| e.group.is_some() && u.0 == e.group)
                {
                    Some(u) => {
                        u.1.push(e.id);
                        u.2.push(r);
                    }
                    None => units.push((e.group, vec![e.id], vec![r])),
                }
            }
            ((f.width, f.height), units)
        });
        // A selection that is one group lines its own members up.
        let units: Vec<(Vec<Uuid>, Rect)> = if units.len() == 1 {
            units[0]
                .1
                .iter()
                .zip(&units[0].2)
                .map(|(id, r)| (vec![*id], *r))
                .collect()
        } else {
            units
                .into_iter()
                .filter_map(|(_, ids, rects)| Some((ids, geom::around(&rects)?)))
                .collect()
        };
        let shifts = by(&units.iter().map(|u| u.1).collect::<Vec<_>>());
        self.edit_page("", |p| {
            for ((ids, _), (dx, dy)) in units.iter().zip(shifts) {
                for e in p.elements.iter_mut().filter(|e| ids.contains(&e.id)) {
                    e.x += (dx / f64::from(size.0) * 100.0) as f32;
                    e.y += (dy / f64::from(size.1) * 100.0) as f32;
                }
            }
        });
    }

    // ---- History ----

    pub fn undo(&self) {
        self.editing.set(None);
        let Some(previous) = self.undo.try_update(|u| u.pop()).flatten() else {
            return;
        };
        let current = self.frame.get_untracked();
        self.redo.update(|r| r.push(current));
        self.frame.set(previous);
        self.after_history();
    }

    pub fn redo(&self) {
        self.editing.set(None);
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
}

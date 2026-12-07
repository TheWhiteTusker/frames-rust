//! The frame being edited: its content, what is selected, undo and redo, and autosave.

use super::model;
use crate::{api, autosave};
use frames_core::{Attachment, Detail, InteractiveFrame};
use frames_render::MediaKinds;
use leptos::{prelude::*, task::spawn_local};
use uuid::Uuid;

/// A part of the frame that can be selected in the tree and edited on the right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sel {
    Welcome,
    Main,
    Item(Uuid),
    /// An item's attachment, by its position in the item's list.
    Attach(Uuid, usize),
    /// A photo, video or map, by its position in the item's pictures.
    Media(Uuid, usize),
}

/// Provided when the editor is open on a template instead of a frame: it saves to the template.
#[derive(Clone, Copy)]
pub struct TemplateMode;

/// The frame's brand, and whether the brand has changed since the frame copied its look.
#[derive(Clone, Copy)]
pub struct BrandNote {
    pub brand: RwSignal<Option<Uuid>>,
    pub brand_name: RwSignal<String>,
    /// The frame's theme, which changes when another is picked.
    pub theme: RwSignal<Option<Uuid>>,
    pub outdated: RwSignal<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Save {
    Saved,
    Waiting,
    Saving,
    Failed,
}

/// Typing in the same field within this time counts as one undo step.
const GROUP_MS: f64 = 1000.0;
const MAX_UNDO: usize = 100;

// ---- Saving a document (frame or template) through the autosave outbox ----

/// Where a frame, or the template the editor is open on, is saved.
pub fn doc_url(template: bool, id: Uuid) -> String {
    let kind = if template { "templates" } else { "frames" };
    format!("/api/{kind}/{id}")
}

fn content_key(url: &str) -> String {
    format!("{url}#content")
}

fn name_key(url: &str) -> String {
    format!("{url}#name")
}

fn request(field: &str, value: serde_json::Value) -> String {
    serde_json::json!({ field: value }).to_string()
}

/// Shows the save state of the content on the editor, and sends anything left from before.
pub fn follow(url: &str, save: RwSignal<Save>, error: RwSignal<Option<String>>) {
    let key = content_key(url);
    autosave::watch(&key, move |status| {
        let (state, said) = match status {
            autosave::Status::Waiting => (Save::Waiting, None),
            autosave::Status::Saving => (Save::Saving, None),
            autosave::Status::Saved => (Save::Saved, None),
            autosave::Status::Failed(e) => (Save::Failed, Some(e)),
        };
        let _ = save.try_set(state);
        let _ = error.try_set(said);
    });
    if autosave::unsaved(&key).is_some() {
        autosave::send(&key);
    }
}

pub fn queue_content(url: &str, frame: &impl serde::Serialize) {
    if let Ok(content) = serde_json::to_value(frame) {
        autosave::edit(&content_key(url), url, request("content", content));
    }
}

pub fn send_content(url: &str) {
    autosave::send(&content_key(url));
}

pub fn follow_name(url: &str, error: RwSignal<Option<String>>) {
    autosave::watch(&name_key(url), move |status| {
        let said = match status {
            autosave::Status::Failed(e) => Some(e),
            _ => None,
        };
        let _ = error.try_set(said);
    });
}

/// The name as typed so far. An emptied box is not a new name.
pub fn queue_name(url: &str, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        autosave::cancel(&name_key(url));
    } else {
        autosave::edit(&name_key(url), url, request("name", name.into()));
    }
}

pub fn send_name(url: &str) {
    autosave::send(&name_key(url));
}

/// The screen is closing: send whatever is waiting.
pub fn leave_doc(url: &str) {
    autosave::leave(&content_key(url));
    autosave::leave(&name_key(url));
}

/// A document reopened before its last save arrived starts from what was typed, not from the
/// server's older copy.
pub fn restore(url: &str, content: &mut serde_json::Value, name: &mut String) {
    let waiting = |key: String, field: &str| {
        let body = autosave::unsaved(&key)?;
        serde_json::from_str::<serde_json::Value>(&body)
            .ok()?
            .get(field)
            .cloned()
    };
    if let Some(newer) = waiting(content_key(url), "content") {
        *content = newer;
    }
    if let Some(newer) = waiting(name_key(url), "name") {
        *name = newer.as_str().unwrap_or_default().to_string();
    }
}

/// A panel about the whole frame, opened from the header's menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    Brand,
    Settings,
}

#[derive(Clone, Copy)]
pub struct Editor {
    pub id: Uuid,
    pub frame: RwSignal<InteractiveFrame>,
    pub sel: RwSignal<Sel>,
    /// The selected free-hand item of the screen being shown.
    pub layer: RwSignal<Option<Uuid>>,
    /// The card picture of the selected showcase section is what is selected.
    pub cover_picked: RwSignal<bool>,
    /// The feedback wall's QR code is what is selected.
    pub qr_picked: RwSignal<bool>,
    /// "Brand…" or "Settings…" was chosen: the right panel shows it.
    pub sheet: RwSignal<Option<Sheet>>,
    /// The right panel was closed; the next selection may open it again.
    pub shut: RwSignal<bool>,
    /// The tree row the pointer is over; the preview outlines that part.
    pub hover: RwSignal<Option<Sel>>,
    /// The item being dragged in the tree.
    pub dragging: RwSignal<Option<Uuid>>,
    pub save: RwSignal<Save>,
    pub save_error: RwSignal<Option<String>>,
    pub kinds: RwSignal<MediaKinds>,
    /// Saving goes to a template, not a frame.
    pub template: bool,
    undo: RwSignal<Vec<InteractiveFrame>>,
    redo: RwSignal<Vec<InteractiveFrame>>,
    last_edit: StoredValue<(f64, &'static str)>,
    /// Pictures a re-saved map swapped out or in: any left unused is deleted on closing.
    map_pictures: StoredValue<Vec<Uuid>>,
}

impl Editor {
    pub fn new(id: Uuid, frame: InteractiveFrame) -> Self {
        let kinds = RwSignal::new(MediaKinds::default());
        let ed = Self {
            id,
            frame: RwSignal::new(frame),
            sel: RwSignal::new(Sel::Main),
            layer: RwSignal::new(None),
            cover_picked: RwSignal::new(false),
            qr_picked: RwSignal::new(false),
            sheet: RwSignal::new(None),
            shut: RwSignal::new(false),
            hover: RwSignal::new(None),
            dragging: RwSignal::new(None),
            save: RwSignal::new(Save::Saved),
            save_error: RwSignal::new(None),
            kinds,
            template: use_context::<TemplateMode>().is_some(),
            undo: RwSignal::new(Vec::new()),
            redo: RwSignal::new(Vec::new()),
            last_edit: StoredValue::new((0.0, "")),
            map_pictures: StoredValue::new(Vec::new()),
        };
        ed.refresh_kinds();
        follow(&doc_url(ed.template, id), ed.save, ed.save_error);
        ed
    }

    pub fn refresh_kinds(&self) {
        let kinds = self.kinds;
        spawn_local(async move { kinds.set(api::media_kinds().await) });
    }

    pub fn can_undo(&self) -> bool {
        self.undo.with(|u| !u.is_empty())
    }

    pub fn can_redo(&self) -> bool {
        self.redo.with(|u| !u.is_empty())
    }

    /// Change the frame. Edits with the same non-empty `key` made close together share one undo
    /// step (typing in a box); an empty key always starts a new step.
    pub fn edit(&self, key: &'static str, change: impl FnOnce(&mut InteractiveFrame)) {
        let now = js_sys::Date::now();
        let (at, last) = self.last_edit.get_value();
        if key.is_empty() || key != last || now - at > GROUP_MS {
            self.remember(self.frame.get_untracked());
        }
        self.last_edit.set_value((now, key));
        self.redo.update(Vec::clear);
        self.frame.update(change);
        self.touch();
    }

    /// Make `snapshot` what Undo goes back to.
    pub fn remember(&self, snapshot: InteractiveFrame) {
        self.undo.update(|u| {
            u.push(snapshot);
            if u.len() > MAX_UNDO {
                u.remove(0);
            }
        });
        self.last_edit.set_value((0.0, ""));
        self.redo.update(Vec::clear);
    }

    /// Drop the last Undo step: what it was for came to nothing.
    pub fn forget(&self) {
        self.undo.update(|u| {
            u.pop();
        });
    }

    /// Content typed on the canvas: kept and saved at once, but nothing redraws until typing ends
    /// (the cursor would jump). Anything that redraws meanwhile reads it from here.
    pub fn type_into(&self, next: InteractiveFrame) {
        self.frame.update_untracked(|f| *f = next);
        self.touch();
    }

    pub fn undo(&self) {
        let Some(previous) = self.undo.try_update(|u| u.pop()).flatten() else {
            return;
        };
        let current = self.frame.get_untracked();
        self.redo.update(|r| r.push(current));
        self.frame.set(previous);
        self.after_history();
    }

    pub fn redo(&self) {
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

    /// Select a part, or the whole main view if it no longer exists.
    pub fn select(&self, sel: Sel) {
        self.layer.set(None);
        self.cover_picked.set(false);
        self.qr_picked.set(false);
        self.sheet.set(None);
        self.shut.set(false);
        self.sel.set(sel);
    }

    /// The selection, without following it.
    pub fn sel_now(&self) -> Sel {
        self.sel.get_untracked()
    }

    /// The selection as it stands now, falling back to the main view if its target is gone.
    pub fn valid_sel(&self) -> Sel {
        let sel = self.sel.get();
        let ok = self.frame.with(|f| match sel {
            Sel::Item(id) => model::items(f).iter().any(|(i, _)| *i == id),
            Sel::Attach(id, n) => model::detail(f, id).is_some_and(|d| n < d.attachments.len()),
            Sel::Media(id, i) => model::detail(f, id).is_some_and(|d| i < d.media.len()),
            _ => true,
        });
        if ok {
            sel
        } else {
            Sel::Main
        }
    }

    fn touch(&self) {
        queue_content(&self.url(), &self.frame.get_untracked());
    }

    pub fn save_now(&self) {
        send_content(&self.url());
    }

    fn url(&self) -> String {
        doc_url(self.template, self.id)
    }

    /// The editor is closing: whatever is unsaved goes now.
    pub fn close(&self) {
        leave_doc(&self.url());
        self.drop_replaced_maps();
    }

    /// A map was saved again with a different picture.
    pub fn replaced_map(&self, old: Uuid, new: Uuid) {
        self.map_pictures
            .update_value(|list| model::note_replaced(list, old, new));
    }

    /// Called as the editor closes, when Undo can no longer bring a picture back. Waits for the
    /// save, so the server knows what the frame uses now; it refuses to delete anything still in
    /// use, here or anywhere else.
    fn drop_replaced_maps(&self) {
        let pictures = self.map_pictures.try_get_value().unwrap_or_default();
        if pictures.is_empty() {
            return;
        }
        autosave::when_saved(&content_key(&self.url()), move || {
            spawn_local(async move {
                for picture in pictures {
                    let _ = api::delete_media(picture).await;
                }
            });
        });
    }

    // ---- Reading and changing one item's detail or attachment ----

    pub fn read_detail<R>(&self, id: Uuid, read: impl FnOnce(&Detail) -> R) -> Option<R> {
        self.frame.with(|f| model::detail(f, id).map(read))
    }

    pub fn edit_detail(&self, key: &'static str, id: Uuid, change: impl FnOnce(&mut Detail)) {
        self.edit(key, |f| {
            if let Some(d) = model::detail_mut(f, id) {
                change(d);
            }
        });
    }

    pub fn read_att<R>(
        &self,
        id: Uuid,
        n: usize,
        read: impl FnOnce(&Attachment) -> R,
    ) -> Option<R> {
        self.read_detail(id, |d| d.attachments.get(n).map(read))
            .flatten()
    }

    pub fn edit_att(
        &self,
        key: &'static str,
        id: Uuid,
        n: usize,
        change: impl FnOnce(&mut Attachment),
    ) {
        self.edit_detail(key, id, |d| {
            if let Some(a) = d.attachments.get_mut(n) {
                change(a);
            }
        });
    }
}

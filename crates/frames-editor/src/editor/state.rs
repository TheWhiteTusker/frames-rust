//! The frame being edited: its content, what is selected, undo and redo, and autosave.

use super::model;
use crate::api;
use frames_core::{Attachment, Detail, InteractiveFrame};
use frames_render::MediaKinds;
use leptos::{prelude::*, task::spawn_local};
use std::time::Duration;
use uuid::Uuid;

/// A part of the frame that can be selected in the tree and edited on the right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sel {
    Welcome,
    Main,
    Item(Uuid),
    /// An item's attachment, by its position in the item's list.
    Attach(Uuid, usize),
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

const AUTOSAVE_PAUSE: Duration = Duration::from_millis(800);
/// Typing in the same field within this time counts as one undo step.
const GROUP_MS: f64 = 1000.0;
const MAX_UNDO: usize = 100;

#[derive(Clone, Copy)]
pub struct Editor {
    pub id: Uuid,
    pub frame: RwSignal<InteractiveFrame>,
    pub sel: RwSignal<Sel>,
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
    generation: StoredValue<u32>,
}

impl Editor {
    pub fn new(id: Uuid, frame: InteractiveFrame) -> Self {
        let kinds = RwSignal::new(MediaKinds::default());
        let ed = Self {
            id,
            frame: RwSignal::new(frame),
            sel: RwSignal::new(Sel::Main),
            hover: RwSignal::new(None),
            dragging: RwSignal::new(None),
            save: RwSignal::new(Save::Saved),
            save_error: RwSignal::new(None),
            kinds,
            template: use_context::<TemplateMode>().is_some(),
            undo: RwSignal::new(Vec::new()),
            redo: RwSignal::new(Vec::new()),
            last_edit: StoredValue::new((0.0, "")),
            generation: StoredValue::new(0),
        };
        ed.refresh_kinds();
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
        self.sel.set(sel);
    }

    /// The selection as it stands now, falling back to the main view if its target is gone.
    pub fn valid_sel(&self) -> Sel {
        let sel = self.sel.get();
        let ok = self.frame.with(|f| match sel {
            Sel::Item(id) => model::items(f).iter().any(|(i, _)| *i == id),
            Sel::Attach(id, n) => model::detail(f, id).is_some_and(|d| n < d.attachments.len()),
            _ => true,
        });
        if ok {
            sel
        } else {
            Sel::Main
        }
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
            AUTOSAVE_PAUSE,
        );
    }

    pub fn save_now(&self) {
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
                    // A newer edit is already waiting for its own save.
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

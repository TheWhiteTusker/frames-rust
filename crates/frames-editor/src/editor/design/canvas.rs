//! The page being edited. The page itself is drawn with the renderer's own functions; over it lie
//! the boxes, handles, guides and the small toolbar, in screen pixels.

use super::{
    carries,
    geom::{self, Guide, Lines, Rect},
    ops,
    state::{DEd, Preset},
    table, Target,
};
use crate::editor::{carries_media, DRAGGED_MEDIA};
use frames_core::{Element, ElementKind, ShapeKind};
use frames_render::{
    caret_at_end, design_background, design_box_style, design_content, design_page_style,
    design_text_style, double_press, place_caret, select_all, theme_vars, Press,
};
use leptos::{
    ev, html,
    prelude::*,
    wasm_bindgen::{closure::Closure, JsCast},
    web_sys,
};
use send_wrapper::SendWrapper;
use uuid::Uuid;

/// The data type of a shape or text style dragged from a panel.
pub const DRAGGED_PRESET: &str = "application/x-frames-element";

/// Empty space kept around a page that is fitted to the window, in screen pixels.
const MARGIN: f64 = 56.0;
/// How far the pointer goes before a press becomes a drag, and how near a line catches.
const SLOP: f64 = 3.0;
const NEAR: f64 = 6.0;

#[derive(Clone)]
enum Drag {
    Move {
        from: (f64, f64),
        originals: Vec<(Uuid, Rect)>,
        clicked: Uuid,
        moved: bool,
        /// It was already the one thing selected, so a click on it (not a drag) types in it.
        was_alone: bool,
    },
    Resize {
        from: (f64, f64),
        handle: (i8, i8),
        original: Element,
        moved: bool,
    },
    Rotate {
        from: f64,
        original: Element,
        moved: bool,
    },
    Border {
        from: (f64, f64),
        column: bool,
        at: usize,
        original: Element,
        moved: bool,
    },
    Marquee {
        from: (f64, f64),
        keep: Vec<Uuid>,
    },
}

/// What the canvas shares with its parts.
#[derive(Clone, Copy)]
pub struct Board {
    pub(super) ed: DEd,
    pub(super) scale: Memo<f64>,
    overlay: NodeRef<html::Div>,
    drag: StoredValue<Option<Drag>>,
    dragging: RwSignal<bool>,
    guides: RwSignal<Vec<Guide>>,
    marquee: RwSignal<Option<Rect>>,
}

impl Board {
    /// Where the pointer is, in the frame's pixels.
    fn point(&self, x: i32, y: i32) -> (f64, f64) {
        let Some(el) = self.overlay.get_untracked() else {
            return (0.0, 0.0);
        };
        let r = el.get_bounding_client_rect();
        let s = self.scale.get_untracked();
        ((f64::from(x) - r.left()) / s, (f64::from(y) - r.top()) / s)
    }

    fn start(&self, drag: Drag) {
        self.drag.set_value(Some(drag));
    }

    /// The lines things snap to, leaving out what is moving.
    fn lines(&self, moving: &[Uuid]) -> Lines {
        self.ed.page_now(|f, p| {
            let others: Vec<Rect> = p
                .elements
                .iter()
                .filter(|e| !e.hidden && !moving.contains(&e.id))
                .map(|e| ops::rect(f, e).turned(f64::from(e.rotation)))
                .collect();
            Lines::new((f64::from(f.width), f64::from(f.height)), &others)
        })
    }

    fn press_element(&self, e: &ev::PointerEvent, id: Uuid) {
        if e.button() != 0 {
            return;
        }
        e.stop_propagation();
        e.prevent_default();
        let ed = self.ed;
        // Shift on another cell of the table in hand stretches the picked cells.
        if e.shift_key() && table::stretch(ed, id, self.point(e.client_x(), e.client_y())) {
            return;
        }
        let is_table = ed.page_now(|_, p| table::is_table(p, id));
        if ed.editing.get_untracked() == Some(id) && !is_table {
            return;
        }
        let these = ed.page_now(|_, p| ops::with_groups(p, &[id]));
        let mut sel = ed.sel.get_untracked();
        if e.shift_key() {
            ops::toggle(&mut sel, &these);
            ed.select(sel);
            return;
        }
        let was_alone = sel.as_slice() == [id];
        if !sel.contains(&id) {
            sel = these;
        }
        ed.select(sel.clone());
        let originals = ed.page_now(|f, p| {
            ops::picked(p, &sel)
                .iter()
                .filter(|e| !e.locked)
                .map(|e| (e.id, ops::rect(f, e)))
                .collect::<Vec<_>>()
        });
        self.start(Drag::Move {
            from: self.point(e.client_x(), e.client_y()),
            originals,
            clicked: id,
            moved: false,
            was_alone,
        });
    }

    fn press_handle(&self, e: &ev::PointerEvent, id: Uuid, handle: Option<(i8, i8)>) {
        if e.button() != 0 {
            return;
        }
        e.stop_propagation();
        e.prevent_default();
        self.ed.editing.set(None);
        let Some((original, centre)) = self
            .ed
            .page_now(|f, p| ops::find(p, id).map(|el| (el.clone(), ops::rect(f, el).centre())))
        else {
            return;
        };
        let at = self.point(e.client_x(), e.client_y());
        self.start(match handle {
            Some(handle) => Drag::Resize {
                from: at,
                handle,
                original,
                moved: false,
            },
            None => Drag::Rotate {
                from: geom::angle(centre, at),
                original,
                moved: false,
            },
        });
    }

    /// Take hold of the line after a table's column or row.
    pub(super) fn press_border(&self, e: &ev::PointerEvent, id: Uuid, column: bool, index: usize) {
        if e.button() != 0 {
            return;
        }
        e.stop_propagation();
        e.prevent_default();
        self.ed.editing.set(None);
        let Some(original) = self.ed.page_now(|_, p| ops::find(p, id).cloned()) else {
            return;
        };
        self.start(Drag::Border {
            from: self.point(e.client_x(), e.client_y()),
            column,
            at: index,
            original,
            moved: false,
        });
    }

    fn press_page(&self, e: &ev::PointerEvent) {
        if e.button() != 0 {
            return;
        }
        e.prevent_default();
        let keep = if e.shift_key() {
            self.ed.sel.get_untracked()
        } else {
            Vec::new()
        };
        self.ed.select(keep.clone());
        self.start(Drag::Marquee {
            from: self.point(e.client_x(), e.client_y()),
            keep,
        });
    }

    /// The first movement of a drag: keep an Undo step and hold on to the pointer.
    fn begin(&self, e: &ev::PointerEvent) {
        self.ed.remember(self.ed.frame.get_untracked());
        if let Some(el) = self.overlay.get_untracked() {
            let _ = el.set_pointer_capture(e.pointer_id());
        }
        self.dragging.set(true);
    }

    fn moved_to(&self, e: &ev::PointerEvent) {
        let Some(mut drag) = self.drag.get_value() else {
            return;
        };
        // The button was let go outside the page.
        if e.buttons() == 0 {
            self.finish((e.client_x().into(), e.client_y().into()));
            return;
        }
        let ed = self.ed;
        let s = self.scale.get_untracked();
        let at = self.point(e.client_x(), e.client_y());
        let size = ed.frame.with_untracked(|f| (f.width, f.height));
        let page = ed.page.get_untracked();
        let far = |from: (f64, f64)| (at.0 - from.0).hypot(at.1 - from.1) * s >= SLOP;
        match &mut drag {
            Drag::Move {
                from,
                originals,
                moved,
                ..
            } => {
                if originals.is_empty() || (!*moved && !far(*from)) {
                    return;
                }
                if !*moved {
                    self.begin(e);
                    *moved = true;
                }
                let ids: Vec<Uuid> = originals.iter().map(|o| o.0).collect();
                let (mut dx, mut dy) = (at.0 - from.0, at.1 - from.1);
                let mut guides = Vec::new();
                if !e.alt_key() {
                    let upright = ed.page_now(|f, p| {
                        geom::around(
                            &ops::picked(p, &ids)
                                .iter()
                                .map(|el| {
                                    let from = originals.iter().find(|o| o.0 == el.id);
                                    from.map_or_else(|| ops::rect(f, el), |o| o.1)
                                        .turned(f64::from(el.rotation))
                                })
                                .collect::<Vec<_>>(),
                        )
                    });
                    if let Some(upright) = upright {
                        let (shift, found) =
                            geom::snap_move(upright.moved(dx, dy), &self.lines(&ids), NEAR / s);
                        dx += shift.0;
                        dy += shift.1;
                        guides = found;
                    }
                }
                self.guides.set(guides);
                ed.live(|f| {
                    for el in f.pages[page].elements.iter_mut() {
                        if let Some((_, r)) = originals.iter().find(|o| o.0 == el.id) {
                            ops::set_rect(size, el, r.moved(dx, dy));
                        }
                    }
                });
            }
            Drag::Resize {
                from,
                handle,
                original,
                moved,
            } => {
                if !*moved && !far(*from) {
                    return;
                }
                if !*moved {
                    self.begin(e);
                    *moved = true;
                }
                let (handle, id) = (*handle, original.id);
                let start = ed.frame.with_untracked(|f| ops::rect(f, original));
                let mut by = (at.0 - from.0, at.1 - from.1);
                let turn = f64::from(original.rotation);
                let mut guides = Vec::new();
                if turn == 0.0 && !e.alt_key() {
                    (by, guides) =
                        geom::snap_resize(start, handle, by, &self.lines(&[id]), NEAR / s);
                }
                self.guides.set(guides);
                let to = geom::resize(start, turn, handle, by, true);
                let text = matches!(original.kind, ElementKind::Text { .. });
                ed.live(|f| {
                    let Some(el) = f.pages[page].elements.iter_mut().find(|el| el.id == id) else {
                        return;
                    };
                    ops::set_rect(size, el, to);
                    if handle.0 != 0 && handle.1 != 0 {
                        table::scale_text(&mut el.kind, &original.kind, to.w / start.w);
                    }
                    // A corner makes text bigger or smaller; a side changes where it wraps.
                    if handle.0 != 0 && handle.1 != 0 {
                        if let (
                            ElementKind::Text { size: now, .. },
                            ElementKind::Text { size: was, .. },
                        ) = (&mut el.kind, &original.kind)
                        {
                            *now =
                                ((f64::from(*was) * to.w / start.w).round() as u32).clamp(8, 600);
                        }
                    }
                });
                if text {
                    ed.fit_text(vec![id]);
                }
            }
            Drag::Rotate {
                from,
                original,
                moved,
            } => {
                let id = original.id;
                let centre = ed.frame.with_untracked(|f| ops::rect(f, original).centre());
                let now = geom::angle(centre, at);
                if !*moved {
                    self.begin(e);
                    *moved = true;
                }
                let to =
                    geom::settle_angle(f64::from(original.rotation) + now - *from, e.shift_key());
                ed.live(|f| {
                    if let Some(el) = f.pages[page].elements.iter_mut().find(|el| el.id == id) {
                        el.rotation = to as f32;
                    }
                });
            }
            Drag::Border {
                from,
                column,
                at: index,
                original,
                moved,
            } => {
                if !*moved && !far(*from) {
                    return;
                }
                if !*moved {
                    self.begin(e);
                    *moved = true;
                }
                let by = table::along(size, original, *column, (at.0 - from.0, at.1 - from.1));
                let (column, index, original) = (*column, *index, original.clone());
                ed.live(|f| {
                    if let Some(el) = f.pages[page]
                        .elements
                        .iter_mut()
                        .find(|el| el.id == original.id)
                    {
                        el.kind = original.kind.clone();
                        if let ElementKind::Table { table } = &mut el.kind {
                            table.drag_border(column, index, by);
                        }
                    }
                });
            }
            Drag::Marquee { from, keep } => {
                let swept = Rect::new(
                    from.0.min(at.0),
                    from.1.min(at.1),
                    (at.0 - from.0).abs(),
                    (at.1 - from.1).abs(),
                );
                if swept.w * s < SLOP && swept.h * s < SLOP {
                    return;
                }
                if let Some(el) = self.overlay.get_untracked() {
                    let _ = el.set_pointer_capture(e.pointer_id());
                }
                self.marquee.set(Some(swept));
                let picked = ed.page_now(|f, p| {
                    let hit: Vec<Uuid> = p
                        .elements
                        .iter()
                        .filter(|el| !el.hidden && !el.locked)
                        .filter(|el| {
                            ops::rect(f, el)
                                .turned(f64::from(el.rotation))
                                .touches(&swept)
                        })
                        .map(|el| el.id)
                        .collect();
                    let mut picked = keep.clone();
                    for id in ops::with_groups(p, &hit) {
                        if !picked.contains(&id) {
                            picked.push(id);
                        }
                    }
                    picked
                });
                if ed.sel.get_untracked() != picked {
                    ed.sel.set(picked);
                }
            }
        }
        self.drag.set_value(Some(drag));
    }

    fn finish(&self, at: (f64, f64)) {
        let drag = self.drag.try_update_value(Option::take).flatten();
        self.guides.set(Vec::new());
        self.marquee.set(None);
        self.dragging.set(false);
        // A press that went nowhere on one of several selected picks that one alone.
        if let Some(Drag::Move {
            clicked,
            moved: false,
            was_alone,
            ..
        }) = drag
        {
            let ed = self.ed;
            let these = ed.page_now(|_, p| ops::with_groups(p, &[clicked]));
            if ed.sel.get_untracked() != these {
                ed.sel.set(these);
            }
            if table::press(ed, clicked, self.point(at.0 as i32, at.1 as i32)) {
                return;
            }
            let word = double_press(clicked.as_u128());
            let text = ed.page_now(|_, p| {
                ops::find(p, clicked)
                    .is_some_and(|e| !e.locked && matches!(e.kind, ElementKind::Text { .. }))
            });
            if was_alone && text && ed.editing.get_untracked() != Some(clicked) {
                let (x, y) = at;
                ed.pressed.set_value(Some(Press { x, y, word }));
                ed.editing.set(Some(clicked));
            }
        }
    }
}

/// A box in screen pixels, turned like its element.
fn screen_box(r: Rect, degrees: f32, s: f64) -> String {
    format!(
        "left:{:.2}px;top:{:.2}px;width:{:.2}px;height:{:.2}px;transform:rotate({degrees}deg)",
        r.x * s,
        r.y * s,
        r.w * s,
        r.h * s
    )
}

fn handles_of(kind: &ElementKind) -> Vec<(i8, i8)> {
    let corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
    let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    match kind {
        // A line is only made longer or shorter.
        ElementKind::Shape {
            shape: ShapeKind::Line | ShapeKind::Arrow,
            ..
        } => vec![(-1, 0), (1, 0)],
        // A text box is as tall as its words.
        ElementKind::Text { .. } => corners.into_iter().chain([(-1, 0), (1, 0)]).collect(),
        _ => corners.into_iter().chain(sides).collect(),
    }
}

fn handle_name((x, y): (i8, i8)) -> &'static str {
    match (x, y) {
        (-1, -1) => "nw",
        (1, -1) => "ne",
        (-1, 1) => "sw",
        (1, 1) => "se",
        (-1, 0) => "w",
        (1, 0) => "e",
        (0, -1) => "n",
        _ => "s",
    }
}

/// Whatever is being typed in: a text box, or a cell of a table.
#[component]
fn Typing(ed: DEd, scale: Memo<f64>) -> impl IntoView {
    let what = Memo::new(move |_| {
        let id = ed.editing.get()?;
        if ed.page_with(|_, p| table::is_table(p, id)) {
            ed.cell.get().map(|picked| (id, Some(picked.anchor)))
        } else {
            Some((id, None))
        }
    });
    move || {
        what.get().map(|(id, cell)| match cell {
            Some(cell) => view! { <table::CellEditor ed id cell scale /> }.into_any(),
            None => view! { <TextEditor ed id scale /> }.into_any(),
        })
    }
}

/// The text being typed in, laid exactly over the element it belongs to.
#[component]
fn TextEditor(ed: DEd, id: Uuid, scale: Memo<f64>) -> impl IntoView {
    let before = ed.frame.get_untracked();
    let at = ed.page.get_untracked().min(before.pages.len() - 1);
    let first = before.pages[at]
        .elements
        .iter()
        .find(|e| e.id == id)
        .map(|e| match &e.kind {
            ElementKind::Text { text, .. } => text.clone(),
            _ => String::new(),
        })
        .unwrap_or_default();
    let page_before = before.pages[at].clone();
    ed.remember(before.clone());
    let cancelled = StoredValue::new(false);
    let node = NodeRef::<html::Div>::new();
    let words = first.clone();
    Effect::new(move |_| {
        let Some(el) = node.get() else { return };
        el.set_text_content(Some(&words));
        let _ = el.focus();
        // A new box's stand-in words are replaced by typing. Otherwise the cursor goes where the
        // click was, or last when there was none.
        let stand_in = words.starts_with("Add a");
        let press = ed.pressed.try_update_value(Option::take).flatten();
        if stand_in {
            select_all(&el);
            return;
        }
        let _ = el.focus();
        request_animation_frame(move || {
            let _ = el.focus();
            match press {
                Some(press) => place_caret(&el, press),
                None => caret_at_end(&el),
            }
        });
    });
    on_cleanup(move || {
        if cancelled.get_value() || ed.frame.try_get_untracked().is_none() {
            return;
        }
        let (unchanged, empty) = ed.frame.with_untracked(|f| {
            let page = f.pages.get(at);
            let empty = page.and_then(|p| ops::find(p, id)).is_some_and(
                |e| matches!(&e.kind, ElementKind::Text { text, .. } if text.trim().is_empty()),
            );
            (page == Some(&page_before), empty)
        });
        if unchanged {
            ed.forget();
        } else if empty {
            ed.live(|f| {
                if let Some(p) = f.pages.get_mut(at) {
                    p.elements.retain(|e| e.id != id);
                }
            });
            ed.sel.set(Vec::new());
        }
    });

    let element = Memo::new(move |_| ed.element(id));
    let place = move || {
        let s = scale.get();
        element.get().map(|e| {
            let r = ed.frame.with_untracked(|f| ops::rect(f, &e));
            screen_box(r, e.rotation, s)
        })
    };
    let look = move || {
        element.get().map(|e| {
            let (width, behind, theme) = ed.page_with(|f, p| {
                let at = p.elements.iter().position(|o| o.id == id).unwrap_or(0);
                (
                    ops::rect(f, &e).w,
                    p.colour_behind(at, &f.theme),
                    f.theme.clone(),
                )
            });
            format!(
                "width:{width:.2}px;transform:scale({});{}{}",
                scale.get(),
                theme_vars(&theme),
                design_text_style(&e, &theme, behind.as_deref())
            )
        })
    };
    let heading = move || {
        element
            .get()
            .is_some_and(|e| matches!(e.kind, ElementKind::Text { heading: true, .. }))
    };

    view! {
        <div class="dc-typing" style=place on:pointerdown=|e| e.stop_propagation()>
            <div
                class="dz-text dc-words"
                on:click=move |e| {
                    // A triple-click takes everything; one or two are the browser's own.
                    if e.detail() >= 3 {
                        if let Some(el) = node.get_untracked() {
                            select_all(&el);
                        }
                    }
                }
                class:dz-heading=heading
                node_ref=node
                contenteditable="plaintext-only"
                spellcheck="false"
                style=look
                on:input=move |_| {
                    let Some(el) = node.get_untracked() else { return };
                    let typed = el.inner_text();
                    let tall = f64::from(el.offset_height());
                    ed.live(|f| {
                        let height = f64::from(f.height);
                        let Some(e) = f.pages[at].elements.iter_mut().find(|e| e.id == id) else {
                            return;
                        };
                        if let ElementKind::Text { text, .. } = &mut e.kind {
                            *text = typed;
                            e.h = ((tall / height * 100.0) as f32).clamp(0.5, 500.0);
                        }
                    });
                }
                on:keydown=move |e| {
                    let key = e.key().to_lowercase();
                    if key == "escape" {
                        e.prevent_default();
                        cancelled.set_value(true);
                        ed.forget();
                        ed.live(|f| f.pages[at] = before.pages[at].clone());
                        ed.editing.set(None);
                    } else if (e.ctrl_key() || e.meta_key()) && (key == "b" || key == "i") {
                        e.prevent_default();
                        ed.edit_selected("", |el| {
                            if let ElementKind::Text { bold, italic, .. } = &mut el.kind {
                                let flag = if key == "b" { bold } else { italic };
                                *flag = !*flag;
                            }
                        });
                    }
                    e.stop_propagation();
                }
            ></div>
        </div>
    }
}

/// One element's box over the page: what is pressed, and where its handles are.
#[component]
fn ElementBox(
    v: Board,
    id: Uuid,
    context: RwSignal<Option<(f64, f64)>>,
    picking: RwSignal<Option<Target>>,
) -> impl IntoView {
    let ed = v.ed;
    let element = Memo::new(move |_| ed.element(id));
    let selected = move || ed.sel.with(|s| s.contains(&id));
    let place = move || {
        let s = v.scale.get();
        element.get().map(|e| {
            let r = ed.frame.with_untracked(|f| ops::rect(f, &e));
            let shown = if e.hidden { ";display:none" } else { "" };
            format!("{}{shown}", screen_box(r, e.rotation, s))
        })
    };
    let locked = move || element.get().is_some_and(|e| e.locked);
    view! {
        <div
            class="dc-box"
            class:dc-on=selected
            class:dc-locked=locked
            data-box=id.to_string()
            style=place
            on:pointerdown=move |e| v.press_element(&e, id)
            on:dblclick=move |e| {
                e.stop_propagation();
                let Some(el) = element.get_untracked().filter(|el| !el.locked) else { return };
                match el.kind {
                    ElementKind::Image { .. } | ElementKind::Video { .. } => {
                        picking.set(Some(Target::Element(id)))
                    }
                    _ => {}
                }
            }
            on:contextmenu=move |e| {
                e.prevent_default();
                e.stop_propagation();
                if !ed.sel.with_untracked(|s| s.contains(&id)) {
                    ed.select(ed.page_now(|_, p| ops::with_groups(p, &[id])));
                }
                context.set(Some((e.client_x().into(), e.client_y().into())));
            }
        >
        </div>
    }
}

/// The selected element's handles, above every box so that nothing lying over it takes the press.
#[component]
fn Handles(v: Board) -> impl IntoView {
    let ed = v.ed;
    let alone = Memo::new(move |_| {
        ed.sel.with(|s| match s.as_slice() {
            [id] => Some(*id),
            _ => None,
        })
    });
    move || {
        alone.get().map(|id| {
            let element = Memo::new(move |_| ed.element(id));
            let place = move || {
                let s = v.scale.get();
                element.get().map(|e| {
                    let r = ed.frame.with_untracked(|f| ops::rect(f, &e));
                    screen_box(r, e.rotation, s)
                })
            };
            // Which handles there are changes only with the kind of element and its state.
            let handles = Memo::new(move |_| {
                element
                    .get()
                    .filter(|e| {
                        let typing = ed.editing.get() == Some(id)
                            && !matches!(e.kind, ElementKind::Table { .. });
                        !e.hidden
                            && !e.locked
                            && !typing
                            && !matches!(e.kind, ElementKind::Touch(_))
                    })
                    .map(|e| handles_of(&e.kind))
            });
            view! {
                <div class="dc-hold" style=place>
            {move || {
                handles
                    .get()
                    .map(|list| {
                        let sizes = list
                            .into_iter()
                            .map(|h| {
                                view! {
                                    <span
                                        class=format!("dc-handle dc-{}", handle_name(h))
                                        data-handle=handle_name(h)
                                        on:pointerdown=move |e| v.press_handle(&e, id, Some(h))
                                    ></span>
                                }
                            })
                            .collect_view();
                        view! {
                            {sizes}
                            <span
                                class="dc-handle dc-turn"
                                data-handle="turn"
                                title="Turn (Shift: steps of 15°)"
                                on:pointerdown=move |e| v.press_handle(&e, id, None)
                            >
                                "⟳"
                            </span>
                        }
                    })
            }}
                </div>
            }
        })
    }
}

/// Duplicate, Delete and the rest, beside the selection and never over it.
#[component]
fn MiniBar(v: Board) -> impl IntoView {
    let ed = v.ed;
    let more = RwSignal::new(false);
    let place = move || {
        let s = v.scale.get();
        let selected = ed.selected();
        let rects: Vec<Rect> = ed.frame.with(|f| {
            selected
                .iter()
                .map(|e| ops::rect(f, e).turned(f64::from(e.rotation)))
                .collect()
        });
        geom::around(&rects).map(|all| {
            let above = all.y * s - 50.0;
            // Below it clears the turning handle.
            let top = if above < -MARGIN + 4.0 {
                all.bottom() * s + 48.0
            } else {
                above
            };
            format!("left:{:.1}px;top:{top:.1}px", all.centre().0 * s)
        })
    };
    let row = move |words: &'static str, run: fn(DEd)| {
        view! {
            <button
                type="button"
                role="menuitem"
                on:click=move |_| {
                    more.set(false);
                    run(ed);
                }
            >
                {words}
            </button>
        }
    };
    let shown =
        move || !ed.sel.with(Vec::is_empty) && !v.dragging.get() && ed.editing.get().is_none();
    view! {
        <Show when=shown>
            <div class="dc-mini" style=place on:pointerdown=|e| e.stop_propagation()>
                <button type="button" class="fx-tool" title="Duplicate (Ctrl+D)" on:click=move |_| ed.duplicate()>
                    "Duplicate"
                </button>
                <button type="button" class="fx-tool" title="Delete (Del)" on:click=move |_| ed.delete()>
                    "Delete"
                </button>
                <span class="fx-menu-wrap">
                    <button
                        type="button"
                        class="fx-tool"
                        aria-label="More"
                        title="More (arrow keys nudge; with Shift, 10 px)"
                        aria-haspopup="menu"
                        on:click=move |_| more.update(|m| *m = !*m)
                    >
                        "⋯"
                    </button>
                    <Show when=move || more.get()>
                        <crate::ui::Menu on_close=Callback::new(move |()| more.set(false))>
                            {move || {
                                row(
                                    if ed.all_locked() { "Unlock (Ctrl+L)" } else { "Lock (Ctrl+L)" },
                                    |ed| ed.toggle_lock(),
                                )
                            }}
                            {row("Bring to front (Ctrl+])", |ed| ed.restack(true))}
                            {row("Send to back (Ctrl+[)", |ed| ed.restack(false))}
                            {row("Hide or show (Ctrl+Shift+H)", |ed| ed.toggle_hidden())}
                        </crate::ui::Menu>
                    </Show>
                </span>
            </div>
        </Show>
    }
}

fn dropped_files(e: &ev::DragEvent) -> Vec<web_sys::File> {
    let Some(list) = e.data_transfer().and_then(|d| d.files()) else {
        return Vec::new();
    };
    (0..list.length()).filter_map(|i| list.get(i)).collect()
}

#[component]
pub fn Canvas(
    ed: DEd,
    /// Where on the window the right button asked for the menu.
    context: RwSignal<Option<(f64, f64)>>,
    /// The frame a picture or video is being chosen for.
    picking: RwSignal<Option<Target>>,
) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let room = RwSignal::new((0.0f64, 0.0f64));
    Effect::new(move |_| {
        let Some(el) = area.get() else { return };
        let target = el.clone();
        let measure = move || {
            room.set((
                f64::from(target.client_width()),
                f64::from(target.client_height()),
            ));
        };
        measure();
        let callback = Closure::<dyn FnMut()>::new(measure);
        let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) else {
            return;
        };
        observer.observe(&el);
        let guard = SendWrapper::new((observer, callback));
        on_cleanup(move || guard.0.disconnect());
    });
    let (width, height, theme) = ed
        .frame
        .with_untracked(|f| (f.width, f.height, f.theme.clone()));
    let scale = Memo::new(move |_| {
        let (w, h) = room.get();
        let fit = ((w - 2.0 * MARGIN) / f64::from(width))
            .min((h - 2.0 * MARGIN) / f64::from(height))
            .max(0.05);
        ed.zoom.get().unwrap_or(fit)
    });
    let v = Board {
        ed,
        scale,
        overlay: NodeRef::new(),
        drag: StoredValue::new(None),
        dragging: RwSignal::new(false),
        guides: RwSignal::new(Vec::new()),
        marquee: RwSignal::new(None),
    };
    let overlay = v.overlay;

    // Touchpoints are numbered among those of their page, and sized for the frame.
    let unit = ed
        .frame
        .with_untracked(|f| f64::from(f.width.min(f.height)) / 1080.0);
    provide_context(frames_render::PageTouches(
        Signal::derive(move || ed.page_with(|_, p| frames_render::PageTouches::of(p))),
        unit,
    ));
    let ids = Memo::new(move |_| {
        ed.page_with(|_, p| p.elements.iter().map(|e| e.id).collect::<Vec<_>>())
    });
    let page_style = {
        let theme = theme.clone();
        move || ed.page_with(|_, p| design_page_style(p, &theme))
    };
    // Drawn again only when the page's picture changes, so a video is not restarted by an edit.
    let back = Memo::new(move |_| ed.page_with(|_, p| (p.id, p.background_media)));
    let background = move || {
        back.get();
        let kinds = ed.kinds.get();
        let at = ed.page_ix();
        ed.frame
            .with_untracked(|f| design_background(&f.pages[at], &kinds, false))
    };
    let drawn = {
        let theme = theme.clone();
        move |id: Uuid| {
            let theme = theme.clone();
            let element = Memo::new(move |_| ed.element(id));
            let style = move || {
                element.get().map(|e| {
                    let hidden = if e.hidden { ";display:none" } else { "" };
                    format!("{}{hidden}", design_box_style(&e))
                })
            };
            // What is inside changes with the element's kind, not with where it is.
            let inside = Memo::new(move |_| {
                let kind = element.get().map(|e| e.kind);
                let behind = ed.page_with(|f, p| {
                    let at = p.elements.iter().position(|e| e.id == id).unwrap_or(0);
                    p.colour_behind(at, &f.theme)
                });
                (kind, behind)
            });
            let content = move || {
                let (_, behind) = inside.get();
                element
                    .get_untracked()
                    .map(|e| design_content(&e, &theme, behind.as_deref(), false, true))
            };
            view! {
                <div
                    class="dz-el"
                    class:dc-hidden-words=move || ed.editing.get() == Some(id)
                    data-el=id.to_string()
                    style=style
                >
                    {content}
                </div>
            }
        }
    };

    let surface = move || {
        let s = scale.get();
        format!(
            "width:{:.2}px;height:{:.2}px",
            f64::from(width) * s,
            f64::from(height) * s
        )
    };
    // The brand's colours reach the page only, so the selection around it stays in the app's.
    let vars = theme_vars(&theme);

    view! {
        <div
            class="dc-scroll"
            node_ref=area
            on:pointerdown=move |_| ed.select(Vec::new())
            on:dragover=move |e| {
                if carries_media(&e) || carries(&e, DRAGGED_PRESET) || carries(&e, "Files") {
                    e.prevent_default();
                }
            }
            on:drop=move |e| {
                e.prevent_default();
                let at = v.point(e.client_x(), e.client_y());
                let data = |kind: &str| {
                    e.data_transfer()
                        .and_then(|d| d.get_data(kind).ok())
                        .filter(|d| !d.is_empty())
                };
                if let Some(preset) = data(DRAGGED_PRESET).and_then(|n| Preset::named(&n)) {
                    ed.add_preset(preset, Some(at));
                } else if let Some(media) = data(DRAGGED_MEDIA).and_then(|m| m.parse::<Uuid>().ok()) {
                    let video = ed.kinds.with_untracked(|k| k.is_video(media));
                    ed.add_media(media, video, Some(at));
                } else {
                    ed.upload(dropped_files(&e), Some(Some(at)));
                }
            }
        >
            <div class="dc-surface" style=surface>
                <div
                    class="stage still dc-stage"
                    style=move || {
                        format!("width:{width}px;height:{height}px;transform:scale({});{vars}", scale.get())
                    }
                >
                    <div class="dz-page" style=page_style>
                        {background}
                        <For each=move || ids.get() key=|id| *id children=drawn />
                    </div>
                </div>
                <div class="dc-veil" aria-hidden="true"></div>
                <div
                    class="dc-overlay"
                    node_ref=overlay
                    on:pointerdown=move |e| {
                        e.stop_propagation();
                        v.press_page(&e);
                    }
                    on:pointermove=move |e| v.moved_to(&e)
                    on:pointerup=move |e| v.finish((e.client_x().into(), e.client_y().into()))
                    on:pointercancel=move |_| v.finish((0.0, 0.0))
                    on:contextmenu=move |e| {
                        e.prevent_default();
                        context.set(Some((e.client_x().into(), e.client_y().into())));
                    }
                >
                    <For
                        each=move || ids.get()
                        key=|id| *id
                        children=move |id| {
                            view! { <ElementBox v id context picking /> }
                        }
                    />
                    // The box around several, so it is plain what moves together.
                    {move || {
                        let selected = ed.selected();
                        (selected.len() > 1)
                            .then(|| {
                                let rects: Vec<Rect> = ed
                                    .frame
                                    .with(|f| {
                                        selected
                                            .iter()
                                            .map(|e| ops::rect(f, e).turned(f64::from(e.rotation)))
                                            .collect()
                                    });
                                geom::around(&rects)
                                    .map(|all| {
                                        view! { <div class="dc-around" style=screen_box(all, 0.0, scale.get())></div> }
                                    })
                            })
                    }}
                    {move || {
                        let s = scale.get();
                        v.guides
                            .get()
                            .into_iter()
                            .map(|g| {
                                let (class, style) = if g.upright {
                                    ("dc-guide dc-guide-v", format!("left:{:.1}px", g.at * s))
                                } else {
                                    ("dc-guide dc-guide-h", format!("top:{:.1}px", g.at * s))
                                };
                                view! { <div class=class style=style></div> }
                            })
                            .collect_view()
                    }}
                    {move || {
                        v.marquee
                            .get()
                            .map(|r| {
                                view! { <div class="dc-marquee" style=screen_box(r, 0.0, scale.get())></div> }
                            })
                    }}
                    <Typing ed scale />
                    <table::Overlay v />
                    <Handles v />
                    <MiniBar v />
                </div>
            </div>
        </div>
    }
}

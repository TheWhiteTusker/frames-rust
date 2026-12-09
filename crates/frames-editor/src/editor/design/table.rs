//! Tables on the canvas: the size picker, picking cells, typing in them, dragging their lines, and
//! what the toolbar does to them.

use super::{canvas::Board, ops, state::DEd};
use frames_core::{Cell, Element, ElementKind, Page, Table, MAX_TRACKS};
use frames_render::{cell_text_colour, theme_vars};
use leptos::{ev, html, prelude::*};
use uuid::Uuid;

/// The picked cells of the selected table: the one first pressed and the far corner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Picked {
    pub anchor: (usize, usize),
    pub end: (usize, usize),
}

#[derive(Clone, Copy)]
pub enum Change {
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    DeleteRow,
    DeleteColumn,
    Merge,
    Unmerge,
}

fn table_of(page: &Page, id: Uuid) -> Option<(&Element, &Table)> {
    let element = ops::find(page, id)?;
    match &element.kind {
        ElementKind::Table { table } => Some((element, table)),
        _ => None,
    }
}

pub fn is_table(page: &Page, id: Uuid) -> bool {
    table_of(page, id).is_some()
}

/// A page point as fractions of the element's box, allowing for its turn.
fn within(size: (u32, u32), e: &Element, at: (f64, f64)) -> (f32, f32) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let (ew, eh) = (f64::from(e.w) / 100.0 * w, f64::from(e.h) / 100.0 * h);
    let centre = (
        f64::from(e.x) / 100.0 * w + ew / 2.0,
        f64::from(e.y) / 100.0 * h + eh / 2.0,
    );
    let (sin, cos) = (-f64::from(e.rotation)).to_radians().sin_cos();
    let (dx, dy) = (at.0 - centre.0, at.1 - centre.1);
    (
        ((dx * cos - dy * sin) / ew + 0.5) as f32,
        ((dx * sin + dy * cos) / eh + 0.5) as f32,
    )
}

/// How far a drag on the page goes across (or down) the table, as a share of it.
pub fn along(size: (u32, u32), e: &Element, column: bool, by: (f64, f64)) -> f32 {
    let (sin, cos) = (-f64::from(e.rotation)).to_radians().sin_cos();
    let (turned, whole) = match column {
        true => (
            by.0 * cos - by.1 * sin,
            f64::from(e.w) / 100.0 * f64::from(size.0),
        ),
        false => (
            by.0 * sin + by.1 * cos,
            f64::from(e.h) / 100.0 * f64::from(size.1),
        ),
    };
    (turned / whole) as f32
}

fn cell_under(ed: DEd, id: Uuid, at: (f64, f64)) -> Option<(usize, usize)> {
    ed.page_now(|f, p| {
        let (e, table) = table_of(p, id)?;
        let (x, y) = within((f.width, f.height), e, at);
        (!e.locked).then(|| table.cell_at(x, y))
    })
}

/// A press on a table that did not move it: start typing in the cell there.
pub fn press(ed: DEd, id: Uuid, at: (f64, f64)) -> bool {
    let Some(cell) = cell_under(ed, id, at) else {
        return false;
    };
    ed.editing.set(None);
    ed.cell.set(Some(Picked {
        anchor: cell,
        end: cell,
    }));
    ed.editing.set(Some(id));
    true
}

/// Shift-press: pick from the first cell to this one.
pub fn stretch(ed: DEd, id: Uuid, at: (f64, f64)) -> bool {
    let picked = ed.cell.get_untracked();
    let alone = ed.sel.get_untracked() == [id];
    match (picked, alone, cell_under(ed, id, at)) {
        (Some(picked), true, Some(end)) => {
            ed.editing.set(None);
            ed.cell.set(Some(Picked { end, ..picked }));
            true
        }
        _ => false,
    }
}

/// Resizing by a corner makes the words bigger or smaller with the table.
pub fn scale_text(now: &mut ElementKind, was: &ElementKind, by: f64) {
    let (ElementKind::Table { table: now }, ElementKind::Table { table: was }) = (now, was) else {
        return;
    };
    fn times(size: u32, by: f64) -> u32 {
        ((f64::from(size) * by).round() as u32).clamp(8, 600)
    }
    now.size = times(was.size, by);
    for (cell, old) in now.cells.iter_mut().zip(&was.cells) {
        cell.size = old.size.map(|size| times(size, by));
    }
}

/// Change the table, as one Undo step.
pub fn edit(ed: DEd, id: Uuid, change: impl Fn(&mut Table)) {
    ed.edit_elements("", &[id], |e| {
        if let ElementKind::Table { table } = &mut e.kind {
            change(table);
        }
    });
}

/// Change the picked cells, or every cell when none is picked.
pub fn each_picked(ed: DEd, id: Uuid, change: impl Fn(&mut Cell)) {
    let picked = ed.cell.get_untracked();
    edit(ed, id, |table| match picked {
        Some(p) => {
            let (top, left, bottom, right) = table.block(p.anchor, p.end);
            for r in top..=bottom {
                for c in left..=right {
                    if let Some(cell) = table.cell_mut(r, c) {
                        change(cell);
                    }
                }
            }
        }
        None => table.cells.iter_mut().for_each(&change),
    });
}

/// Rows, columns and merging. With no cell picked, rows and columns work at the end.
pub fn change(ed: DEd, id: Uuid, what: Change) {
    let picked = ed.cell.get_untracked();
    ed.editing.set(None);
    ed.edit_elements("", &[id], |e| {
        let ElementKind::Table { table } = &mut e.kind else {
            return;
        };
        let last = (table.rows.len() - 1, table.cols.len() - 1);
        let (a, b) = picked.map_or((last, last), |p| (p.anchor, p.end));
        let (top, left, bottom, right) = table.block(a, b);
        let (tall, wide) = (
            table.rows.iter().sum::<f32>(),
            table.cols.iter().sum::<f32>(),
        );
        let room = |tracks: &[f32]| tracks.len() < MAX_TRACKS;
        match what {
            Change::RowAbove if room(&table.rows) => {
                table.insert_row(top);
            }
            Change::RowBelow if room(&table.rows) => {
                table.insert_row(bottom + 1);
            }
            Change::ColumnLeft if room(&table.cols) => {
                table.insert_col(left);
            }
            Change::ColumnRight if room(&table.cols) => {
                table.insert_col(right + 1);
            }
            Change::DeleteRow => {
                table.delete_row(a.0);
            }
            Change::DeleteColumn => {
                table.delete_col(a.1);
            }
            Change::Merge => table.merge((top, left, bottom, right)),
            Change::Unmerge => table.unmerge(a.0, a.1),
            _ => {}
        }
        // The other rows and columns keep their size; the table grows or shrinks.
        e.h *= table.rows.iter().sum::<f32>() / tall;
        e.w *= table.cols.iter().sum::<f32>() / wide;
    });
    // The cells picked before may not be there any more.
    ed.cell.set(None);
}

/// Where a block of cells is, as percentages of the table.
fn place_of(table: &Table, (top, left, bottom, right): frames_core::Block) -> String {
    let share = |tracks: &[f32], from: usize, to: usize| {
        let all: f32 = tracks.iter().sum();
        let before: f32 = tracks.iter().take(from).sum();
        let span: f32 = tracks.iter().skip(from).take(to + 1 - from).sum();
        (before / all * 100.0, span / all * 100.0)
    };
    let (x, w) = share(&table.cols, left, right);
    let (y, h) = share(&table.rows, top, bottom);
    format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%")
}

/// The element's box on screen, turned with it.
fn on_screen(size: (u32, u32), e: &Element, s: f64) -> String {
    let (w, h) = (f64::from(size.0) * s / 100.0, f64::from(size.1) * s / 100.0);
    format!(
        "left:{:.2}px;top:{:.2}px;width:{:.2}px;height:{:.2}px;transform:rotate({}deg)",
        f64::from(e.x) * w,
        f64::from(e.y) * h,
        f64::from(e.w) * w,
        f64::from(e.h) * h,
        e.rotation
    )
}

/// Over the selected table: the picked cells, and its lines to drag.
#[component]
pub fn Overlay(v: Board) -> impl IntoView {
    let ed = v.ed;
    move || {
        let [id] = ed.sel.get()[..] else {
            return None;
        };
        let s = v.scale.get();
        let (size, element, table) = ed.page_with(|f, p| {
            table_of(p, id).map(|(e, t)| ((f.width, f.height), e.clone(), t.clone()))
        })?;
        if element.hidden || element.locked {
            return None;
        }
        let picked = ed.cell.get().map(|p| {
            let place = place_of(&table, table.block(p.anchor, p.end));
            view! { <div class="dc-picked" style=place></div> }
        });
        let lines = |column: bool| {
            let tracks = if column { &table.cols } else { &table.rows };
            let all: f32 = tracks.iter().sum();
            let mut edge = 0.0;
            tracks
                .iter()
                .take(tracks.len().saturating_sub(1))
                .enumerate()
                .map(|(n, t)| {
                    edge += t / all * 100.0;
                    let (class, side) = match column {
                        true => ("dc-line dc-line-col", "left"),
                        false => ("dc-line dc-line-row", "top"),
                    };
                    view! {
                        <div
                            class=class
                            style=format!("{side}:{edge}%")
                            on:pointerdown=move |e: ev::PointerEvent| {
                                v.press_border(&e, id, column, n)
                            }
                        ></div>
                    }
                })
                .collect_view()
        };
        // While a line is held the pointer belongs to the canvas, so redrawing it is safe.
        Some(view! {
            <div class="dc-hold" style=on_screen(size, &element, s)>
                {picked}
                {lines(true)}
                {lines(false)}
            </div>
        })
    }
}

/// The box a cell is typed in, laid over it. Tab and Shift+Tab move on; Escape takes it back.
#[component]
pub fn CellEditor(ed: DEd, id: Uuid, cell: (usize, usize), scale: Memo<f64>) -> impl IntoView {
    let before = ed.frame.get_untracked();
    let at = ed.page.get_untracked().min(before.pages.len() - 1);
    let page_before = before.pages[at].clone();
    let first = table_of(&page_before, id)
        .and_then(|(_, t)| t.cell(cell.0, cell.1))
        .map(|c| c.text.clone())
        .unwrap_or_default();
    ed.remember(before.clone());
    let cancelled = StoredValue::new(false);
    let node = NodeRef::<html::Textarea>::new();
    Effect::new(move |_| {
        let Some(el) = node.get() else { return };
        request_animation_frame(move || {
            let _ = el.focus();
        });
    });
    let unchanged_page = page_before.clone();
    on_cleanup(move || {
        let same = ed
            .frame
            .try_with_untracked(|f| f.pages.get(at) == Some(&unchanged_page));
        if !cancelled.get_value() && same == Some(true) {
            ed.forget();
        }
    });
    let look = move || {
        let s = scale.get();
        ed.page_with(|f, p| {
            let (e, table) = table_of(p, id)?;
            let c = table.cell(cell.0, cell.1)?;
            let under = p.elements.iter().position(|o| o.id == id).unwrap_or(0);
            let behind = p.colour_behind(under, &f.theme);
            let fill = c.fill_colour(&f.theme);
            let back = match fill {
                Some(fill) if fill.len() == 7 => fill,
                _ => p.colour(&f.theme),
            };
            let size = f64::from(c.size.unwrap_or(table.size)) * s;
            let font = c
                .font
                .as_deref()
                .map(|font| format!("'{}'", frames_core::nearest_font(font)))
                .unwrap_or_else(|| "var(--font-body)".to_string());
            Some((
                on_screen((f.width, f.height), e, s),
                format!(
                    "{};{}font-family:{font};font-size:{size:.2}px;font-weight:{};\
                     text-align:{};padding:{:.2}px {:.2}px;background:{back};color:{}",
                    place_of(table, table.block(cell, cell)),
                    theme_vars(&f.theme),
                    if c.bold { 700 } else { 400 },
                    match c.align {
                        frames_core::Align::Left => "left",
                        frames_core::Align::Center => "center",
                        frames_core::Align::Right => "right",
                        frames_core::Align::Justify => "justify",
                    },
                    size * 0.2,
                    size * 0.5,
                    cell_text_colour(c, &f.theme, behind.as_deref()),
                ),
            ))
        })
    };
    let before = page_before;
    view! {
        <div class="dc-hold" style=move || look().map(|l| l.0)>
            <textarea
                class="dc-cell-words"
                node_ref=node
                spellcheck="false"
                aria-label="Cell text"
                style=move || look().map(|l| l.1)
                prop:value=first
                on:pointerdown=|e| e.stop_propagation()
                on:input=move |e| {
                    let typed = event_target_value(&e);
                    ed.live(|f| {
                        let Some(el) = f.pages[at].elements.iter_mut().find(|el| el.id == id) else {
                            return;
                        };
                        if let ElementKind::Table { table } = &mut el.kind {
                            if let Some(c) = table.cell_mut(cell.0, cell.1) {
                                c.text = typed;
                            }
                        }
                    });
                }
                on:keydown=move |e| {
                    e.stop_propagation();
                    match e.key().as_str() {
                        "Escape" => {
                            e.prevent_default();
                            cancelled.set_value(true);
                            ed.forget();
                            let page = before.clone();
                            ed.live(|f| f.pages[at] = page);
                            ed.editing.set(None);
                        }
                        "Tab" => {
                            e.prevent_default();
                            let next = ed.page_now(|_, p| {
                                table_of(p, id).and_then(|(_, t)| t.next(cell, e.shift_key()))
                            });
                            if let Some(next) = next {
                                ed.cell.set(Some(Picked { anchor: next, end: next }));
                            }
                        }
                        _ => {}
                    }
                }
            ></textarea>
        </div>
    }
}

/// Rows × columns, chosen by pointing at a small grid.
#[component]
pub fn Picker(ed: DEd) -> impl IntoView {
    let over = RwSignal::new((0usize, 0usize));
    let squares = (1..=MAX_TRACKS)
        .flat_map(|r| (1..=MAX_TRACKS).map(move |c| (r, c)))
        .map(|(r, c)| {
            let words = format!("{r} × {c} table");
            view! {
                <button
                    type="button"
                    title=words.clone()
                    aria-label=words
                    class:dc-over=move || {
                        let (or, oc) = over.get();
                        r <= or && c <= oc
                    }
                    on:pointerenter=move |_| over.set((r, c))
                    on:focus=move |_| over.set((r, c))
                    on:click=move |_| ed.add_table(r, c)
                ></button>
            }
        })
        .collect_view();
    view! {
        <div class="dc-pick" on:pointerleave=move |_| over.set((0, 0))>{squares}</div>
        <p class="fx-hint">
            {move || match over.get() {
                (0, _) => "Pick rows and columns.".to_string(),
                (r, c) => format!("{r} rows × {c} columns"),
            }}
        </p>
    }
}

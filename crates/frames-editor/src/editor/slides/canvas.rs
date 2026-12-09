//! The handles drawn over the slide: selecting, moving and resizing (with guides), and typing in
//! text where it is.

use super::{cards, frame, measure, slider, State};
use frames_core::{snap, Align, FontRole, Link, SlideElement, SlideKind, TextRole, TextStyle};
use leptos::{html, prelude::*, wasm_bindgen::JsCast, web_sys};
use uuid::Uuid;

/// A press that may become a drag.
#[derive(Clone)]
pub(super) struct Drag {
    from: (f64, f64),
    /// The slide's size on the page.
    size: (f64, f64),
    before: Vec<(Uuid, [f32; 4])>,
    /// Words in what is being resized: they keep their height and stay in the middle.
    texts: Vec<Uuid>,
    /// Which edges a handle moves (-1, 0 or 1 across and down); `None` moves the whole.
    pub(super) handle: Option<(i8, i8)>,
    pub(super) moved: bool,
    /// Letting go without a drag starts typing in this.
    types: Option<Uuid>,
}

/// A box drawn over empty space to select what it touches.
#[derive(Clone)]
pub(super) struct Lasso {
    from: (f64, f64),
    now: (f64, f64),
    /// What was selected before, when Shift was held.
    keep: Vec<Uuid>,
}

impl Lasso {
    pub(super) fn moved(&self) -> bool {
        (self.now.0 - self.from.0).abs() >= 3.0 || (self.now.1 - self.from.1).abs() >= 3.0
    }

    /// Left, top, width and height on the page.
    pub(super) fn style(&self) -> String {
        format!(
            "left:{}px;top:{}px;width:{}px;height:{}px",
            self.from.0.min(self.now.0),
            self.from.1.min(self.now.1),
            (self.now.0 - self.from.0).abs(),
            (self.now.1 - self.from.1).abs()
        )
    }
}

/// A press on empty space: it clears the selection (Shift keeps it) and may become a box.
pub(super) fn lasso_start(state: State, e: &web_sys::PointerEvent) {
    if e.button() != 0 {
        return;
    }
    let keep = if e.shift_key() {
        state.sel.get_untracked()
    } else {
        Vec::new()
    };
    let at = (e.client_x().into(), e.client_y().into());
    state.lasso.set(Some(Lasso {
        from: at,
        now: at,
        keep,
    }));
}

/// What the box touches, as the elements are drawn; smart blocks are left out.
fn lasso_moved(state: State, lasso: &Lasso) {
    let over = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".sd-over").ok().flatten());
    let (Some(over), Some(slide)) = (over, state.slide_now()) else {
        return;
    };
    let r = over.get_bounding_client_rect();
    let pc = |x: f64, y: f64| {
        (
            ((x - r.left()) / r.width().max(1.0) * 100.0) as f32,
            ((y - r.top()) / r.height().max(1.0) * 100.0) as f32,
        )
    };
    let (ax, ay) = pc(lasso.from.0, lasso.from.1);
    let (bx, by) = pc(lasso.now.0, lasso.now.1);
    let (l, rt, t, b) = (ax.min(bx), ax.max(bx), ay.min(by), ay.max(by));
    let fits = state.fits.get_untracked();
    let hit: Vec<Uuid> = slide
        .elements
        .iter()
        .filter(|el| !matches!(el.kind, SlideKind::Block(_)))
        .filter(|el| {
            let [x, y, w, h] = fits
                .iter()
                .find(|f| f.0 == el.id)
                .map_or_else(|| el.bounds(), |f| f.1);
            x < rt && x + w > l && y < b && y + h > t
        })
        .map(|el| el.id)
        .collect();
    let mut all = lasso.keep.clone();
    all.extend(slide.with_groups(&hit));
    let all: Vec<Uuid> = slide
        .elements
        .iter()
        .map(|el| el.id)
        .filter(|id| all.contains(id))
        .collect();
    if state.sel.get_untracked() != all {
        state.sel.set(all);
    }
}

fn size_of_slide(e: &web_sys::PointerEvent) -> (f64, f64) {
    e.current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .and_then(|t| t.closest(".sd-over").ok().flatten())
        .map_or((1.0, 1.0), |o| {
            let r = o.get_bounding_client_rect();
            (r.width().max(1.0), r.height().max(1.0))
        })
}

fn has_text(e: &SlideElement) -> bool {
    e.text_limit().is_some()
}

fn press(state: State, id: Uuid, handle: Option<(i8, i8)>, e: &web_sys::PointerEvent) {
    e.stop_propagation();
    if e.button() != 0 {
        return;
    }
    e.prevent_default();
    state.finish_typing();
    state.card.set(None);
    let Some(slide) = state.slide_now() else {
        return;
    };
    let was = state.sel.get_untracked();
    let group = slide.with_groups(&[id]);
    let picked = was.contains(&id);
    if e.shift_key() && handle.is_none() {
        state.sel.update(|s| {
            if picked {
                s.retain(|i| !group.contains(i));
            } else {
                s.extend(&group);
            }
        });
        return;
    }
    if !picked {
        state.sel.set(group.clone());
    }
    let sel = state.sel.get_untracked();
    // A second press on selected text types in it.
    let types = (picked && sel == [id] && handle.is_none())
        .then(|| slide.element(id).filter(|e| has_text(e)).map(|e| e.id))
        .flatten();
    let before = slide
        .elements
        .iter()
        .filter(|el| sel.contains(&el.id) && !el.locked)
        // A handle starts from the box that is seen; a move keeps the element's own.
        .map(|el| {
            let from = handle.and_then(|_| measure::fit(state, el.id));
            (el.id, from.unwrap_or_else(|| el.bounds()))
        })
        .collect();
    state.drag.set_value(Some(Drag {
        from: (e.client_x().into(), e.client_y().into()),
        size: size_of_slide(e),
        before,
        texts: slide
            .elements
            .iter()
            .filter(|el| sel.contains(&el.id) && matches!(el.kind, SlideKind::Text { .. }))
            .map(|el| el.id)
            .collect(),
        handle,
        moved: false,
        types,
    }));
}

fn resized([x, y, w, h]: [f32; 4], (hx, hy): (i8, i8), dx: f32, dy: f32) -> [f32; 4] {
    let (mut x, mut y, mut w, mut h) = (x, y, w, h);
    if hx < 0 {
        let by = dx.min(w - 1.0);
        x += by;
        w -= by;
    } else if hx > 0 {
        w = (w + dx).max(1.0);
    }
    if hy < 0 {
        let by = dy.min(h - 1.0);
        y += by;
        h -= by;
    } else if hy > 0 {
        h = (h + dy).max(1.0);
    }
    [x, y, w, h]
}

/// Several boxes resized as one (a group): the box around them is dragged, and each keeps its
/// place in it, scaled. Words keep their height and stay in the middle of where they were, so the
/// label of a button stays centred and its text size does not change.
fn scaled_together(
    before: &[(Uuid, [f32; 4])],
    texts: &[Uuid],
    handle: (i8, i8),
    dx: f32,
    dy: f32,
) -> Vec<(Uuid, [f32; 4])> {
    let left = before.iter().map(|b| b.1[0]).fold(f32::MAX, f32::min);
    let top = before.iter().map(|b| b.1[1]).fold(f32::MAX, f32::min);
    let right = before
        .iter()
        .map(|b| b.1[0] + b.1[2])
        .fold(f32::MIN, f32::max);
    let bottom = before
        .iter()
        .map(|b| b.1[1] + b.1[3])
        .fold(f32::MIN, f32::max);
    let around = [left, top, right - left, bottom - top];
    let [nx, ny, nw, nh] = resized(around, handle, dx, dy);
    let (sx, sy) = (nw / around[2].max(0.01), nh / around[3].max(0.01));
    before
        .iter()
        .map(|&(id, [x, y, w, h])| {
            let (x2, w2) = (nx + (x - left) * sx, w * sx);
            if texts.contains(&id) {
                let middle = ny + (y + h / 2.0 - top) * sy;
                (id, [x2, middle - h / 2.0, w2, h])
            } else {
                (id, [x2, ny + (y - top) * sy, w2, h * sy])
            }
        })
        .collect()
}

/// The grips around a group, to resize it as one.
pub(super) fn group_grips(state: State) -> impl IntoView {
    move || {
        let slide = state.slide()?;
        let sel = state.sel.get();
        let members: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| sel.contains(&e.id))
            .collect();
        let first = members.first()?;
        let group = first.group?;
        if members.len() < 2 || members.iter().any(|e| e.group != Some(group) || e.locked) {
            return None;
        }
        let first = first.id;
        let boxes: Vec<[f32; 4]> = members
            .iter()
            .map(|e| {
                let live = state
                    .live
                    .with(|l| l.iter().find(|b| b.0 == e.id).map(|b| b.1));
                live.or_else(|| {
                    state
                        .fits
                        .with(|f| f.iter().find(|b| b.0 == e.id).map(|b| b.1))
                })
                .unwrap_or_else(|| e.bounds())
            })
            .collect();
        let left = boxes.iter().map(|b| b[0]).fold(f32::MAX, f32::min);
        let top = boxes.iter().map(|b| b[1]).fold(f32::MAX, f32::min);
        let right = boxes.iter().map(|b| b[0] + b[2]).fold(f32::MIN, f32::max);
        let bottom = boxes.iter().map(|b| b[1] + b[3]).fold(f32::MIN, f32::max);
        let place = format!(
            "left:{left}%;top:{top}%;width:{}%;height:{}%",
            right - left,
            bottom - top
        );
        let grips = [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .into_iter()
        .map(|(hx, hy): (i8, i8)| {
            let at = format!(
                "left:{}%;top:{}%;cursor:{}",
                50 + 50 * i32::from(hx),
                50 + 50 * i32::from(hy),
                resize_cursor(hx, hy)
            );
            view! {
                <span
                    class="sd-grip"
                    style=at
                    on:pointerdown=move |e| press(state, first, Some((hx, hy)), &e)
                ></span>
            }
        })
        .collect_view();
        Some(view! { <div class="sd-groupbox" style=place>{grips}</div> })
    }
}

pub(super) fn pointer_moved(state: State, e: &web_sys::PointerEvent) {
    if let Some(mut lasso) = state.lasso.get_untracked() {
        lasso.now = (e.client_x().into(), e.client_y().into());
        if lasso.moved() {
            lasso_moved(state, &lasso);
        }
        state.lasso.set(Some(lasso));
        return;
    }
    let Some(mut drag) = state.drag.try_get_value().flatten() else {
        return;
    };
    let (px, py) = (
        f64::from(e.client_x()) - drag.from.0,
        f64::from(e.client_y()) - drag.from.1,
    );
    if !drag.moved && px.abs() < 3.0 && py.abs() < 3.0 {
        return;
    }
    if !drag.moved {
        drag.moved = true;
        state.drag.set_value(Some(drag.clone()));
    }
    let dx = (px / drag.size.0 * 100.0) as f32;
    let dy = (py / drag.size.1 * 100.0) as f32;
    if let Some(handle) = drag.handle {
        let now = if drag.before.len() > 1 {
            scaled_together(&drag.before, &drag.texts, handle, dx, dy)
        } else {
            drag.before
                .iter()
                .map(|(id, b)| (*id, resized(*b, handle, dx, dy)))
                .collect()
        };
        apply_live(&now);
        state.live.set(now);
        return;
    }
    // What is moved snaps, as one box, to the slide and to what is not moving: as they are seen.
    let seen: Vec<[f32; 4]> = drag
        .before
        .iter()
        .map(|(id, own)| measure::fit(state, *id).unwrap_or(*own))
        .collect();
    let Some(first) = seen.first().copied() else {
        return;
    };
    let others: Vec<[f32; 4]> = state.slide_now().map_or_else(Vec::new, |s| {
        s.elements
            .iter()
            .filter(|el| !matches!(el.kind, SlideKind::Block(_)))
            .filter(|el| !drag.before.iter().any(|b| b.0 == el.id))
            .map(|el| measure::fit(state, el.id).unwrap_or_else(|| el.bounds()))
            .collect()
    });
    let right = seen.iter().map(|b| b[0] + b[2]).fold(f32::MIN, f32::max);
    let bottom = seen.iter().map(|b| b[1] + b[3]).fold(f32::MIN, f32::max);
    let left = seen.iter().map(|b| b[0]).fold(first[0], f32::min);
    let top = seen.iter().map(|b| b[1]).fold(first[1], f32::min);
    let moving = [left + dx, top + dy, right - left, bottom - top];
    // Alt moves freely.
    let (sx, sy, across, down) = if e.alt_key() {
        (0.0, 0.0, None, None)
    } else {
        snap(moving, &others)
    };
    state.guides.set((across, down));
    let now: Vec<(Uuid, [f32; 4])> = drag
        .before
        .iter()
        .map(|(id, [x, y, w, h])| (*id, [x + dx + sx, y + dy + sy, *w, *h]))
        .collect();
    apply_live(&now);
    state.live.set(now);
}

/// Moves and resizes the drawn items themselves as the pointer drags, not only their outlines.
/// The drawing is made again from the saved bounds when the pointer is let go.
fn apply_live(now: &[(Uuid, [f32; 4])]) {
    for (id, [x, y, w, h]) in now {
        for drawn in measure::all(&format!(".sd-stage [data-fit=\"{id}\"]")) {
            if let Some(el) = drawn.dyn_ref::<web_sys::HtmlElement>() {
                let css = el.style();
                let _ = css.set_property("left", &format!("{x}%"));
                let _ = css.set_property("top", &format!("{y}%"));
                let _ = css.set_property("width", &format!("{w}%"));
                let _ = css.set_property("height", &format!("{h}%"));
            }
        }
    }
}

/// The arrow a handle shows: along the edge or across the corner it drags.
fn resize_cursor(hx: i8, hy: i8) -> &'static str {
    match (hx, hy) {
        (0, _) => "ns-resize",
        (_, 0) => "ew-resize",
        (a, b) if a == b => "nwse-resize",
        _ => "nesw-resize",
    }
}

pub(super) fn pointer_up(state: State) {
    if state.lasso.get_untracked().is_some() {
        state.lasso.set(None);
    }
    let Some(drag) = state.drag.try_update_value(Option::take).flatten() else {
        return;
    };
    let now = state.live.get_untracked();
    state.live.set(Vec::new());
    state.guides.set((None, None));
    if drag.moved {
        if !now.is_empty() {
            state.on_slide(|slide| {
                for (id, bounds) in now {
                    if let Some(e) = slide.element_mut(id) {
                        e.set_bounds(bounds);
                    }
                }
            });
        }
    } else if let Some(id) = drag.types {
        state.start_typing(id);
    }
}

/// Typed as it will look: the brand's font and colour, on the colour behind.
fn looks(state: State, e: &SlideElement, role: TextRole, size: f64) -> String {
    let style = match &e.kind {
        SlideKind::Text { style, .. } => *style,
        _ => TextStyle::default(),
    };
    let at = state.at.get_untracked();
    state.deck.with_untracked(|d| {
        let behind = d
            .slides
            .get(at)
            .map_or_else(|| d.theme.background.clone(), |s| s.behind(e.id, &d.theme));
        let heading = match style.font {
            FontRole::Heading => true,
            FontRole::Body => false,
            FontRole::Auto => matches!(role, TextRole::Heading | TextRole::Title),
        };
        let font = if heading {
            &d.theme.heading_font
        } else {
            &d.theme.body_font
        };
        let bold = style
            .bold
            .unwrap_or(matches!(role, TextRole::Heading | TextRole::Title));
        let align = match style.align {
            Some(Align::Center) => "center",
            Some(Align::Right) => "right",
            _ => "left",
        };
        format!(
            "font-size:{:.2}cqmin;font-family:'{}';font-weight:{};font-style:{};text-align:{align};color:{};background:{behind}",
            size * style.size.factor(),
            frames_core::nearest_font(font),
            if bold { 700 } else { 400 },
            if style.italic { "italic" } else { "normal" },
            d.theme.picked_ink(style.ink, &behind),
        )
    })
}

fn typing_box(state: State, e: &SlideElement) -> AnyView {
    match &e.kind {
        SlideKind::Table(table) => frame::table_typing(state, table).into_any(),
        _ => words_box(state, e).into_any(),
    }
}

fn words_box(state: State, e: &SlideElement) -> AnyView {
    let limit = e.text_limit().unwrap_or(400);
    let role = match &e.kind {
        SlideKind::Text { role, .. } => *role,
        _ => TextRole::Plain,
    };
    let size = match role {
        TextRole::Heading | TextRole::Title => 5.0,
        TextRole::Body => 2.6,
        _ => 2.8,
    };
    let look = looks(state, e, role, size);
    let id = e.id;
    let at = state.at.get_untracked();
    let behind = state.deck.with_untracked(|d| {
        d.slides
            .get(at)
            .map_or_else(|| d.theme.background.clone(), |s| s.behind(id, &d.theme))
    });
    // A text is typed on the rich surface; a button on a plain box.
    if matches!(e.kind, SlideKind::Text { .. }) && super::rich::typing_in(state, id) {
        return super::rich::surface(state, id, limit, look, behind, None, true).into_any();
    }
    on_cleanup(move || {
        for drawn in measure::all(&format!(".sd-stage [data-fit=\"{id}\"]")) {
            let _ = drawn.remove_attribute("data-typing");
        }
    });
    let area = NodeRef::<html::Textarea>::new();
    Effect::new(move |_| {
        if let Some(a) = area.get() {
            let behind = behind.clone();
            request_animation_frame(move || {
                // As it is drawn; until it is, the nearest guess stays.
                if let Some(el) = measure::element_words(id) {
                    if let Some(css) = measure::copied(&el, &behind) {
                        let place = measure::placed(&el, &a, false).unwrap_or_default();
                        let _ = a.set_attribute("style", &format!("{css}{place}"));
                    }
                    // The words drawn below would show through the see-through box.
                    if let Ok(Some(drawn)) = el.closest("[data-fit]") {
                        let _ = drawn.set_attribute("data-typing", "");
                    }
                }
                let _ = a.focus();
            });
        }
    });
    view! {
        <textarea
            class="sd-typing"
            style=look
            maxlength=limit.to_string()
            node_ref=area
            prop:value=state.draft.get_untracked()
            on:pointerdown=|e| e.stop_propagation()
            on:input=move |e| state.draft.set(event_target_value(&e))
            on:blur=move |_| state.finish_typing()
            on:keydown=move |e| {
                if e.key() == "Escape" {
                    e.prevent_default();
                    e.stop_propagation();
                    state.finish_typing();
                    return;
                }
                // B, I and U style the whole box while its words are typed.
                if e.ctrl_key() || e.meta_key() {
                    let face = match e.key().to_lowercase().as_str() {
                        "b" => Some(super::words::Face::Bold),
                        "i" => Some(super::words::Face::Italic),
                        "u" => Some(super::words::Face::Underline),
                        _ => None,
                    };
                    if let Some(face) = face {
                        e.prevent_default();
                        e.stop_propagation();
                        super::words::toggle_words(state, face);
                    }
                }
            }
        ></textarea>
        <span class="sd-count">{move || format!("{}/{limit}", state.draft.with(|d| d.chars().count()))}</span>
    }
    .into_any()
}

/// The tooltip of something with a link.
fn goes_to(state: State, link: Link) -> String {
    state
        .deck
        .with_untracked(|d| format!("Goes to: {}", d.link_name(link)))
}

/// Everything over the slide.
pub(super) fn handles(state: State) -> impl IntoView {
    let boxes = move || {
        let Some(slide) = state.slide() else {
            return Vec::new();
        };
        let typing = state.typing.get();
        slide
            .elements
            .iter()
            .filter(|e| !matches!(e.kind, SlideKind::Block(_)))
            .map(|e| {
                let (id, own, locked) = (e.id, e.bounds(), e.locked);
                let selected = move || state.sel.with(|s| s.contains(&id));
                // The box is what is drawn; while typing, the whole room the element has.
                let place = move || {
                    let fit = state
                        .fits
                        .with(|f| f.iter().find(|b| b.0 == id).map(|b| b.1))
                        .filter(|_| state.typing.get() != Some(id))
                        .unwrap_or(own);
                    let live = state
                        .live
                        .with(|l| l.iter().find(|b| b.0 == id).map(|b| b.1));
                    let resizing = state.drag.get_value().is_some_and(|d| d.handle.is_some());
                    let [x, y, w, h] = match live {
                        Some(to) if resizing => to,
                        Some(to) => [
                            fit[0] + to[0] - own[0],
                            fit[1] + to[1] - own[1],
                            fit[2],
                            fit[3],
                        ],
                        None => fit,
                    };
                    format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%")
                };
                let goes = e.link.map(|link| goes_to(state, link)).unwrap_or_default();
                let empty = match &e.kind {
                    SlideKind::Text { text, role, .. } => {
                        (text.is_empty() && *role != TextRole::Heading).then_some("Type here")
                    }
                    SlideKind::Image { media: None } => Some("No picture"),
                    SlideKind::Slider { media } => media
                        .is_empty()
                        .then_some("Media slider: add pictures in the panel"),
                    _ => None,
                };
                let grips = move || {
                    (!locked && state.sel.with(|s| *s == [id])).then(|| {
                        [
                            (-1, -1),
                            (0, -1),
                            (1, -1),
                            (-1, 0),
                            (1, 0),
                            (-1, 1),
                            (0, 1),
                            (1, 1),
                        ]
                        .into_iter()
                        .map(|(hx, hy): (i8, i8)| {
                            let at = format!(
                                "left:{}%;top:{}%;cursor:{}",
                                50 + 50 * i32::from(hx),
                                50 + 50 * i32::from(hy),
                                resize_cursor(hx, hy)
                            );
                            view! {
                                <span
                                    class="sd-grip"
                                    style=at
                                    on:pointerdown=move |e| press(state, id, Some((hx, hy)), &e)
                                ></span>
                            }
                        })
                        .collect_view()
                    })
                };
                let typed = (typing == Some(id)).then(|| typing_box(state, e));
                view! {
                    <div
                        class="sd-box"
                        class:on=selected
                        class:lit=move || state.lit.with(|l| l.contains(&id))
                        class:locked=locked
                        style=place
                        title=goes
                        on:pointerdown=move |e| press(state, id, None, &e)
                        on:dblclick=move |_| {
                            // In a group, a double-click picks the shape or words inside.
                            if state.sel.with_untracked(|s| s.len() > 1 && s.contains(&id)) {
                                state.sel.set(vec![id]);
                            } else {
                                state.start_typing(id);
                            }
                        }
                        on:contextmenu=move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            state.finish_typing();
                            if !state.sel.with_untracked(|s| s.contains(&id)) {
                                let group = state
                                    .slide_now()
                                    .map_or_else(Vec::new, |s| s.with_groups(&[id]));
                                state.sel.set(group);
                            }
                            let (x, y) = (e.client_x().into(), e.client_y().into());
                            state.context.set(Some([x, y, y]));
                        }
                    >
                        {empty.map(|words| {
                            view! {
                                <span
                                    class="sd-empty"
                                    class:sd-hide=move || {
                                        super::rich::typing_in(state, id)
                                            && state
                                                .rich
                                                .with(|r| r.as_ref().is_some_and(|r| r.chars() > 0))
                                    }
                                >
                                    {words}
                                </span>
                            }
                        })}
                        {typed}
                        {grips}
                    </div>
                }
            })
            .collect::<Vec<_>>()
    };
    let card_goes = move |id: Uuid| {
        state
            .block_now()
            .and_then(|b| b.card(id)?.link)
            .map(|link| goes_to(state, link))
            .unwrap_or_default()
    };
    let guides = move || {
        let (across, down) = state.guides.get();
        view! {
            {across.map(|x| view! { <span class="sd-guide v" style=format!("left:{x}%")></span> })}
            {down.map(|y| view! { <span class="sd-guide h" style=format!("top:{y}%")></span> })}
        }
    };
    view! {
        <div class="sd-over">
            {cards::boxes(state, card_goes)}
            {boxes}
            {group_grips(state)}
            {cards::over(state)}
            {slider::over(state)}
            {guides}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_resizes_as_one_and_its_words_stay_centred_at_the_same_size() {
        let (shape, words) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let before = [
            (shape, [10.0, 10.0, 20.0, 10.0]),
            (words, [12.0, 13.0, 16.0, 4.0]),
        ];
        let now = scaled_together(&before, &[words], (1, 1), 20.0, 10.0);
        let by = |id| now.iter().find(|n| n.0 == id).unwrap().1;
        assert_eq!(by(shape), [10.0, 10.0, 40.0, 20.0]);
        let w = by(words);
        // The words keep their height; their middle is the shape's middle.
        assert_eq!(w[3], 4.0);
        assert!(((w[0] + w[2] / 2.0) - 30.0).abs() < 0.01);
        assert!(((w[1] + w[3] / 2.0) - 20.0).abs() < 0.01);
    }
}

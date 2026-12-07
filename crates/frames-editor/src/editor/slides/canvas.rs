//! The handles drawn over the slide: selecting, moving and resizing (with guides), and typing in
//! text where it is.

use super::{measure, State};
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
    /// Which edges a handle moves (-1, 0 or 1 across and down); `None` moves the whole.
    pub(super) handle: Option<(i8, i8)>,
    moved: bool,
    /// Letting go without a drag starts typing in this.
    types: Option<Uuid>,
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

pub(super) fn pointer_moved(state: State, e: &web_sys::PointerEvent) {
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
        let now = drag
            .before
            .iter()
            .map(|(id, b)| (*id, resized(*b, handle, dx, dy)))
            .collect();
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
    state.live.set(
        drag.before
            .iter()
            .map(|(id, [x, y, w, h])| (*id, [x + dx + sx, y + dy + sy, *w, *h]))
            .collect(),
    );
}

pub(super) fn pointer_up(state: State) {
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
            d.theme.text_ink(style.ink, &behind),
        )
    })
}

fn typing_box(state: State, e: &SlideElement) -> impl IntoView {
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
    let area = NodeRef::<html::Textarea>::new();
    Effect::new(move |_| {
        if let Some(a) = area.get() {
            request_animation_frame(move || {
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
                }
            }
        ></textarea>
        <span class="sd-count">{move || format!("{}/{limit}", state.draft.with(|d| d.chars().count()))}</span>
    }
}

/// The tooltip of something with a link.
fn goes_to(state: State, link: Link) -> String {
    state
        .deck
        .with_untracked(|d| format!("Goes to: {}", d.link_name(link)))
}

/// Everything over the slide.
pub(super) fn handles(state: State) -> impl IntoView {
    let boxes =
        move || {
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
                        SlideKind::Button { label } => label.is_empty().then_some("Button"),
                        SlideKind::Image { media: None } => Some("No picture"),
                        SlideKind::Slider { .. } => None,
                        _ => None,
                    };
                    let grips =
                        move || {
                            (!locked && state.sel.with(|s| *s == [id])).then(|| {
                        [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
                            .into_iter()
                            .map(|(hx, hy): (i8, i8)| {
                                let at = format!(
                                    "left:{}%;top:{}%",
                                    50 + 50 * i32::from(hx),
                                    50 + 50 * i32::from(hy)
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
                            class:locked=locked
                            style=place
                            title=goes
                            on:pointerdown=move |e| press(state, id, None, &e)
                            on:dblclick=move |_| state.start_typing(id)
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
                            {empty.map(|words| view! { <span class="sd-empty">{words}</span> })}
                            {typed}
                            {grips}
                        </div>
                    }
                })
                .collect::<Vec<_>>()
        };
    // The cards of a smart block, under everything else.
    let cards = move || {
        let slide = state.slide();
        state
            .cards
            .get()
            .into_iter()
            .map(|(id, [x, y, w, h])| {
                let goes = slide
                    .iter()
                    .flat_map(|s| &s.elements)
                    .find_map(|e| match &e.kind {
                        SlideKind::Block(b) => b.cards.iter().find(|c| c.id == id)?.link,
                        _ => None,
                    })
                    .map(|link| goes_to(state, link))
                    .unwrap_or_default();
                let pick = move || {
                    state.finish_typing();
                    state.sel.set(Vec::new());
                    state.card.set(Some(id));
                };
                view! {
                    <div
                        class="sd-box sd-card"
                        class:on=move || state.card.get() == Some(id)
                        style=format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%")
                        title=goes
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            pick();
                        }
                        on:contextmenu=move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            pick();
                            let (x, y) = (e.client_x().into(), e.client_y().into());
                            state.context.set(Some([x, y, y]));
                        }
                    ></div>
                }
            })
            .collect_view()
    };
    let guides = move || {
        let (across, down) = state.guides.get();
        view! {
            {across.map(|x| view! { <span class="sd-guide v" style=format!("left:{x}%")></span> })}
            {down.map(|y| view! { <span class="sd-guide h" style=format!("top:{y}%")></span> })}
        }
    };
    view! { <div class="sd-over">{cards}{boxes}{guides}</div> }
}

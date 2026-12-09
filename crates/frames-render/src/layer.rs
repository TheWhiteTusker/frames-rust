//! The free-hand layer of a screen: text, pictures, the logo and shapes placed anywhere. It sits
//! over the screen and stays put while the content under it scrolls. In the editor each item can be
//! moved and resized, with guides at the screen's edges and centre; the player only draws them.

use crate::caret::{double_press, set_press, Press};
use crate::{
    edit::{edit_ctx, EditCtx, EditText, NodePath},
    media::Turned,
    stage::css_safe,
    touch::{pin_at, spot, TouchMark, TouchPopup},
};
use frames_core::{
    number_among, touches, Align, ContentScale, FontRole, LayerItem, LayerKind, LayerShape,
    TextSize, TextStyle, Theme, TouchPin,
};
use leptos::{html, prelude::*, wasm_bindgen::JsCast, web_sys};
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use uuid::Uuid;

/// What the drawn screens share: the brand's look, the type scale and the styles of typed text.
#[derive(Clone)]
pub(crate) struct FrameLook {
    pub theme: Arc<Theme>,
    pub scale: ContentScale,
    pub styles: Arc<BTreeMap<String, TextStyle>>,
    /// Words of a card styled inside, by `{card}.{field}`.
    pub runs: Arc<BTreeMap<String, Vec<frames_core::Paragraph>>>,
}

impl FrameLook {
    pub fn new(
        theme: &Theme,
        width: u32,
        height: u32,
        styles: BTreeMap<String, TextStyle>,
    ) -> Self {
        Self {
            theme: Arc::new(theme.clone()),
            scale: ContentScale::of(width, height),
            styles: Arc::new(styles),
            runs: Arc::default(),
        }
    }

    pub fn with_runs(mut self, runs: BTreeMap<String, Vec<frames_core::Paragraph>>) -> Self {
        self.runs = Arc::new(runs);
        self
    }
}

/// The CSS that gives text the size, weight and slant it was given.
pub(crate) fn text_css(style: TextStyle) -> String {
    let mut css = String::new();
    if let Some(px) = style.px {
        // In the frame's own pixels, the same on every frame.
        css.push_str(&format!("font-size:{px}px;"));
    } else if style.size != TextSize::M {
        css.push_str(&format!("font-size:{}em;", style.size.factor()));
    }
    if style.underline {
        css.push_str("text-decoration:underline;");
    }
    if let Some(bold) = style.bold {
        css.push_str(if bold {
            "font-weight:700;"
        } else {
            "font-weight:400;"
        });
    }
    if style.italic {
        css.push_str("font-style:italic;");
    }
    css.push_str(font_css(style.font));
    if let Some(em) = style.spacing.em() {
        css.push_str(&format!("letter-spacing:{em}em;"));
    }
    if let Some(align) = style.align {
        css.push_str(&format!("display:block;text-align:{};", align_css(align)));
    }
    css
}

fn font_css(font: FontRole) -> &'static str {
    match font {
        FontRole::Auto => "",
        FontRole::Heading => "font-family:var(--font-heading);",
        FontRole::Body => "font-family:var(--font-body);",
    }
}

fn align_css(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}

/// The size, face, weight and slant of free-hand text in a style.
pub(crate) fn layer_css(style: TextStyle, scale: &ContentScale) -> String {
    let (size, family) = match style.size {
        TextSize::S => (scale.card_text, "var(--font-body)"),
        TextSize::M => (scale.subheading, "var(--font-body)"),
        TextSize::L => (scale.heading, "var(--font-heading)"),
    };
    let bold = style.bold.unwrap_or(style.size == TextSize::L);
    let spacing = style
        .spacing
        .em()
        .map_or_else(String::new, |em| format!("letter-spacing:{em}em;"));
    let size = style.px.map_or(size, f64::from);
    let under = if style.underline {
        "text-decoration:underline;"
    } else {
        ""
    };
    format!(
        "font-size:{size:.1}px;font-family:{family};font-weight:{};font-style:{};{}{spacing}{under}",
        if bold { 700 } else { 400 },
        if style.italic { "italic" } else { "normal" },
        font_css(style.font),
    )
}

/// The colour behind a free-hand item, for choosing one that can be read on it.
pub fn layer_behind(items: &[LayerItem], id: Uuid, theme: &Theme) -> String {
    items.iter().position(|i| i.id == id).map_or_else(
        || theme.background.clone(),
        |at| behind(items, at, theme, &theme.background),
    )
}

/// A rectangle as `[x, y, w, h]`, in percent of the screen.
pub type Box4 = [f32; 4];

/// How close, in percent of the screen, an edge or centre has to be to snap to a guide.
const SNAP: f32 = 1.0;
const GUIDES: [f32; 3] = [0.0, 50.0, 100.0];
const SMALLEST: f32 = 2.0;

/// The smallest shift that puts one of `points` on a guide, with that guide.
fn pull(points: &[f32]) -> Option<(f32, f32)> {
    points
        .iter()
        .flat_map(|p| GUIDES.iter().map(move |g| (g - p, *g)))
        .filter(|(by, _)| by.abs() <= SNAP)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// Move a box by (dx, dy): kept on the screen, and snapped by its edges and centre. Also returns the
/// guides it snapped to (upright, then level).
pub(crate) fn moved(at: Box4, dx: f32, dy: f32) -> (Box4, Option<f32>, Option<f32>) {
    let [x, y, w, h] = at;
    let along = |from: f32, size: f32, by: f32| {
        let start = (from + by).clamp(0.0, 100.0 - size);
        match pull(&[start, start + size / 2.0, start + size]) {
            Some((shift, guide)) => (start + shift, Some(guide)),
            None => (start, None),
        }
    };
    let (x, gx) = along(x, w, dx);
    let (y, gy) = along(y, h, dy);
    ([x, y, w, h], gx, gy)
}

/// Drag one corner of a box (`left` and `top` say which) by (dx, dy).
pub(crate) fn resized(
    at: Box4,
    left: bool,
    top: bool,
    dx: f32,
    dy: f32,
) -> (Box4, Option<f32>, Option<f32>) {
    let [x, y, w, h] = at;
    let side = |start: f32, size: f32, near: bool, by: f32| {
        let (fixed, moving) = if near {
            (start + size, start + by)
        } else {
            (start, start + size + by)
        };
        let (moving, guide) = match pull(&[moving]) {
            Some((shift, g)) => (moving + shift, Some(g)),
            None => (moving, None),
        };
        let moving = if near {
            moving.clamp(0.0, fixed - SMALLEST)
        } else {
            moving.clamp(fixed + SMALLEST, 100.0)
        };
        (fixed.min(moving), (fixed - moving).abs(), guide)
    };
    let (x, w, gx) = side(x, w, left, dx);
    let (y, h, gy) = side(y, h, top, dy);
    ([x, y, w, h], gx, gy)
}

/// The colour behind an item: the topmost filled shape under its middle, else the screen's own.
fn behind(items: &[LayerItem], index: usize, theme: &Theme, screen: &str) -> String {
    let it = &items[index];
    let (cx, cy) = (it.x + it.w / 2.0, it.y + it.h / 2.0);
    items[..index]
        .iter()
        .rev()
        .find_map(|u| {
            let LayerKind::Shape { shape, ink } = &u.kind else {
                return None;
            };
            let over = *shape != LayerShape::Line
                && (u.x..=u.x + u.w).contains(&cx)
                && (u.y..=u.y + u.h).contains(&cy);
            over.then(|| theme.ink(*ink).unwrap_or(&theme.accent).to_string())
        })
        .unwrap_or_else(|| screen.to_string())
}

fn content(
    item: &LayerItem,
    colour_behind: &str,
    look: &FrameLook,
    width: u32,
    height: u32,
    edit: Option<EditCtx>,
) -> AnyView {
    let theme = &look.theme;
    match &item.kind {
        LayerKind::Text {
            text,
            style,
            align,
            ink,
        } => {
            let align = align_css(*align);
            let css = format!(
                "{}text-align:{align};color:{}",
                layer_css(*style, &look.scale),
                css_safe(&theme.text_ink(*ink, colour_behind)),
            );
            let id = item.id;
            let words = match edit {
                None => view! { <div class="ly-words">{text.clone()}</div> }.into_any(),
                Some(_) => view! {
                    <EditText
                        path=NodePath::Layer(id)
                        value=text.clone()
                        placeholder="Type here"
                        class="ly-words"
                    />
                }
                .into_any(),
            };
            view! { <div class="ly-text" style=css>{words}</div> }.into_any()
        }
        LayerKind::Image { media } => match media {
            Some(id) => view! { <Turned id=*id rotate=item.rotate class="ly-img" /> }.into_any(),
            None => edit
                .map(|_| view! { <div class="ly-empty">"Choose a picture"</div> })
                .into_any(),
        },
        // Drawn by the layer itself: it is placed by its middle and opens a popup.
        LayerKind::Touch(_) => ().into_any(),
        LayerKind::Logo => match theme.logo {
            Some(id) => view! { <Turned id rotate=item.rotate class="ly-img" /> }.into_any(),
            None => edit
                .map(|_| view! { <div class="ly-empty">"This brand has no logo"</div> })
                .into_any(),
        },
        LayerKind::Shape { shape, ink } => {
            let fill = if item.no_fill {
                "transparent".to_string()
            } else {
                css_safe(theme.ink(*ink).unwrap_or(&theme.accent))
            };
            let unit = look.scale.unit;
            let border = match item.border {
                0 => String::new(),
                n => format!(
                    ";border:{:.1}px solid {}",
                    f64::from(3u32 << (n.min(3) - 1)) * unit,
                    css_safe(theme.ink(item.border_ink).unwrap_or(&theme.accent)),
                ),
            };
            let radius = item.radius.map_or_else(
                || "var(--radius)".to_string(),
                |r| format!("{:.1}px", f64::from(r) * unit),
            );
            match shape {
                LayerShape::Rect => view! {
                    <div class="ly-shape" style=format!("background:{fill};border-radius:{radius}{border}")></div>
                }
                .into_any(),
                LayerShape::Circle => view! {
                    <div class="ly-shape" style=format!("background:{fill};border-radius:50%{border}")></div>
                }
                .into_any(),
                LayerShape::Line => {
                    let thick = [6.0, 3.0, 12.0][usize::from(item.weight.min(2))] * look.scale.unit;
                    // Taller than wide on the screen: an upright line.
                    let upright = f64::from(item.h) * f64::from(height)
                        > f64::from(item.w) * f64::from(width);
                    let along = if upright { "180deg" } else { "90deg" };
                    let paint = if item.dashed {
                        format!(
                            "repeating-linear-gradient({along},{fill} 0 {:.1}px,transparent {:.1}px {:.1}px)",
                            thick * 3.0, thick * 3.0, thick * 5.0,
                        )
                    } else {
                        fill.clone()
                    };
                    let size = if upright {
                        format!("width:{thick:.1}px")
                    } else {
                        format!("height:{thick:.1}px")
                    };
                    let head = |start: bool| {
                        let points = match (upright, start) {
                            (false, true) => "0 50%,100% 0,100% 100%",
                            (false, false) => "100% 50%,0 0,0 100%",
                            (true, true) => "50% 0,100% 100%,0 100%",
                            (true, false) => "50% 100%,0 0,100% 0",
                        };
                        let side = thick * 4.0;
                        let wanted = item.arrows & if start { 1 } else { 2 } != 0;
                        wanted.then(|| view! {
                            <span style=format!("flex:0 0 {side:.1}px;width:{side:.1}px;height:{side:.1}px;background:{fill};clip-path:polygon({points})")></span>
                        })
                    };
                    view! {
                        <div class="ly-line" class:ly-upright=upright>
                            {head(true)}
                            <div style=format!("flex:1;align-self:center;{size};background:{paint};border-radius:{thick:.1}px")></div>
                            {head(false)}
                        </div>
                    }
                    .into_any()
                }
            }
        }
    }
}

/// The video a touchpoint sits on, if it is playing.
fn playing_under(e: &web_sys::MouseEvent, pin: Option<&str>) -> Option<web_sys::HtmlMediaElement> {
    let stage = e
        .current_target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest(".stage")
        .ok()??;
    stage
        .query_selector(&format!("[data-pin=\"{}\"] video", pin?))
        .ok()??
        .dyn_into::<web_sys::HtmlMediaElement>()
        .ok()
        .filter(|v| !v.paused() && !v.ended())
}

/// A drag in progress.
#[derive(Clone, Copy)]
struct Drag {
    id: Uuid,
    from: (i32, i32),
    start: Box4,
    /// `None` moves the item; otherwise the corner being dragged (left, top).
    corner: Option<(bool, bool)>,
    moved: bool,
    was_selected: bool,
}

/// The items of one screen. `screen` is the colour the screen has behind them.
#[component]
pub(crate) fn Layer(
    items: Vec<LayerItem>,
    #[prop(into)] screen: String,
    width: u32,
    height: u32,
) -> impl IntoView {
    let edit = edit_ctx();
    let Some(look) = use_context::<FrameLook>() else {
        return ().into_any();
    };
    if items.is_empty() {
        return ().into_any();
    }
    let area = NodeRef::<html::Div>::new();
    let drag = RwSignal::new(None::<Drag>);
    // Where the dragged item is now; the content only changes when it is let go.
    let live = RwSignal::new(None::<(Uuid, Box4)>);
    let guides = RwSignal::new((None::<f32>, None::<f32>));
    // The touchpoint whose popup is open: one at a time.
    let open = RwSignal::new(None::<Uuid>);
    // The video a popup paused, to go on when it closes.
    let waiting = StoredValue::new(None::<send_wrapper::SendWrapper<web_sys::HtmlMediaElement>>);
    Effect::new(move |_| {
        if open.get().is_none() {
            if let Some(video) = waiting.try_update_value(Option::take).flatten() {
                let _ = video.play();
            }
        }
    });
    // Where pinned touchpoints are now; `None` while their element is not on the screen.
    let spots = RwSignal::new(BTreeMap::<Uuid, Option<(f32, f32, f32)>>::new());
    let pinned: Vec<(Uuid, TouchPin)> = items
        .iter()
        .filter_map(|i| match &i.kind {
            LayerKind::Touch(t) => t.pin.clone().map(|p| (i.id, p)),
            _ => None,
        })
        .collect();
    let touch_ids = StoredValue::new(
        items
            .iter()
            .filter(|i| matches!(i.kind, LayerKind::Touch(_)))
            .map(|i| i.id)
            .collect::<Vec<_>>(),
    );
    // What a touchpoint is on can move at any time (a track, a turning card), so it is followed.
    if cfg!(target_arch = "wasm32") && !pinned.is_empty() {
        let follow_pins = move || {
            let Some(el) = area.try_get_untracked().flatten() else {
                return;
            };
            let now: BTreeMap<_, _> = pinned
                .iter()
                .filter_map(|(id, pin)| {
                    let found = spot(&el, pin);
                    // A free item that was deleted leaves its touchpoint where it was.
                    (found.is_some() || !pin.to.starts_with("layer:")).then_some((*id, found))
                })
                .collect();
            if spots.try_with_untracked(|s| *s != now) == Some(true) {
                spots.set(now);
            }
        };
        // Once as soon as it is drawn, so a redraw does not show them out of place.
        let first = follow_pins.clone();
        Effect::new(move |_| {
            if area.get().is_some() {
                let first = first.clone();
                request_animation_frame(first);
            }
        });
        if let Ok(handle) = set_interval_with_handle(follow_pins, Duration::from_millis(33)) {
            on_cleanup(move || handle.clear());
        }
    }

    // Locked items can be picked, but not dragged or resized.
    let locked = StoredValue::new(
        items
            .iter()
            .filter(|i| i.locked)
            .map(|i| i.id)
            .collect::<Vec<_>>(),
    );
    let begin =
        move |e: &web_sys::PointerEvent, id: Uuid, at: Box4, corner: Option<(bool, bool)>| {
            let Some(ctx) = edit else { return };
            if e.button() != 0 {
                return;
            }
            e.stop_propagation();
            // Typing in this item: the pointer is placing the caret, not moving the box.
            if ctx.editing.get_untracked() == Some(NodePath::Layer(id)) {
                return;
            }
            e.prevent_default();
            // The drag stays with this item however far the pointer gets from it.
            if let Some(target) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = target.set_pointer_capture(e.pointer_id());
            }
            let was_selected = ctx.layer.get_untracked() == Some(id);
            ctx.on_layer_select.run(Some(id));
            drag.set(Some(Drag {
                id,
                from: (e.client_x(), e.client_y()),
                start: at,
                corner,
                moved: false,
                was_selected,
            }));
        };
    let follow = move |e: web_sys::PointerEvent| {
        let Some(mut d) = drag.get_untracked() else {
            return;
        };
        if locked.with_value(|l| l.contains(&d.id)) {
            return;
        }
        let (px, py) = (e.client_x() - d.from.0, e.client_y() - d.from.1);
        if !d.moved && px.abs() < 4 && py.abs() < 4 {
            return;
        }
        let Some(el) = area.get_untracked() else {
            return;
        };
        if !d.moved {
            d.moved = true;
            drag.set(Some(d));
        }
        let rect = el.get_bounding_client_rect();
        let dx = (f64::from(px) / rect.width().max(1.0) * 100.0) as f32;
        let dy = (f64::from(py) / rect.height().max(1.0) * 100.0) as f32;
        let (to, gx, gy) = match d.corner {
            None => moved(d.start, dx, dy),
            Some((left, top)) => resized(d.start, left, top, dx, dy),
        };
        live.set(Some((d.id, to)));
        guides.set((gx, gy));
    };
    let finish = move |e: web_sys::PointerEvent| {
        let Some(d) = drag.get_untracked() else {
            return;
        };
        drag.set(None);
        guides.set((None, None));
        let Some(ctx) = edit else { return };
        if d.moved {
            if let Some((id, to)) = live.get_untracked() {
                if touch_ids.with_value(|t| t.contains(&id)) {
                    let pin = area
                        .get_untracked()
                        .and_then(|el| pin_at(&el, to[0], to[1], id));
                    ctx.on_touch_moved.run((id, to, pin));
                } else {
                    ctx.on_layer_rect.run((id, to));
                }
            }
        } else if d.corner.is_none() {
            let word = double_press(d.id.as_u128());
            if d.was_selected {
                // A second click on selected text types in it, from where it was clicked.
                if ctx.editing.get_untracked() != Some(NodePath::Layer(d.id)) {
                    set_press(Some(Press {
                        x: e.client_x().into(),
                        y: e.client_y().into(),
                        word,
                    }));
                }
                ctx.on_layer_type.run(d.id);
            }
        }
    };

    let views = items
        .iter()
        .enumerate()
        // A touchpoint with nothing to open yet is left off screens.
        .filter(|(_, item)| {
            edit.is_some() || !matches!(&item.kind, LayerKind::Touch(t) if t.is_empty())
        })
        .map(|(i, item)| {
            let id = item.id;
            let at = [item.x, item.y, item.w, item.h];
            let under = behind(&items, i, &look.theme, &screen);
            let touch = match &item.kind {
                LayerKind::Touch(t) => Some(t.as_ref().clone()),
                _ => None,
            };
            let is_touch = touch.is_some();
            let inner = match touch {
                None => content(item, &under, &look, width, height, edit),
                Some(t) => {
                    let number = number_among(touches(&items), &t);
                    let name = if t.label.trim().is_empty() {
                        "Open touchpoint".to_string()
                    } else {
                        t.label.clone()
                    };
                    let pinned = t.pin.as_ref().map(|p| p.to.clone()).filter(|p| p.starts_with("pic:"));
                    let mark = view! {
                        <TouchMark touch=t number theme=look.theme.as_ref().clone() unit=look.scale.unit />
                    };
                    match edit {
                        Some(_) => mark.into_any(),
                        None => view! {
                            <button type="button" class="tp-btn" aria-label=name
                                on:click=move |e| {
                                    e.stop_propagation();
                                    if let Some(video) = playing_under(&e, pinned.as_deref()) {
                                        let _ = video.pause();
                                        waiting.set_value(Some(send_wrapper::SendWrapper::new(video)));
                                    }
                                    open.set(Some(id));
                                }>
                                {mark}
                            </button>
                        }
                        .into_any(),
                    }
                }
            };
            // Only the content fades: the outline and corners stay clear.
            let inner = match item.transparency.min(90) {
                0 => inner,
                t => view! {
                    <div class="ly-fade" style=format!("opacity:{:.2}", 1.0 - f32::from(t) / 100.0)>
                        {inner}
                    </div>
                }
                .into_any(),
            };
            let place = move || {
                let dragged = live.get().filter(|(l, _)| *l == id).map(|(_, b)| b);
                if !is_touch {
                    let [x, y, w, h] = dragged.unwrap_or(at);
                    return format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%");
                }
                let (x, y, k) = match (dragged, spots.with(|s| s.get(&id).copied())) {
                    (Some(b), _) => (b[0], b[1], 1.0),
                    (None, Some(Some(found))) => found,
                    (None, Some(None)) => return "display:none".to_string(),
                    (None, None) => (at[0], at[1], 1.0),
                };
                format!("left:{x}%;top:{y}%;transform:translate(-50%,-50%) scale({k:.3})")
            };
            // Where it is now, so a second drag before a redraw starts from the right place.
            let now = move || {
                let followed = spots.with_untracked(|s| s.get(&id).copied().flatten());
                live.get_untracked()
                    .filter(|(l, _)| *l == id)
                    .map(|(_, b)| b)
                    .or_else(|| followed.map(|(x, y, _)| [x, y, 0.0, 0.0]))
                    .unwrap_or(at)
            };
            let selected = move || edit.is_some_and(|c| c.layer.get() == Some(id));
            let handles = edit.filter(|_| !is_touch && !item.locked).map(|_| {
                move || {
                    selected().then(|| {
                        [
                            ("ly-nw", true, true),
                            ("ly-ne", false, true),
                            ("ly-sw", true, false),
                            ("ly-se", false, false),
                        ]
                        .into_iter()
                        .map(|(class, left, top)| {
                            view! {
                                <span
                                    class=format!("ly-handle {class}")
                                    on:pointerdown=move |e| begin(&e, id, now(), Some((left, top)))
                                ></span>
                            }
                        })
                        .collect_view()
                    })
                }
            });
            view! {
                <div
                    class="ly-item"
                    class:ly-touch=is_touch
                    // So the editor can draw its own over it.
                    data-touch=is_touch.then(|| id.to_string())
                    data-pin=(!is_touch).then(|| format!("layer:{id}"))
                    class:ly-editable=edit.is_some()
                    class:ly-selected=selected
                    data-layer=edit.map(|_| id.to_string())
                    title=edit.map(|_| "Arrow keys move it (Shift: further) · Ctrl+] to front · Ctrl+[ to back · Del delete · Esc deselect")
                    style=place
                    on:pointerdown=move |e| begin(&e, id, now(), None)
                    on:click=move |e| {
                        if edit.is_some() {
                            e.stop_propagation();
                        }
                    }
                >
                    {inner}
                    {handles}
                </div>
            }
        })
        .collect_view();

    let lines = edit.map(|_| {
        move || {
            let (x, y) = guides.get();
            view! {
                {x.map(|x| view! { <span class="ly-guide ly-guide-x" style=format!("left:{x}%")></span> })}
                {y.map(|y| view! { <span class="ly-guide ly-guide-y" style=format!("top:{y}%")></span> })}
            }
        }
    });

    let popup = {
        let items = items.clone();
        let look = look.clone();
        move || {
            let item = items.iter().find(|i| Some(i.id) == open.get())?;
            let LayerKind::Touch(t) = &item.kind else {
                return None;
            };
            Some(view! {
                <TouchPopup touch=t.as_ref().clone() theme=look.theme.as_ref().clone() unit=look.scale.unit
                    tall={height > width}
                    on_close=Callback::new(move |()| open.set(None)) />
            })
        }
    };

    view! {
        <div class="ly" node_ref=area on:pointermove=follow on:pointerup=finish on:pointercancel=finish>
            {views}
            {lines}
            {popup}
        </div>
    }
    .into_any()
}

pub const CSS: &str = r#"
.ly{position:absolute;inset:0;z-index:6;pointer-events:none}
.ly-item{position:absolute}
.ly-editable{pointer-events:auto;cursor:move;touch-action:none}
.ly-editable:hover{outline:3px solid color-mix(in srgb,var(--accent) 55%,transparent)}
.ly-selected,.ly-selected:hover{outline:4px solid var(--accent)}
.ly-text{width:100%;height:100%;overflow:hidden;line-height:1.25;white-space:pre-wrap;overflow-wrap:break-word}
.ly-words{width:100%;min-height:1em}
.ly-img{width:100%;height:100%;object-fit:contain;display:block;pointer-events:none}
.ly-empty{width:100%;height:100%;display:flex;align-items:center;justify-content:center;text-align:center;
  border:3px dashed var(--muted);color:inherit;font-size:var(--fs-text)}
.ly-shape{width:100%;height:100%}
.ly-line{width:100%;height:100%;display:flex;align-items:center;justify-content:center}
.ly-upright{flex-direction:column}
.ly-handle{position:absolute;width:24px;height:24px;border-radius:50%;background:#fff;border:4px solid var(--accent);z-index:2}
.ly-nw{left:-12px;top:-12px;cursor:nwse-resize}
.ly-ne{right:-12px;top:-12px;cursor:nesw-resize}
.ly-sw{left:-12px;bottom:-12px;cursor:nesw-resize}
.ly-se{right:-12px;bottom:-12px;cursor:nwse-resize}
/* In the editor the items take the pointer before anything underneath; elsewhere it passes through. */
.ly:has(.ly-editable){z-index:300}
.ly-fade{width:100%;height:100%}
/* Touchpoints sit over everything, and are pressed wherever the layer itself is passed through. */
.ly:has(.ly-touch){z-index:300}
.ly-touch{pointer-events:auto;border-radius:50%}
.stage .tp-btn{display:flex;padding:0;border:0;background:none;min-width:0;min-height:0;cursor:pointer;border-radius:50%}
.ly-guide{position:absolute;background:var(--accent);pointer-events:none}
.ly-guide-x{top:0;bottom:0;width:3px;margin-left:-1.5px}
.ly-guide-y{left:0;right:0;height:3px;margin-top:-1.5px}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::Ink;

    #[test]
    fn a_dragged_box_snaps_to_the_edges_and_centre_and_stays_on_the_screen() {
        // Its centre comes near the middle of the screen.
        let (to, gx, gy) = moved([10.0, 10.0, 20.0, 20.0], 30.5, 0.0);
        assert_eq!((to[0], gx, gy), (40.0, Some(50.0), None));
        // Pushed past an edge, it stops there.
        let (to, gx, _) = moved([10.0, 10.0, 20.0, 20.0], -40.0, 0.0);
        assert_eq!((to[0], gx), (0.0, Some(0.0)));
        let (to, _, _) = moved([10.0, 10.0, 20.0, 20.0], 0.0, 200.0);
        assert_eq!(to[1], 80.0);
    }

    #[test]
    fn a_corner_resizes_from_the_opposite_one() {
        let (to, ..) = resized([10.0, 10.0, 20.0, 20.0], false, false, 10.0, 5.0);
        assert_eq!(to, [10.0, 10.0, 30.0, 25.0]);
        let (to, gx, _) = resized([10.0, 10.0, 20.0, 20.0], true, true, -9.5, 0.0);
        assert_eq!((to, gx), ([0.0, 10.0, 30.0, 20.0], Some(0.0)));
        // It never turns inside out.
        let (to, ..) = resized([10.0, 10.0, 20.0, 20.0], false, false, -60.0, -60.0);
        assert_eq!((to[2], to[3]), (SMALLEST, SMALLEST));
    }

    #[test]
    fn text_over_a_shape_takes_its_colour_into_account() {
        let theme = Theme::default();
        let at = |kind| {
            let mut i = LayerItem::new(kind);
            (i.x, i.y, i.w, i.h) = (10.0, 10.0, 20.0, 20.0);
            i
        };
        let items = vec![
            at(LayerKind::Shape {
                shape: LayerShape::Rect,
                ink: Ink::Surface,
            }),
            at(LayerKind::Logo),
        ];
        assert_eq!(behind(&items, 1, &theme, "#000000"), theme.surface);
        assert_eq!(behind(&items, 0, &theme, "#000000"), "#000000");
    }

    #[test]
    fn only_changed_text_gets_css() {
        assert_eq!(text_css(TextStyle::default()), "");
        let style = TextStyle {
            size: TextSize::L,
            bold: Some(false),
            italic: true,
            ..TextStyle::default()
        };
        assert_eq!(
            text_css(style),
            "font-size:1.25em;font-weight:400;font-style:italic;"
        );
    }
}

//! Drawing Design frames: pages of text, pictures, video and shapes. The thumbnail, the editor
//! canvas and the player all draw elements with the same functions.

use crate::touch::{TouchMark, TouchPopup};
use crate::MarkerIcon;
use crate::{
    media::{media_url, MediaKinds},
    stage::{css_safe, theme_vars, Stage},
};
use frames_core::{contrast_ratio, contrast_text, number_among, Borders, Cell, Table, Touch};
use frames_core::{
    Align, DesignFrame, Element, ElementKind, Interaction, Motion, Page, ShapeKind, Theme,
    Transition,
};
use leptos::{
    html,
    prelude::*,
    wasm_bindgen::{closure::Closure, JsCast},
};
use send_wrapper::SendWrapper;
use std::time::Duration;
use uuid::Uuid;

pub const CSS: &str = r#"
.dz-page{position:absolute;inset:0;overflow:hidden;background:var(--bg);color:var(--on-bg)}
.dz-bg{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.dz-bg-back{position:absolute;inset:0;overflow:hidden}
.dz-bg-back>*{width:100%;height:100%;object-fit:cover;display:block;transform:scale(1.2);
  filter:blur(48px) brightness(.8)}
.dz-el{position:absolute;box-sizing:border-box}
.dz-layers,.dz-layer{position:absolute;inset:0;overflow:hidden}
.dz-layer-fade{animation:dz-fade .6s ease both}
.dz-layer-slide{animation:dz-from-right .6s ease both}
.dz-in{width:100%;height:100%;animation-duration:.7s;animation-timing-function:ease-out;animation-fill-mode:both}
.dz-in-fade{animation-name:dz-fade}
.dz-in-slide{animation-name:dz-rise}
.dz-in-zoom{animation-name:dz-grow}
.dz-layer-fade .dz-in,.dz-layer-slide .dz-in{animation-delay:.5s}
@keyframes dz-fade{from{opacity:0}}
@keyframes dz-from-right{from{transform:translateX(100%)}}
@keyframes dz-rise{from{opacity:0;transform:translateY(60px)}}
@keyframes dz-grow{from{opacity:0;transform:scale(.7)}}
.dz-fill{width:100%;height:100%;box-sizing:border-box;display:block;overflow:hidden}
.dz-text{white-space:pre-wrap;overflow-wrap:anywhere;font-family:var(--font-body)}
.dz-text.dz-heading{font-family:var(--font-heading)}
.dz-media{width:100%;height:100%;display:block}
.dz-table{width:100%;height:100%;box-sizing:border-box;display:grid;font-family:var(--font-body)}
.dz-cell{min-width:0;min-height:0;box-sizing:border-box;overflow:hidden;display:flex;flex-direction:column;justify-content:center;padding:0 .5em;white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.2}
.dz-icon,.dz-icon svg{width:100%;height:100%;display:block}
.dz-line{width:100%;height:100%;display:flex;align-items:center}
.dz-frame-empty{width:100%;height:100%;box-sizing:border-box;display:flex;align-items:center;justify-content:center;
  text-align:center;border:4px dashed var(--muted);background:var(--card);color:var(--on-card);font-size:28px}
.dz-nav{position:absolute;inset:0;pointer-events:none;transition:opacity .4s}
.dz-nav.dz-away{opacity:0}
.stage .dz-arrow{position:absolute;width:56px;height:56px;padding:0 0 6px;border-radius:50%;
  border:2px solid rgba(255,255,255,.7);background:rgba(0,0,0,.45);color:#fff;font-size:34px;line-height:1;pointer-events:auto}
.dz-arrow.dz-prev{left:16px}
.dz-arrow.dz-next{right:16px}
.dz-dots{position:absolute;left:50%;transform:translateX(-50%);display:flex;gap:10px;padding:8px 14px;
  border-radius:999px;background:rgba(0,0,0,.45);pointer-events:auto}
.stage .dz-dot{width:12px;height:12px;border-radius:50%;border:0;padding:0;background:#fff;opacity:.45}
.stage .dz-dot.on{opacity:1}
.dz-nav.dz-away>*{pointer-events:none}
"#;

/// Where an element sits. Text is at least its box tall and grows with its words.
pub fn design_box_style(e: &Element) -> String {
    let tall = match e.kind {
        ElementKind::Text { .. } => "min-height",
        _ => "height",
    };
    format!(
        "left:{}%;top:{}%;width:{}%;{tall}:{}%;transform:rotate({}deg);opacity:{}",
        e.x, e.y, e.w, e.h, e.rotation, e.opacity
    )
}

/// The look of a text element's words. `behind` is the colour under them, `None` over a picture.
pub fn design_text_style(e: &Element, theme: &Theme, behind: Option<&str>) -> String {
    let ElementKind::Text {
        size,
        bold,
        align,
        font,
        italic,
        line_spacing,
        letter_spacing,
        ..
    } = &e.kind
    else {
        return String::new();
    };
    let align = match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    };
    let font = font
        .as_deref()
        .map(|f| {
            format!(
                "font-family:'{}',system-ui,sans-serif;",
                frames_core::nearest_font(f)
            )
        })
        .unwrap_or_default();
    format!(
        "font-size:{size}px;font-weight:{};font-style:{};line-height:{line_spacing};\
         text-align:{align};letter-spacing:{letter_spacing}px;color:{};{font}",
        if *bold { "700" } else { "400" },
        if *italic { "italic" } else { "normal" },
        css_safe(&e.text_colour(theme, behind)),
    )
}

fn shape_view(e: &Element, theme: &Theme) -> AnyView {
    let ElementKind::Shape {
        shape,
        radius,
        weight,
        border_ink,
        border_color,
        ..
    } = &e.kind
    else {
        return ().into_any();
    };
    let fill = e.fill_colour(theme).map(|c| css_safe(&c));
    match shape {
        ShapeKind::Rect | ShapeKind::Ellipse => {
            let radius = match shape {
                ShapeKind::Ellipse => "50%".to_string(),
                _ => format!("{radius}px"),
            };
            let border = if *weight == 0 {
                String::new()
            } else {
                let loose = (!border_color.is_empty()).then_some(border_color.as_str());
                let colour = border_ink
                    .and_then(|i| theme.ink(i))
                    .or(loose)
                    .unwrap_or(&theme.text);
                format!("border:{weight}px solid {};", css_safe(colour))
            };
            let style = format!(
                "background:{};border-radius:{radius};{border}",
                fill.unwrap_or_else(|| "transparent".into())
            );
            view! { <div class="dz-fill" style=style></div> }.into_any()
        }
        ShapeKind::Line | ShapeKind::Arrow => {
            let fill = fill.unwrap_or_default();
            let thick = if *weight == 0 { 8 } else { *weight };
            let bar = format!("flex:1;height:{thick}px;background:{fill}");
            let head = (*shape == ShapeKind::Arrow).then(|| {
                let style = format!(
                    "width:0;height:0;border-top:{h}px solid transparent;border-bottom:{h}px solid transparent;border-left:{w}px solid {fill}",
                    h = thick * 2,
                    w = thick * 3,
                );
                view! { <div style=style></div> }
            });
            view! { <div class="dz-line"><div style=bar></div>{head}</div> }.into_any()
        }
    }
}

/// A table cell's words colour: the cell's own when it reads on the fill, else one that does.
/// A see-through or graded fill cannot be judged, so what is behind the table counts.
pub fn cell_text_colour(cell: &Cell, theme: &Theme, behind: Option<&str>) -> String {
    let fill = cell.fill_colour(theme);
    let under = match fill.as_deref() {
        Some(f) if f.len() == 7 => Some(f),
        _ => behind,
    };
    match (cell.color.as_deref(), under) {
        (Some(c), Some(b)) if contrast_ratio(c, b).is_none_or(|r| r >= 4.5) => c.to_string(),
        (Some(c), None) => c.to_string(),
        (_, Some(b)) => contrast_text(b),
        (None, None) => theme.text.clone(),
    }
}

pub(crate) fn table_view(table: &Table, theme: &Theme, behind: Option<&str>) -> AnyView {
    let tracks = |all: &[f32]| {
        let each: Vec<String> = all.iter().map(|t| format!("minmax(0,{t}fr)")).collect();
        each.join(" ")
    };
    let loose = (!table.border_color.is_empty()).then_some(table.border_color.as_str());
    let colour = table
        .border_ink
        .and_then(|i| theme.ink(i))
        .or(loose)
        .unwrap_or(&theme.text);
    let line = format!("{}px solid {}", table.border_width, css_safe(colour));
    let around = match table.borders {
        Borders::All => format!("border-top:{line};border-left:{line}"),
        Borders::Outer => format!("border:{line}"),
        Borders::None => String::new(),
    };
    let cells = table
        .shown()
        .into_iter()
        .filter_map(|(r, c)| table.cell(r, c).map(|cell| (r, c, cell)))
        .map(|(r, c, cell)| {
            let mut style = format!(
                "grid-row:{} / span {};grid-column:{} / span {};font-size:{}px;font-weight:{};\
                 text-align:{};color:{}",
                r + 1,
                cell.down,
                c + 1,
                cell.across,
                cell.size.unwrap_or(table.size),
                if cell.bold { 700 } else { 400 },
                match cell.align {
                    Align::Left => "left",
                    Align::Center => "center",
                    Align::Right => "right",
                    Align::Justify => "justify",
                },
                css_safe(&cell_text_colour(cell, theme, behind)),
            );
            if let Some(fill) = cell.fill_colour(theme) {
                style.push_str(&format!(";background:{}", css_safe(&fill)));
            }
            if let Some(font) = &cell.font {
                let font = frames_core::nearest_font(font);
                style.push_str(&format!(";font-family:'{font}',system-ui,sans-serif"));
            }
            if table.borders == Borders::All {
                style.push_str(&format!(";border-right:{line};border-bottom:{line}"));
            }
            view! { <div class="dz-cell" style=style>{cell.text.clone()}</div> }
        })
        .collect_view();
    let style = format!(
        "grid-template-columns:{};grid-template-rows:{};{around}",
        tracks(&table.cols),
        tracks(&table.rows)
    );
    view! { <div class="dz-table" style=style>{cells}</div> }.into_any()
}

/// What is inside an element's box. `behind` is the colour under it (for text); `live` lets videos
/// play; `editing` shows empty frames, which a screen leaves out.
pub fn design_content(
    e: &Element,
    theme: &Theme,
    behind: Option<&str>,
    live: bool,
    editing: bool,
) -> AnyView {
    let empty = |words: &'static str| {
        editing
            .then(|| view! { <div class="dz-frame-empty">{words}</div> })
            .into_any()
    };
    match &e.kind {
        ElementKind::Text { text, heading, .. } => view! {
            <div class="dz-text" class:dz-heading=*heading style=design_text_style(e, theme, behind)>
                {text.clone()}
            </div>
        }
        .into_any(),
        ElementKind::Image {
            media,
            radius,
            round,
            fill_frame,
        } => {
            let corner = if *round {
                "50%".to_string()
            } else {
                format!("{radius}px")
            };
            let fit = if *fill_frame { "cover" } else { "contain" };
            let style = format!("object-fit:{fit};border-radius:{corner}");
            match media {
                Some(id) => view! {
                    <img class="dz-media" src=media_url(*id) alt="" draggable="false" loading=crate::media::small_pictures().then_some("lazy") style=style />
                }
                .into_any(),
                None => empty("Drop a picture here"),
            }
        }
        ElementKind::Video { media, looped } => match media {
            Some(id) => view! {
                <video
                    class="dz-media"
                    src=media_url(*id)
                    style="object-fit:contain"
                    autoplay=live
                    loop=*looped
                    prop:muted=true
                    playsinline=""
                    preload="metadata"
                />
            }
            .into_any(),
            None => empty("Choose a video"),
        },
        ElementKind::Shape { .. } => shape_view(e, theme),
        ElementKind::Table { table } => table_view(table, theme, behind),
        ElementKind::Icon { name, ink } => {
            let colour = ink.and_then(|i| theme.ink(i)).unwrap_or(&theme.accent);
            let style = format!("color:{}", css_safe(colour));
            view! { <div class="dz-icon" style=style><MarkerIcon id=name.clone() /></div> }
                .into_any()
        }
        ElementKind::Touch(t) => {
            let (number, unit) = use_context::<PageTouches>().map_or((1, 1.0), |page| {
                (page.0.with(|all| number_among(all.iter(), t)), page.1)
            });
            view! { <TouchMark touch=t.as_ref().clone() number theme=theme.clone() unit /> }
                .into_any()
        }
        ElementKind::Logo => match theme.logo {
            Some(id) => view! {
                <img class="dz-media" src=media_url(id) alt="" draggable="false" loading=crate::media::small_pictures().then_some("lazy") style="object-fit:contain" />
            }
            .into_any(),
            None => empty("This brand has no logo"),
        },
    }
}

/// A page's background: its colour, and its picture or video over a blurred copy of itself.
pub fn design_background(page: &Page, kinds: &MediaKinds, live: bool) -> AnyView {
    let Some(id) = page.background_media else {
        return ().into_any();
    };
    let copy = move |class: &'static str| {
        if kinds.is_video(id) {
            view! {
                <video class=class src=media_url(id) autoplay=live loop=true prop:muted=true playsinline="" preload="metadata" />
            }
            .into_any()
        } else {
            view! { <img class=class src=media_url(id) alt="" draggable="false" loading=crate::media::small_pictures().then_some("lazy") /> }.into_any()
        }
    };
    view! {
        <div class="dz-bg-back" aria-hidden="true">{copy("dz-bg-copy")}</div>
        {copy("dz-bg")}
    }
    .into_any()
}

/// The style of a page: its colour, and the words colour that goes with it.
pub fn design_page_style(page: &Page, theme: &Theme) -> String {
    let colour = page.colour(theme);
    format!(
        "background:{};color:{}",
        css_safe(&colour),
        frames_core::contrast_text(&colour)
    )
}

/// The class that brings an element in, if it has an animation.
fn entrance(motion: Motion) -> Option<&'static str> {
    match motion {
        Motion::None => None,
        Motion::Fade => Some("dz-in dz-in-fade"),
        Motion::Slide => Some("dz-in dz-in-slide"),
        Motion::Zoom => Some("dz-in dz-in-zoom"),
    }
}

/// A page's touchpoints, for their numbers, and the frame's pixels per 1080 of its short side.
#[derive(Clone, Copy)]
pub struct PageTouches(pub Signal<Vec<Touch>>, pub f64);

impl PageTouches {
    pub fn of(page: &Page) -> Vec<Touch> {
        page.elements
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Touch(t) => Some(t.as_ref().clone()),
                _ => None,
            })
            .collect()
    }
}

/// The frame's pixels per 1080 of its short side, for whatever draws its pages.
#[derive(Clone, Copy)]
struct DesignUnit {
    unit: f64,
    /// Taller than wide.
    tall: bool,
}

fn unit_of(width: u32, height: u32) -> DesignUnit {
    DesignUnit {
        unit: f64::from(width.min(height)) / 1080.0,
        tall: height > width,
    }
}

/// Provided by the player: a popup is open, so the page stays.
#[derive(Clone, Copy)]
struct Held(RwSignal<bool>);

/// One page, filling the stage it is placed in. `live` lets videos play and animations run.
#[component]
pub fn DesignPage(page: Page, theme: Theme, #[prop(optional)] live: bool) -> impl IntoView {
    let kinds = use_context::<MediaKinds>().unwrap_or_default();
    let style = design_page_style(&page, &theme);
    let background = design_background(&page, &kinds, live);
    let (unit, tall) = use_context::<DesignUnit>().map_or((1.0, false), |u| (u.unit, u.tall));
    provide_context(PageTouches(Signal::stored(PageTouches::of(&page)), unit));
    // The touchpoint whose popup is open: one at a time.
    let open = RwSignal::new(None::<Uuid>);
    let held = use_context::<Held>().filter(|_| live);
    if let Some(held) = held {
        Effect::new(move |_| held.0.set(open.get().is_some()));
        on_cleanup(move || {
            held.0.try_set(false);
        });
    }
    let popup = {
        let elements = page.elements.clone();
        let theme = theme.clone();
        move || {
            let e = elements.iter().find(|e| Some(e.id) == open.get())?;
            let ElementKind::Touch(t) = &e.kind else {
                return None;
            };
            Some(view! {
                // A swipe in the popup does not turn the page.
                <div on:pointerdown=|e| e.stop_propagation() on:pointerup=|e| e.stop_propagation()>
                    <TouchPopup touch=t.as_ref().clone() theme=theme.clone() unit tall
                        on_close=Callback::new(move |()| open.set(None)) />
                </div>
            })
        }
    };
    let elements = page
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.hidden)
        // A touchpoint with nothing to open yet is left off screens.
        .filter(|(_, e)| !live || !matches!(&e.kind, ElementKind::Touch(t) if t.is_empty()))
        .map(|(i, e)| {
            let behind = page.colour_behind(i, &theme);
            let inner = design_content(e, &theme, behind.as_deref(), live, false);
            // Inside the element's box, so that its turn and transparency are left alone.
            let inner = match entrance(e.enter).filter(|_| live) {
                Some(class) => view! { <div class=class>{inner}</div> }.into_any(),
                None => inner,
            };
            let id = e.id;
            let inner = match &e.kind {
                ElementKind::Touch(t) if live => {
                    let name = if t.label.trim().is_empty() {
                        "Open touchpoint".to_string()
                    } else {
                        t.label.clone()
                    };
                    view! {
                        <button type="button" class="tp-btn" aria-label=name
                            on:pointerdown=|e| e.stop_propagation()
                            on:click=move |e| { e.stop_propagation(); open.set(Some(id)) }>
                            {inner}
                        </button>
                    }
                    .into_any()
                }
                _ => inner,
            };
            view! { <div class="dz-el" style=design_box_style(e) data-id=e.id.to_string()>{inner}</div> }
        })
        .collect_view();
    view! {
        <div class="dz-page" style=style>
            {background} {elements} {popup}
        </div>
    }
}

/// Measures the box it is placed in and scales a width x height surface to fit inside it
/// (letterboxed). Shared by thumbnails and the editor canvas.
#[component]
pub fn Letterbox(
    width: u32,
    height: u32,
    theme: Theme,
    #[prop(optional)] inert: bool,
    children: Children,
) -> impl IntoView {
    provide_context(unit_of(width, height));
    let vars = theme_vars(&theme);
    let area = NodeRef::<html::Div>::new();
    let size = RwSignal::new((0.0f64, 0.0f64));
    Effect::new(move |_| {
        let Some(el) = area.get() else { return };
        let target = el.clone();
        let measure = move || {
            size.set((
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
    let layout = move || {
        let (box_w, box_h) = size.get();
        if box_w <= 0.0 || box_h <= 0.0 {
            return "visibility:hidden".to_string();
        }
        let scale = (box_w / f64::from(width)).min(box_h / f64::from(height));
        let left = (box_w - f64::from(width) * scale) / 2.0;
        let top = (box_h - f64::from(height) * scale) / 2.0;
        format!(
            "width:{width}px;height:{height}px;left:{left}px;top:{top}px;transform:scale({scale});{vars}"
        )
    };
    view! {
        <div class="still-area" node_ref=area>
            <div
                class="stage still"
                style=layout
                inert=inert.then_some("")
                aria-hidden=inert.then_some("true")
            >
                {children()}
            </div>
        </div>
    }
}

/// A non-interactive picture of one page of a design, for gallery thumbnails.
#[component]
pub fn DesignStill(
    frame: DesignFrame,
    #[prop(optional)] page: usize,
    #[prop(optional)] kinds: MediaKinds,
) -> impl IntoView {
    provide_context(kinds);
    let DesignFrame {
        width,
        height,
        theme,
        mut pages,
        ..
    } = frame;
    let page = if pages.is_empty() {
        Page::new("")
    } else {
        let at = page.min(pages.len() - 1);
        pages.swap_remove(at)
    };
    let look = theme.clone();
    view! {
        <Letterbox width height theme inert=true>
            <DesignPage page theme=look />
        </Letterbox>
    }
}

/// An arrow's box and the gap to the edge, in the frame's pixels.
const ARROW: f32 = 56.0;
const EDGE: f32 = 16.0;
/// How long the arrows stay up with nobody touching anything.
const NAV_SECS: u64 = 3;

/// Whether anything on the page lies in this box (percentages of the page).
fn covers(page: &Page, x: (f32, f32), y: (f32, f32)) -> bool {
    page.elements
        .iter()
        .filter(|e| !e.hidden)
        .any(|e| e.x < x.1 && e.x + e.w > x.0 && e.y < y.1 && e.y + e.h > y.0)
}

/// How far down (a percentage) an arrow at the left or right edge covers nothing: as near the
/// middle as there is room, and the middle itself when the whole edge is taken.
fn arrow_top(page: &Page, left: bool, width: u32, height: u32) -> f32 {
    let w = (EDGE + ARROW) / width as f32 * 100.0;
    let h = ARROW / height as f32 * 100.0;
    let x = if left { (0.0, w) } else { (100.0 - w, 100.0) };
    let middle = 50.0 - h / 2.0;
    (0..40)
        .flat_map(|n| {
            let by = n as f32 * h / 2.0;
            [middle - by, middle + by]
        })
        .filter(|top| *top >= 0.0 && *top + h <= 100.0)
        .find(|top| !covers(page, x, (*top, *top + h)))
        .unwrap_or(middle)
}

/// Where the page dots go: along the bottom, else along the top, else nowhere.
fn dots_place(page: &Page, count: usize, width: u32, height: u32) -> Option<&'static str> {
    let w = (count as f32 * 22.0 + 20.0) / width as f32 * 100.0;
    let h = 28.0 / height as f32 * 100.0;
    let gap = EDGE / height as f32 * 100.0;
    let x = (50.0 - w / 2.0, 50.0 + w / 2.0);
    if !covers(page, x, (100.0 - gap - h, 100.0 - gap)) {
        Some("bottom:16px")
    } else if !covers(page, x, (gap, gap + h)) {
        Some("top:16px")
    } else {
        None
    }
}

/// Plays a design on a screen: pages one after another.
#[component]
pub fn DesignPlayer(frame: DesignFrame, #[prop(optional)] kinds: MediaKinds) -> impl IntoView {
    provide_context(kinds);
    let DesignFrame {
        width,
        height,
        theme,
        pages,
        interaction,
        page_secs,
        ..
    } = frame;
    provide_context(unit_of(width, height));
    let held = RwSignal::new(false);
    provide_context(Held(held));
    let seconds: Vec<u64> = pages
        .iter()
        .map(|p| u64::from(p.secs.unwrap_or(page_secs)))
        .collect();
    let pages = std::sync::Arc::new(pages);
    let count = pages.len().max(1);
    let at = RwSignal::new(0usize);
    let next = move || at.update(|a| *a = (*a + 1) % count);
    let prev = move || at.update(|a| *a = (*a + count - 1) % count);

    if interaction == Interaction::AutoPlay && count > 1 {
        // Each page has its own time, counted from when it appears, however it was reached.
        let timer = StoredValue::new(None::<TimeoutHandle>);
        let stop = move || {
            if let Some(h) = timer.try_get_value().flatten() {
                h.clear();
            }
        };
        Effect::new(move |_| {
            let secs = seconds.get(at.get()).copied().unwrap_or(8);
            stop();
            if held.get() {
                return;
            }
            timer.set_value(set_timeout_with_handle(next, Duration::from_secs(secs)).ok());
        });
        on_cleanup(stop);
    }
    let remote = interaction == Interaction::Remote;
    window_event_listener(leptos::ev::keydown, move |e| {
        // A popup takes the keys; on a remote, the arrows reach the page's touchpoints first.
        if crate::remote::touch_key(&e, remote) {
            e.prevent_default();
            return;
        }
        match e.key().as_str() {
            "ArrowRight" | "PageDown" => {
                e.prevent_default();
                next();
            }
            "ArrowLeft" | "PageUp" => {
                e.prevent_default();
                prev();
            }
            _ => {}
        }
    });

    // Swipe left or right to change page.
    let start = RwSignal::new(None::<i32>);
    let show_nav = interaction != Interaction::AutoPlay && count > 1;
    let transitions: Vec<Transition> = pages.iter().map(|p| p.transition).collect();
    // The pages on screen: the current one, over the last one while it comes in.
    let layers = RwSignal::new(vec![(0u32, 0usize)]);
    Effect::new(move |shown: Option<usize>| {
        let to = at.get();
        if shown.is_none_or(|from| from == to) {
            return to;
        }
        let animated = transitions.get(to).is_some_and(|t| *t != Transition::None);
        let mut serial = 0;
        layers.update(|l| {
            serial = l.last().map_or(0, |last| last.0.wrapping_add(1));
            // Without a transition nothing is kept; with one, only the page being left.
            let keep = usize::from(animated);
            l.drain(..l.len().saturating_sub(keep));
            l.push((serial, to));
        });
        if animated {
            set_timeout(
                move || {
                    layers.try_update(|l| {
                        if l.last().is_some_and(|last| last.0 == serial) {
                            l.drain(..l.len() - 1);
                        }
                    });
                },
                Duration::from_millis(700),
            );
        }
        to
    });
    let look = theme.clone();
    let drawn = {
        let pages = pages.clone();
        move |(_, i): (u32, usize)| {
            let page = pages.get(i).cloned().unwrap_or_else(|| Page::new(""));
            let class = match page.transition {
                Transition::None => "dz-layer",
                Transition::Fade => "dz-layer dz-layer-fade",
                Transition::Slide => "dz-layer dz-layer-slide",
            };
            view! {
                <div class=class>
                    <DesignPage page theme=look.clone() live=true />
                </div>
            }
        }
    };
    // The arrows show while someone is using the screen, and for a moment after.
    let shown = RwSignal::new(true);
    let hide = StoredValue::new(None::<TimeoutHandle>);
    let stop_hiding = move || {
        if let Some(h) = hide.try_get_value().flatten() {
            h.clear();
        }
    };
    let wake = move || {
        stop_hiding();
        shown.try_set(true);
        let later = set_timeout_with_handle(
            move || {
                shown.try_set(false);
            },
            Duration::from_secs(NAV_SECS),
        );
        hide.set_value(later.ok());
    };
    wake();
    on_cleanup(stop_hiding);
    window_event_listener(leptos::ev::keydown, move |_| wake());

    let nav = {
        let pages = pages.clone();
        move || {
            show_nav.then(|| {
                let page = pages.get(at.get()).cloned().unwrap_or_else(|| Page::new(""));
                let top = |left| {
                    format!("top:{:.2}%", arrow_top(&page, left, width, height))
                };
                let dots = dots_place(&page, count, width, height).map(|place| {
                    let list = (0..count)
                        .map(|i| {
                            view! {
                                <button
                                    class="dz-dot"
                                    class:on=move || at.get() == i
                                    aria-label=format!("Page {}", i + 1)
                                    on:click=move |_| at.set(i)
                                ></button>
                            }
                        })
                        .collect_view();
                    view! { <div class="dz-dots" style=place>{list}</div> }
                });
                view! {
                    <div class="dz-nav" class:dz-away=move || !shown.get()>
                        <button class="dz-arrow dz-prev" style=top(true) aria-label="Previous page" on:click=move |_| prev()>
                            "‹"
                        </button>
                        <button class="dz-arrow dz-next" style=top(false) aria-label="Next page" on:click=move |_| next()>
                            "›"
                        </button>
                        {dots}
                    </div>
                }
            })
        }
    };

    view! {
        <Stage width height theme>
            <style>{CSS}</style>
            <div
                class="dz-root"
                style="position:absolute;inset:0"
                on:pointerdown=move |e| {
                    wake();
                    start.set(Some(e.client_x()));
                }
                on:pointermove=move |_| wake()
                on:pointerup=move |e| {
                    if let Some(x0) = start.get_untracked() {
                        let dx = e.client_x() - x0;
                        if dx.abs() > 50 && show_nav {
                            if dx < 0 { next() } else { prev() }
                        }
                    }
                    start.set(None);
                }
            >
                <div class="dz-layers">
                    <For each=move || layers.get() key=|l| l.0 children=drawn.clone() />
                </div>
                {nav}
            </div>
        </Stage>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::Theme;

    #[test]
    fn animations_run_only_on_a_screen() {
        let mut page = Page::new("p");
        let mut e = Element::new(ElementKind::Logo);
        e.enter = Motion::Zoom;
        page.elements.push(e);
        let draw = |live: bool| {
            let page = page.clone();
            Owner::new().with(move || {
                view! { <DesignPage page theme=Theme::default() live=live /> }.to_html()
            })
        };
        assert!(draw(true).contains("dz-in-zoom"));
        assert!(!draw(false).contains("dz-in-zoom"));
    }

    #[test]
    fn page_arrows_move_out_of_the_way_of_what_is_on_the_page() {
        let mut page = Page::new("p");
        let middle = arrow_top(&page, true, 1920, 1080);
        assert!((middle - 47.4).abs() < 0.2, "{middle}");
        assert_eq!(dots_place(&page, 3, 1920, 1080), Some("bottom:16px"));
        // Something across the middle of the left edge and along the bottom.
        let mut e = Element::new(ElementKind::Logo);
        (e.x, e.y, e.w, e.h) = (0.0, 30.0, 20.0, 70.0);
        page.elements.push(e);
        let moved = arrow_top(&page, true, 1920, 1080);
        assert!(moved + 56.0 / 1080.0 * 100.0 <= 30.0, "{moved}");
        assert_eq!(arrow_top(&page, false, 1920, 1080), middle);
        page.elements[0].w = 100.0;
        assert_eq!(dots_place(&page, 3, 1920, 1080), Some("top:16px"));
    }
}

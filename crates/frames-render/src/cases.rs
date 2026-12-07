//! Case studies (a wheel of cards and what each one says) and the feedback wall.

use crate::{
    edit::{edit_ctx, style_of, styled_text, EditText, Field, NodePath, ScreenText},
    items::Item,
    layer::FrameLook,
    mapview::{MapFull, MapPicture},
    media::{media_url, MediaKinds, MediaView, PlayOnce, Turned},
    showcase::{add_button, ChevronArrow, ShowState, Showcase, CHEVRON_LEFT, CHEVRON_RIGHT},
    touch::LEFT_ALONE,
    video::SlideVideo,
    views::{on_video_controls, ShownPicture},
};
use frames_core::{
    FeedbackWall, FilterId, MapView, MediaId, MediaRef, ShowcaseLook, Theme, WallSpeed,
};
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use std::{sync::Arc, time::Duration};

/// How long an open case study is left alone before the heading comes back, in seconds.
const CASE_LEFT_ALONE: u32 = 60;

fn unit() -> f64 {
    use_context::<FrameLook>().map_or(1.0, |l| l.scale.unit)
}

fn logo_view(logo: Option<MediaId>) -> Option<AnyView> {
    logo.map(|id| {
        view! { <div class="frame-logo"><MediaView id class="frame-logo-img" /></div> }.into_any()
    })
}

// ---- Case studies -----------------------------------------------------------------------------

/// What a card on the wheel says: the title and the client.
pub(crate) fn card_words(item: &Item) -> AnyView {
    let title = item.detail.title.clone();
    let client = item.detail.case.client.clone();
    view! {
        <div class="sc-words">
            <div class="sc-title">{title}</div>
            {(!client.trim().is_empty()).then(|| view! { <div class="sc-line">{client}</div> })}
        </div>
    }
    .into_any()
}

/// The main view: the wheel at one edge, and beside it the heading, or the case study that was
/// tapped. On a tall screen the wheel is along the bottom and the rest above it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn case_main(
    items: Arc<Vec<Item>>,
    title: AnyView,
    subtitle: Option<AnyView>,
    filter: RwSignal<Option<FilterId>>,
    on_open: Callback<usize>,
    theme: Theme,
    look: ShowcaseLook,
    size: (f64, f64),
    marked: Signal<Option<usize>>,
    live: bool,
) -> AnyView {
    let (w, h) = size;
    let tall = h > w;
    let room = if tall {
        (w, h * 0.38)
    } else {
        (w * 0.45, h - 24.0)
    };
    let count = items.len();
    let logo = theme.logo;
    let edit = edit_ctx();
    let state = use_context::<ShowState>().unwrap_or_else(ShowState::new);
    provide_context(state);
    let full = RwSignal::new(None::<(MediaId, MapView)>);
    let quiet = StoredValue::new(0u32);
    if cfg!(target_arch = "wasm32") && live && edit.is_none() {
        let tick = move || {
            if state.open.get_untracked().is_none() {
                quiet.set_value(0);
                return;
            }
            quiet.update_value(|q| *q += 1);
            if quiet.get_value() >= CASE_LEFT_ALONE {
                state.open.set(None);
            }
        };
        if let Ok(timer) = set_interval_with_handle(tick, Duration::from_secs(1)) {
            on_cleanup(move || timer.clear());
        }
    }
    let close = Callback::new(move |()| match edit {
        Some(ctx) => ctx.on_detail_back.run(()),
        None => state.open.set(None),
    });
    let shown = items.clone();
    let open_case = move || {
        let item = shown.get(state.open.get()?)?.clone();
        Some(view! { <CasePanel item full on_close=close /> })
    };
    let full_map = move || {
        full.get().map(|(id, map)| {
            view! { <MapFull id map on_close=Callback::new(move |()| full.set(None)) /> }
        })
    };
    view! {
        <div class="cs" class:cs-tall=tall
            on:pointerdown=move |_| quiet.set_value(0)
            on:keydown=move |_| quiet.set_value(0)
            on:wheel=move |_| quiet.set_value(0)>
            <div class="cs-room" style=format!("width:{:.0}px;height:{:.0}px", room.0, room.1)>
                <Showcase look items filter on_open theme size=room marked live />
            </div>
            <div class="cs-right">
                <div class="cs-side" class:cs-away=move || state.open.get().is_some()>
                    <h1 class="main-title">{title}</h1>
                    {subtitle.map(|s| view! { <div class="head-sub main-sub">{s}</div> })}
                </div>
                {open_case}
            </div>
            <div class="cs-logo">{logo_view(logo)}</div>
            <div class="cs-add">{add_button(count).map(IntoAny::into_any)}</div>
            {full_map}
        </div>
    }
    .into_any()
}

/// The open case study: its title, what it says and its pictures.
#[component]
fn CasePanel(
    item: Item,
    /// The map to show over the whole screen.
    full: RwSignal<Option<(MediaId, MapView)>>,
    on_close: Callback<()>,
) -> impl IntoView {
    let title = view! {
        <EditText
            path=NodePath::ItemField(item.id, Field::Title)
            value=item.detail.title.clone()
            placeholder="Add a title"
            class="cs-title"
        />
    }
    .into_any();
    let slider = view! { <CaseSlider id=item.id media=item.detail.media.clone() full /> };
    view! {
        <div class="cs-case">
            <button type="button" class="cs-close" aria-label="Close"
                on:click=move |e| {
                    e.stop_propagation();
                    on_close.run(());
                }>
                "×"
            </button>
            <div class="cs-scroll">
                <h2>{title}</h2>
                <CaseText item />
                {slider}
            </div>
        </div>
    }
}

/// A case study's pictures, one at a time and never cropped.
#[component]
fn CaseSlider(
    id: frames_core::ItemId,
    media: Vec<MediaRef>,
    full: RwSignal<Option<(MediaId, MapView)>>,
) -> impl IntoView {
    let edit = edit_ctx();
    let count = media.len();
    if count == 0 {
        return edit
            .map(|ctx| {
                view! {
                    <button type="button" class="cs-slider-empty" data-item=id.to_string()
                        on:click=move |_| ctx.on_add_media.run(id)>
                        "Add a picture or video"
                    </button>
                }
            })
            .into_any();
    }
    let kinds = use_context::<MediaKinds>().unwrap_or_default();
    // Auto-play waits for a video, so it starts on the first one.
    let first = use_context::<PlayOnce>()
        .and_then(|_| media.iter().position(|m| kinds.is_video(m.id)))
        .unwrap_or(0);
    let at = RwSignal::new(first);
    if let Some(picked) = use_context::<ShownPicture>() {
        Effect::new(move |_| {
            if let Some(i) = picked.0.get().filter(|i| *i < count) {
                at.set(i);
            }
        });
    }
    let turn =
        move |by: isize| at.update(|a| *a = (*a as isize + by).rem_euclid(count as isize) as usize);
    let from = StoredValue::new(None::<(i32, i32)>);
    let swiped = StoredValue::new(false);
    let ids: Vec<MediaId> = media.iter().map(|m| m.id).collect();
    let slide = move || {
        let i = at.get().min(count - 1);
        let m = media[i].clone();
        let video = kinds.is_video(m.id);
        let caption = (!m.caption.is_empty())
            .then(|| view! { <p class="cs-caption">{m.caption.clone()}</p> });
        let picture = match (m.map.clone(), edit) {
            (Some(map), None) => {
                let id = m.id;
                let whole = map.clone();
                view! {
                    <button type="button" class="cs-hit map-open" aria-label="Open the map"
                        on:click=move |_| {
                            if !swiped.get_value() {
                                full.set(Some((id, whole.clone())));
                            }
                        }>
                        <MapPicture id map />
                    </button>
                }
                .into_any()
            }
            (None, None) if video => view! {
                <SlideVideo id=m.id voice_over=m.voice_over swiped rotate=m.rotate
                    covered=Signal::derive(move || full.get().is_some()) />
            }
            .into_any(),
            (None, None) => view! { <Turned id=m.id rotate=m.rotate class="cs-img" /> }.into_any(),
            (map, Some(ctx)) => {
                let hint = if map.is_some() {
                    "Edit map"
                } else {
                    "Change picture or video"
                };
                view! {
                <button type="button" class="cs-hit"
                    title=hint
                    on:click=move |_| {
                        if !swiped.get_value() {
                            ctx.on_change_media.run((id, i));
                        }
                    }>
                    {match map {
                        Some(map) => view! { <MapPicture id=m.id map /> }.into_any(),
                        None if video => view! {
                            <video class="cs-img" src=media_url(m.id) preload="metadata" muted=true />
                        }
                        .into_any(),
                        None => view! { <Turned id=m.id rotate=m.rotate class="cs-img" /> }.into_any(),
                    }}
                </button>
            }
            .into_any()
            }
        };
        view! { <div class="cs-frame">{picture}</div> {caption} }
    };
    view! {
        <div class="car-stage cs-slider"
            data-item=edit.map(|_| id.to_string())
            data-pin=move || ids.get(at.get()).map(|id| format!("pic:{id}"))
            on:pointerdown=move |e| {
                swiped.set_value(false);
                let start = (count > 1 && !on_video_controls(&e))
                    .then(|| (e.client_x(), e.client_y()));
                from.set_value(start);
            }
            on:pointerup=move |e| {
                let Some((x, y)) = from.get_value() else { return };
                from.set_value(None);
                let (dx, dy) = (e.client_x() - x, e.client_y() - y);
                if dx.abs() >= 50 && dx.abs() > dy.abs() {
                    swiped.set_value(true);
                    turn(if dx < 0 { 1 } else { -1 });
                }
            }>
            {slide}
            {(count > 1).then(|| view! {
                <ChevronArrow path=CHEVRON_LEFT class="cs-prev" label="Previous picture"
                    on_press=Callback::new(move |()| turn(-1)) />
                <ChevronArrow path=CHEVRON_RIGHT class="cs-next" label="Next picture"
                    on_press=Callback::new(move |()| turn(1)) />
            })}
        </div>
        {edit.map(|ctx| view! {
            <button type="button" class="thumb-add" aria-label="Add a picture or video"
                title="Add a picture or video" on:click=move |_| ctx.on_add_media.run(id)>
                "+"
            </button>
        })}
    }
    .into_any()
}

/// What a case study's screen says under its title. Screens leave out what is empty; the editor
/// shows where each thing goes, to be typed there.
#[component]
pub(crate) fn CaseText(item: Item) -> impl IntoView {
    let editing = edit_ctx().is_some();
    let id = item.id;
    let c = item.detail.case;
    // The words, or in the editor a box to type them in; nothing on a screen when empty.
    let text = move |field: Field, value: &str, hint: &'static str, class: &'static str| {
        let path = NodePath::ItemField(id, field);
        (editing || !value.trim().is_empty()).then(|| {
            view! { <EditText path value=value.to_string() placeholder=hint class /> }.into_any()
        })
    };
    let who =
        (editing || !c.client.trim().is_empty() || !c.location.trim().is_empty()).then(|| {
            view! {
                <div class="case-who">
                    {text(Field::Client, &c.client, "Add a client", "case-part")}
                    {text(Field::Location, &c.location, "Add a location", "case-part")}
                </div>
            }
        });
    let block = |name: &'static str, field: Field, words: &str, hint: &'static str| {
        text(field, words, hint, "case-words")
            .map(|words| view! { <div class="case-block"><h3>{name}</h3>{words}</div> })
    };
    let challenge = block(
        "Challenge",
        Field::Challenge,
        &c.challenge,
        "Add the challenge",
    );
    let approach = block("Approach", Field::Approach, &c.approach, "Add the approach");
    let solution = block("Solution", Field::Solution, &c.solution, "Add the solution");
    // The editor offers one more place, while there is room for another number.
    let places = if editing {
        (c.results.len() + 1).min(frames_core::RESULTS_MAX)
    } else {
        c.results.len()
    };
    let numbers: Vec<_> = (0..places)
        .filter_map(|i| {
            let fact = c.results.get(i).cloned().unwrap_or_default();
            if !editing && fact.value.trim().is_empty() {
                return None;
            }
            let at = i as u8;
            Some(view! {
                <div>
                    {text(Field::ResultValue(at), &fact.value, "40%", "case-value")}
                    {text(Field::ResultLabel(at), &fact.label, "Add a result", "case-label")}
                </div>
            })
        })
        .collect();
    let results =
        (!numbers.is_empty()).then(|| view! { <div class="case-results">{numbers}</div> });
    let quote = (editing || !c.quote.trim().is_empty()).then(|| {
        view! {
            <blockquote class="case-quote">
                {text(Field::Quote, &c.quote, "Add a quote", "case-said")}
                {text(Field::QuoteBy, &c.quote_by, "Who said it", "case-by")}
            </blockquote>
        }
    });
    view! {
        <div class="detail-body case-body">
            {who}
            {challenge}
            {approach}
            {solution}
            {results}
            {quote}
        </div>
    }
}

// ---- The feedback wall ------------------------------------------------------------------------

/// The cards of row `row`, by position in a list of `n`: dealt out when there are plenty, else
/// every row has them all, starting at a different one.
fn row_cards(n: usize, row: usize, rows: usize) -> Vec<usize> {
    if n == 0 {
        Vec::new()
    } else if n >= rows * 2 {
        (row..n).step_by(rows).collect()
    } else {
        (0..n).map(|i| (i + row) % n).collect()
    }
}

/// The QR code for `text`, dark on white with its quiet zone.
fn qr_code(text: &str, side: f64) -> Option<AnyView> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let n = code.width();
    let path: String = code
        .to_colors()
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == qrcode::Color::Dark)
        .map(|(i, _)| format!("M{} {}h1v1h-1z", i % n, i / n))
        .collect();
    let all = n + 8;
    Some(
        view! {
            <svg class="fb-code" width=format!("{side:.0}") height=format!("{side:.0}")
                viewBox=format!("-4 -4 {all} {all}") shape-rendering="crispEdges"
                role="img" aria-label="QR code for the feedback form">
                <rect x="-4" y="-4" width=all.to_string() height=all.to_string() fill="#ffffff" />
                <path d=path fill="#111111" />
            </svg>
        }
        .into_any(),
    )
}

/// Name, then designation and company. `typing` makes each a box to type in.
fn who(item: &Item, typing: bool) -> AnyView {
    let id = item.id;
    let said = &item.detail.said;
    let part = move |field: Field, value: &str, hint: &'static str, class: &'static str| {
        let path = NodePath::ItemField(id, field);
        if typing {
            view! { <EditText path value=value.to_string() placeholder=hint class /> }.into_any()
        } else if value.trim().is_empty() {
            ().into_any()
        } else {
            let words = styled_text(style_of(path), value.to_string());
            view! { <div class=class>{words}</div> }.into_any()
        }
    };
    view! {
        <span class="fb-who">
            {part(Field::Title, &item.detail.title, "Name", "fb-name")}
            <span class="fb-role">
                {part(Field::Designation, &said.designation, "Designation", "fb-part")}
                {part(Field::Company, &said.company, "Company", "fb-part")}
            </span>
        </span>
    }
    .into_any()
}

/// What a card says, to read or to type in.
fn said_words(item: &Item, typing: bool) -> AnyView {
    let path = NodePath::ItemField(item.id, Field::Words);
    let value = item.detail.said.words.clone();
    if typing {
        view! { <EditText path value placeholder="Add feedback" class="fb-words" /> }.into_any()
    } else {
        let words = styled_text(style_of(path), value);
        view! { <span class="fb-words">{words}</span> }.into_any()
    }
}

/// Rows of cards that roll to the left for ever, with the QR code underneath.
#[component]
pub(crate) fn Wall(
    items: Arc<Vec<Item>>,
    title: AnyView,
    subtitle: Option<AnyView>,
    logo: Option<MediaId>,
    width: u32,
    height: u32,
    on_open: Callback<usize>,
    marked: Signal<Option<usize>>,
    /// Rows move on screens and in Preview; the editor holds them still.
    animate: bool,
) -> impl IntoView {
    let edit = edit_ctx();
    let wall = use_context::<FeedbackWall>().unwrap_or_default();
    let au = unit();
    let open = RwSignal::new(None::<usize>);
    let rows = if height > width { 6 } else { 4 };
    let (card, gap) = (440.0 * au, 20.0 * au);
    let speed = match wall.speed {
        WallSpeed::Slow => 40.0,
        WallSpeed::Medium => 75.0,
    } * au;
    // A card with nothing to say yet is left off screens.
    let shown: Vec<usize> = (0..items.len())
        .filter(|&i| edit.is_some() || !items[i].detail.said.words.trim().is_empty())
        .collect();
    // The copy that was pressed, which is the one the bar sits beside; and the cards that have a
    // bar waiting on their first copy.
    let pressed = RwSignal::new(None::<(usize, usize, usize)>);
    let mut barred = std::collections::HashSet::new();
    let lanes = (0..rows)
        .map(|row| {
            let cards = row_cards(shown.len(), row, rows);
            if cards.is_empty() {
                return view! { <div class="fb-lane"></div> }.into_any();
            }
            // Enough of them to be wider than the screen, then twice over so the loop has no seam.
            let once = cards.len() as f64 * (card + gap);
            let times = (f64::from(width) / once).ceil().max(1.0) as usize;
            let own = speed * [1.0, 1.18, 0.88, 1.1, 0.94, 1.24][row % 6];
            let secs = once * times as f64 / own;
            let late = row as f64 * 140.0 * au / own;
            let strip = (0..times * 2)
                .flat_map(|copy| cards.iter().map(move |&i| (copy, i)))
                .enumerate()
                .map(|(slot, (copy, i))| {
                    let ix = shown[i];
                    let item = items[ix].clone();
                    let id = item.id;
                    let pin = (copy == 0).then(|| format!("item:{id}"));
                    let style = format!("width:{card:.0}px;margin-right:{gap:.0}px");
                    match edit {
                        None => {
                            let (words, by) = (said_words(&item, false), who(&item, false));
                            view! {
                            <button type="button" class="fb-card" style=style data-pin=pin
                                data-nostop=(copy > 0).then_some("true")
                                on:click=move |_| open.set(Some(ix))>
                                {words}
                                {by}
                            </button>
                        }
                        .into_any()
                        }
                        Some(ctx) => {
                            let first = barred.insert(ix);
                            let chosen =
                                move || ctx.selected.get().and_then(NodePath::item) == Some(id);
                            let here = move || match pressed.get() {
                                Some((at, r, s)) if at == ix => (r, s) == (row, slot),
                                _ => first,
                            };
                            let bar = move || {
                                (here() && chosen()).then(|| view! { <CardBar id below={row == 0} /> })
                            };
                            // A card is dealt out several times; one copy of it is typed in.
                            let own = item.clone();
                            let body = move || {
                                let typing = here();
                                view! { {said_words(&own, typing)} {who(&own, typing)} }
                            };
                            view! {
                                <div class="fb-card sc-edit" style=style data-pin=pin data-item=id.to_string()
                                    class:sc-selected=move || marked.get() == Some(ix) || chosen()
                                    on:click=move |e| {
                                        e.stop_propagation();
                                        pressed.set(Some((ix, row, slot)));
                                        on_open.run(ix);
                                    }>
                                    {body}
                                    {bar}
                                </div>
                            }
                            .into_any()
                        }
                    }
                })
                .collect_view();
            view! {
                <div class="fb-lane">
                    <div class="fb-row"
                        class:fb-still=move || !animate || open.get().is_some()
                        style=format!("animation-duration:{secs:.1}s;animation-delay:-{late:.1}s")>
                        {strip}
                    </div>
                </div>
            }
            .into_any()
        })
        .collect_view();
    let code = qr_code(wall.target(), 210.0 * au);
    let popup = {
        let items = items.clone();
        move || {
            let item = items.get(open.get()?)?.clone();
            Some(view! { <BigCard item on_close=Callback::new(move |()| open.set(None)) /> })
        }
    };
    let count = items.len();
    view! {
        <div class="fb" style=format!("--au:{au}px")>
            <div class="fb-head">
                <div class="head-words">
                    <h1 class="main-title">{title}</h1>
                    {subtitle.map(|s| view! { <div class="head-sub main-sub">{s}</div> })}
                </div>
                {logo_view(logo)}
            </div>
            <div class="fb-lanes">{lanes}</div>
            <div class="fb-qr">
                {code}
                <div class="fb-qr-words">
                    <EditText path=NodePath::Screen(ScreenText::QrTitle) value=wall.qr_title.clone()
                        placeholder="Add a heading" class="fb-qr-title" />
                    <EditText path=NodePath::Screen(ScreenText::QrLine) value=wall.qr_line.clone()
                        placeholder="Add a line" class="fb-qr-line" />
                </div>
            </div>
            {add_button(count).map(IntoAny::into_any)}
            {popup}
        </div>
    }
}

/// Duplicate, Delete and the rest, beside the selected card in the editor.
#[component]
fn CardBar(id: frames_core::ItemId, below: bool) -> impl IntoView {
    edit_ctx().map(|ctx| {
        view! {
            <div class="tl2-toolbar" class:tl2-below=below role="toolbar" aria-label="Card"
                on:pointerdown=|e| e.stop_propagation()
                on:click=|e| e.stop_propagation()>
                <button type="button" title="Duplicate (Ctrl+D)" aria-label="Duplicate"
                    on:click=move |_| ctx.on_duplicate.run(NodePath::Item(id))>
                    "⧉"
                </button>
                <button type="button" title="Delete (Del)" aria-label="Delete"
                    on:click=move |_| ctx.on_delete.run(NodePath::Item(id))>
                    "🗑"
                </button>
                <button type="button" title="More" aria-label="More" aria-haspopup="menu"
                    on:click=move |e| ctx.on_item_menu.run((id, crate::edit::button_rect(&e)))>
                    "⋯"
                </button>
            </div>
        }
    })
}

/// One card, large, over the wall. Closes by ×, a tap outside, or being left alone.
#[component]
fn BigCard(item: Item, on_close: Callback<()>) -> impl IntoView {
    let au = unit();
    let close = NodeRef::<leptos::html::Button>::new();
    if cfg!(target_arch = "wasm32") {
        let timer = set_timeout_with_handle(
            move || {
                let _ = on_close.try_run(());
            },
            LEFT_ALONE,
        );
        if let Ok(timer) = timer {
            on_cleanup(move || timer.clear());
        }
        // The keyboard goes into the popup, and back to where it was when it closes.
        let from = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
        Effect::new(move |_| {
            if let Some(button) = close.get() {
                let _ = button.focus();
            }
        });
        let from = send_wrapper::SendWrapper::new(from);
        on_cleanup(move || {
            if let Some(el) = from.take().filter(|el| el.is_connected()) {
                let _ = el.focus();
            }
        });
    }
    let words = item.detail.said.words.clone();
    let by = who(&item, false);
    view! {
        <div class="tp-veil fb-veil" style=format!("--au:{au}px")
            on:click=move |e| {
                e.stop_propagation();
                on_close.run(());
            }>
            <div class="tp-card fb-big" role="dialog" aria-modal="true" on:click=|e| e.stop_propagation()>
                <button type="button" class="tp-close" aria-label="Close" node_ref=close
                    on:click=move |_| on_close.run(())>
                    "×"
                </button>
                <p class="fb-big-words">{words}</p>
                {by}
            </div>
        </div>
    }
}

pub const CSS: &str = r#"
.cs{position:absolute;inset:0;overflow:hidden}
.cs-room{position:absolute;left:0;bottom:0;display:flex;flex-direction:column}
.cs-right{position:absolute;left:45%;right:0;top:0;bottom:0}
.cs-tall .cs-right{left:0;bottom:38%}
.cs-side{position:absolute;left:72px;right:72px;top:50%;transform:translateY(-50%);overflow-wrap:break-word}
.cs-side.cs-away{display:none}
.cs-case{position:absolute;left:48px;right:72px;top:140px;bottom:48px;display:flex;gap:24px;flex-direction:row-reverse;
  align-items:flex-start}
.cs-scroll{flex:1;min-width:0;align-self:stretch;overflow-y:auto;overflow-wrap:break-word}
.cs-scroll h2{margin:0 0 .3em;font-family:var(--font-heading);font-size:var(--fs-heading);line-height:1.1}
.cs-scroll .case-body{flex:none;overflow:visible}
.stage .cs-close{flex:none;width:calc(var(--au,1px)*56);height:calc(var(--au,1px)*56);min-width:0;min-height:0;
  padding:0;border:0;border-radius:50%;background:var(--accent);color:var(--on-accent);
  font-size:calc(var(--au,1px)*36);line-height:1}
.cs-slider{flex:none;margin-top:16px}
.cs-frame{height:calc(var(--au,1px)*420);display:flex;align-items:center;justify-content:center}
.cs-frame>*{width:100%;height:100%;min-width:0}
.cs-img,.cs-img>img{object-fit:contain}
.cs-hit{padding:0;border:0;background:none;cursor:pointer}
.cs-caption{margin:12px 0 0;text-align:center;font-size:var(--fs-label)}
.stage .cs-slider>.chev{position:absolute;top:calc(var(--au,1px)*190);z-index:3}
.stage .cs-slider>.cs-prev{left:12px}
.stage .cs-slider>.cs-next{right:12px}
.cs-slider-empty{width:100%;height:240px;margin-top:16px;border:4px dashed var(--muted);border-radius:var(--radius);
  background:none;color:inherit;font-size:var(--fs-text);cursor:pointer}
.cs-logo{position:absolute;right:72px;top:56px}
.cs-add{position:absolute;right:72px;bottom:56px}
.case-body{font-size:var(--fs-text);line-height:1.4}
.case-who{font-size:var(--fs-sub);margin-bottom:.8em}
.case-block h3{margin:0 0 .2em;font-size:var(--fs-label);letter-spacing:.08em;text-transform:uppercase;color:var(--label)}
.case-block .case-words{margin:0 0 .8em;overflow-wrap:break-word;white-space:pre-line}
.case-who{display:flex;flex-wrap:wrap}
.case-who>div+div::before{content:"\00a0· "}
.case-results{display:flex;gap:40px;margin:.4em 0 1em}
.case-results div{flex:1;min-width:0;overflow-wrap:break-word}
.case-results .case-value{display:block;font-weight:700;font-family:var(--font-heading);font-size:var(--fs-heading);line-height:1.1;color:var(--label)}
.case-quote{margin:0;padding-left:24px;border-left:4px solid var(--accent)}
.case-quote .case-said{margin:0;font-style:italic;white-space:pre-line}
.case-said:not(:empty):not(.tl2-typing)::before{content:"“"}
.case-said:not(:empty):not(.tl2-typing)::after{content:"”"}
.case-quote .case-by{display:block;margin-top:.3em;font-style:normal;font-weight:700}
.case-empty{opacity:.65;border:2px dashed currentColor;border-radius:8px;padding:.2em .6em;margin:0 0 .6em}
.fb{position:absolute;inset:0;display:flex;flex-direction:column;overflow:hidden;
  padding:calc(var(--au,1px)*40) 0 calc(var(--au,1px)*24);gap:calc(var(--au,1px)*16)}
.fb-head{display:flex;align-items:flex-start;gap:48px;padding:0 72px}
.fb-lanes{flex:1;min-height:0;display:flex;flex-direction:column;gap:calc(var(--au,1px)*14)}
.fb-lane{flex:1;min-height:0;overflow:hidden}
.fb-row{display:flex;width:max-content;height:100%;animation:fb-roll linear infinite}
.fb-row.fb-still{animation-play-state:paused}
@keyframes fb-roll{from{transform:translateX(0)}to{transform:translateX(-50%)}}
.stage .fb-card{flex:none;height:100%;min-width:0;display:flex;flex-direction:column;justify-content:space-between;
  overflow:hidden;padding:calc(var(--au,1px)*8) calc(var(--au,1px)*20);border:0;border-radius:var(--radius);
  text-align:left;background:var(--card);color:var(--on-card);font-family:var(--font-body);
  font-size:calc(var(--au,1px)*17);line-height:1.25}
.stage .fb-card.sc-selected{outline-offset:-6px;position:relative;overflow:visible}
/* The selected card's bar reaches beyond its row. */
.fb-lane:has(.tl2-toolbar){overflow:visible;position:relative;z-index:5}
.fb-words{white-space:pre-line;display:-webkit-box;-webkit-line-clamp:4;-webkit-box-orient:vertical;overflow:hidden;overflow-wrap:anywhere}
.fb-who{display:block;min-width:0}
.fb-who .fb-name{font-weight:700}
.fb-name,.fb-role{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.fb-role>div{display:inline}
.fb-role>div+div::before{content:", "}
.fb-qr{align-self:center;display:flex;align-items:center;gap:calc(var(--au,1px)*28);max-width:90%;
  padding:calc(var(--au,1px)*10) calc(var(--au,1px)*32) calc(var(--au,1px)*10) calc(var(--au,1px)*10);
  border-radius:var(--radius);background:var(--card);color:var(--on-card)}
.fb-code{flex:none;border-radius:8px}
.fb-qr-words{min-width:0;overflow-wrap:break-word}
.fb-qr-title{min-width:6em;margin:0;font-family:var(--font-heading);font-size:calc(var(--au,1px)*32);font-weight:700;line-height:1.2}
.fb-qr-line{margin:calc(var(--au,1px)*8) 0 0;font-size:calc(var(--au,1px)*24)}
.fb-big{width:min(90%,calc(var(--au,1px)*1100))}
.fb-big-words{white-space:pre-line;margin:calc(var(--au,1px)*56) 0 0;font-size:calc(var(--au,1px)*40);line-height:1.4;overflow-wrap:break-word}
.fb-big .fb-who{font-size:calc(var(--au,1px)*28);line-height:1.4}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_cards_however_few_there_are() {
        assert_eq!(row_cards(0, 0, 4), Vec::<usize>::new());
        assert_eq!(row_cards(3, 1, 4), [1, 2, 0]);
        assert_eq!(row_cards(9, 1, 4), [1, 5]);
        assert!((0..4).all(|r| !row_cards(8, r, 4).is_empty()));
    }
}

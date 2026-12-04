use crate::{
    attachments::{attachment_kind, screen_ready, AttachmentView},
    edit::{edit_ctx, style_of, styled_text, EditText, Field, NodePath},
    items::Item,
    mapview::{MapFull, MapPicture},
    media::MediaView,
    stage::css_safe,
    styled::StyledTimeline,
    timeline::{layout, Timeline, Toolbar as CardToolbar},
    video::{first_frame, SlideVideo},
};
use frames_core::{showcase_grid, Filter, FilterId, MediaId, MediaRef, Theme, TimelineLayout};
use leptos::prelude::*;
use std::sync::Arc;

/// Seconds each welcome-loop slide stays up.
pub(crate) const SLIDE_SECS: u64 = 6;

#[component]
pub fn Idle(
    slides: Vec<MediaRef>,
    prompt: String,
    /// The brand's logo, top left.
    #[prop(optional_no_strip)]
    logo: Option<MediaId>,
    tick: RwSignal<u64>,
    on_start: Callback<()>,
) -> impl IntoView {
    let count = slides.len() as u64;
    let current = move || {
        if count == 0 {
            0
        } else {
            (tick.get() / SLIDE_SECS % count) as usize
        }
    };
    let prompt = if prompt.trim().is_empty() {
        "Touch to explore".to_string()
    } else {
        prompt
    };
    let slides = slides
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let words = (!s.headline.is_empty() || !s.caption.is_empty()).then(|| {
                view! {
                    <div class="idle-words">
                        {(!s.headline.is_empty())
                            .then(|| view! { <div class="idle-headline">{s.headline.clone()}</div> })}
                        {(!s.caption.is_empty())
                            .then(|| view! { <div class="idle-body">{s.caption.clone()}</div> })}
                    </div>
                }
            });
            view! {
                <div class="idle-slide" class:active=move || current() == i>
                    // The whole picture, over a blurred and enlarged copy so there are no bars.
                    <div class="idle-back" aria-hidden="true">
                        <MediaView id=s.id class="idle-back-media" />
                    </div>
                    <MediaView id=s.id class="fill" />
                    <div class="idle-shade"></div>
                    {words}
                </div>
            }
        })
        .collect_view();

    view! {
        <button class="idle" class:pictures=(count > 0) on:click=move |_| on_start.run(())>
            {slides}
            {logo.map(|id| view! { <div class="idle-logo"><MediaView id class="frame-logo-img" /></div> })}
            <div class="idle-prompt">{prompt}</div>
        </button>
    }
}

fn tag_color(filters: &[Filter], id: Option<FilterId>) -> String {
    id.and_then(|id| filters.iter().find(|f| f.id == id))
        .map(|f| css_safe(&f.color))
        .unwrap_or_default()
}

/// The main view: a timeline or a showcase grid, with colour-coded filters.
#[component]
pub fn Browse(
    is_timeline: bool,
    title: String,
    /// A line under the heading; empty shows nothing.
    #[prop(optional, into)]
    subtitle: String,
    filters: Arc<Vec<Filter>>,
    items: Arc<Vec<Item>>,
    filter: RwSignal<Option<FilterId>>,
    on_open: Callback<usize>,
    width: u32,
    height: u32,
    /// An item to outline (the editor uses this for the selected or hovered showcase item).
    #[prop(optional)]
    marked: Signal<Option<usize>>,
    /// How a timeline is drawn.
    #[prop(optional)]
    style: TimelineLayout,
    #[prop(optional)] theme: Theme,
    /// Play the entrance animation (the player only).
    #[prop(optional)]
    animate: bool,
) -> impl IntoView {
    let edit = edit_ctx();
    let plain = theme.plain_items;
    // The brand's logo, beside the heading. Like the heading it stays put while the timeline moves.
    let logo = theme
        .logo
        .map(|id| view! { <div class="frame-logo"><MediaView id class="frame-logo-img" /></div> });
    let is_marked = move |ix: usize| marked.get() == Some(ix);

    // "All" and the filters only mean something when there are filters.
    let chips = (!filters.is_empty()).then(|| {
        let chips = filters
            .iter()
            .map(|f| {
                let (id, label, color) = (f.id, f.label.clone(), css_safe(&f.color));
                // Chosen, the chip is filled with the filter's colour: its words must show on that.
                let words = frames_core::contrast_text(&color);
                view! {
                    <button
                        class="chip"
                        class:on=move || filter.get() == Some(id)
                        style=format!("--tag:{color};--tag-text:{words}")
                        on:click=move |_| {
                            filter
                                .set(if filter.get_untracked() == Some(id) { None } else { Some(id) })
                        }
                    >
                        {label}
                    </button>
                }
            })
            .collect_view();
        view! {
            <div class="chips" class:edit-chips=edit.is_some()>
                <button
                    class="chip"
                    class:on=move || filter.get().is_none()
                    on:click=move |_| filter.set(None)
                >
                    "All"
                </button>
                {chips}
            </div>
        }
    });

    if is_timeline {
        let lay = layout(width, height);
        let s = lay.scale;
        // Some styles move the heading down, to sit with the track in the middle of the frame.
        let shift = if style == TimelineLayout::Cards {
            0.0
        } else {
            let mut plan = crate::layouts::layout(style, width, height, items.len());
            let text_only = edit.is_none() && items.iter().all(|i| i.cover.is_none());
            if style == TimelineLayout::TabCards && text_only {
                plan.without_pictures();
            }
            crate::layouts::group_shift(style, &plan, text_only).0
        };
        let root_style = format!(
            "height:{}px;padding:0 {}px;margin-top:{shift:.1}px",
            lay.head, lay.pad
        );
        return view! {
            <div class="tl2" class:tl2-single=plain style=format!("--s:{s}")>
                <div class="tl2-head" style=root_style>
                    <div class="head-words">
                        <h1 class="tl2-heading">
                            <EditText
                                path=NodePath::Heading
                                value=title
                                placeholder="Add a title"
                                class="tl2-heading-text"
                            />
                        </h1>
                        {(!subtitle.is_empty())
                            .then(|| {
                                view! {
                                    <div class="head-sub tl2-head-sub">
                                        <EditText
                                            path=NodePath::Subtitle
                                            value=subtitle
                                            placeholder="Add a subtitle"
                                            class="head-sub-text"
                                        />
                                    </div>
                                }
                            })}
                    </div>
                    {chips}
                    {logo}
                </div>
                {if style == TimelineLayout::Cards {
                    view! { <Timeline width height items filters filter on_open /> }.into_any()
                } else {
                    view! {
                        <StyledTimeline
                            kind=style
                            width
                            height
                            items
                            filter
                            on_open
                            theme
                            animate
                        />
                    }
                        .into_any()
                }}
            </div>
        }
        .into_any();
    }

    let visible = {
        let items = items.clone();
        move || {
            let wanted = filter.get();
            items
                .iter()
                .enumerate()
                .filter(|(_, i)| wanted.is_none() || i.filter == wanted)
                .map(|(ix, i)| (ix, i.clone()))
                .collect::<Vec<_>>()
        }
    };

    let grid = showcase_grid(width, height, items.len());
    let count = items.len();

    view! {
        <div class="main" class:main-single=plain>
            <div class="main-head">
                <div class="head-words">
                    <h1 class="main-title">{styled_text(style_of(NodePath::Heading), title)}</h1>
                    {(!subtitle.is_empty())
                        .then(|| {
                            view! {
                                <div class="head-sub main-sub">
                                    {styled_text(style_of(NodePath::Subtitle), subtitle)}
                                </div>
                            }
                        })}
                </div>
                {chips}
                {logo}
            </div>
            <div
                class="showcase"
                style=format!(
                    "grid-template-columns:repeat({},minmax(0,1fr));--cover-h:{:.1}px",
                    grid.columns,
                    grid.cover_h,
                )
            >
                {match edit {
                    None => view! {
                        <For
                            each=visible
                            key=|(ix, _)| *ix
                            children=move |(ix, item)| {
                                let color = tag_color(&filters, item.filter);
                                view! {
                                    <button
                                        class="card"
                                        class:marked=move || is_marked(ix)
                                        style=format!("--tag:{color}")
                                        on:click=move |_| on_open.run(ix)
                                    >
                                        <CardBody item />
                                    </button>
                                }
                            }
                        />
                    }
                    .into_any(),
                    // Drawn afresh each time, so a changed card shows; a box rather than a button,
                    // so the small bar can sit in it.
                    Some(ctx) => (move || {
                        visible()
                            .into_iter()
                            .map(|(ix, item)| {
                                let color = tag_color(&filters, item.filter);
                                let id = item.id;
                                let selected = move || {
                                    ctx.selected.get().and_then(NodePath::item) == Some(id)
                                };
                                view! {
                                    <div
                                        class="card card-edit"
                                        class:marked=move || is_marked(ix)
                                        class:card-selected=selected
                                        // Also where a picture dragged from Media can be dropped.
                                        data-item=id.to_string()
                                        style=format!("--tag:{color}")
                                        on:click=move |e| {
                                            e.stop_propagation();
                                            on_open.run(ix);
                                        }
                                    >
                                        <CardBody item />
                                        {move || {
                                            selected()
                                                .then(|| {
                                                    view! { <CardToolbar ctx id index=ix count /> }
                                                })
                                        }}
                                    </div>
                                }
                            })
                            .collect_view()
                    })
                    .into_any(),
                }}
            </div>
        </div>
    }
    .into_any()
}

#[component]
fn CardBody(item: Item) -> impl IntoView {
    view! {
        <div class="tl-card">
            {item
                .cover
                .map(|id| {
                                        view! { <MediaView id class="cover" /> }
                })}
            <div class="card-body">
                <h3>{item.detail.title.clone()}</h3>
                <p>{item.detail.subtitle.clone()}</p>
            </div>
        </div>
    }
}

/// How far a finger has to travel sideways to count as a swipe, in screen pixels.
const SWIPE: i32 = 50;

/// The step a drag of this size asks for: left shows the next one, right the one before.
fn swipe_step(dx: i32, dy: i32) -> Option<isize> {
    (dx.abs() >= SWIPE && dx.abs() > dy.abs()).then_some(if dx < 0 { 1 } else { -1 })
}

/// The place `by` steps from `at` among `len`, going round at either end.
fn wrapped(at: usize, by: isize, len: usize) -> usize {
    (at as isize + by).rem_euclid(len.max(1) as isize) as usize
}

/// True for a drag that starts on a video's controls, which is not a swipe.
fn on_video_controls(e: &leptos::ev::PointerEvent) -> bool {
    use leptos::wasm_bindgen::JsCast;
    e.target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|el| el.closest(".vid-bar").ok().flatten().is_some())
}

/// One item: its text on the left, its pictures, videos and maps on the right, one at a time.
#[component]
pub fn ItemDetail(
    item: Item,
    /// Which attachment is open, if any. Owned by the player so Back and Auto-play can drive it.
    attach: RwSignal<Option<usize>>,
    on_close: Callback<()>,
    /// Which item this is among those shown, counted from 0, and how many there are.
    #[prop(optional)]
    place: Option<(usize, usize)>,
    /// Go to the item before (-1) or after (1).
    #[prop(optional)]
    on_step: Option<Callback<isize>>,
    #[prop(optional_no_strip)] logo: Option<MediaId>,
) -> impl IntoView {
    // Auto-play waits for a video, so it opens the item on its first one.
    let first = use_context::<crate::media::PlayOnce>()
        .and_then(|_| {
            let kinds = use_context::<crate::media::MediaKinds>()?;
            item.detail.media.iter().position(|m| kinds.is_video(m.id))
        })
        .unwrap_or(0);
    let selected = RwSignal::new(first);
    // In the editor the arrows and Back work the editor, and the words and pictures are editable.
    let edit = edit_ctx();
    let id = item.id;
    // Screens leave out what is not finished; the editor shows it, saying what is missing.
    let mut attachments = item.detail.attachments.clone();
    if edit.is_none() {
        screen_ready(&mut attachments);
    }
    let attachments = Arc::new(attachments);
    let bar = attachments
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let kind = attachment_kind(a);
            let same = attachments
                .iter()
                .filter(|b| attachment_kind(b) == kind)
                .count();
            let before = attachments[..i]
                .iter()
                .filter(|b| attachment_kind(b) == kind)
                .count();
            let label = if same > 1 {
                format!("{kind} {}", before + 1)
            } else {
                kind.to_string()
            };
            view! {
                <button class="attach-btn" on:click=move |_| attach.set(Some(i))>
                    {label}
                </button>
            }
        })
        .collect_view();
    let overlay = {
        let attachments = attachments.clone();
        let title = item.detail.title.clone();
        move || {
            attach
                .get()
                .and_then(|i| attachments.get(i).cloned())
                .map(|a| {
                    let heading = format!("{} · {title}", attachment_kind(&a));
                    view! {
                        <AttachmentView
                            attachment=a
                            heading
                            on_close=Callback::new(move |()| attach.set(None))
                        />
                    }
                })
        }
    };
    let media = Arc::new(item.detail.media.clone());
    let count = media.len();
    let turn = move |by: isize| selected.update(|s| *s = wrapped(*s, by, count));
    // Where a drag across the media began, and whether it was a swipe (so not also a tap).
    let from = StoredValue::new(None::<(i32, i32)>);
    let swiped = StoredValue::new(false);
    // The map shown over the whole screen, by its place in the media list.
    let full = RwSignal::new(None::<usize>);
    let full_map = {
        let media = media.clone();
        move || {
            full.get().and_then(|i| media.get(i)).and_then(|m| {
                let map = m.map.clone()?;
                Some(view! {
                    <MapFull id=m.id map on_close=Callback::new(move |()| full.set(None)) />
                })
            })
        }
    };
    let kinds = use_context::<crate::media::MediaKinds>().unwrap_or_default();
    let is_video = move |id: MediaId| kinds.is_video(id);
    let hero = {
        let media = media.clone();
        move || match (media.get(selected.get()), edit) {
            (Some(m), None) if m.map.is_some() => {
                let caption = m.caption.clone();
                let at = selected.get();
                view! {
                    <button
                        type="button"
                        class="hero map-open"
                        aria-label="Open the map"
                        on:click=move |_| {
                            if !swiped.get_value() {
                                full.set(Some(at))
                            }
                        }
                    >
                        {m.map.clone().map(|map| view! { <MapPicture id=m.id map /> })}
                    </button>
                    <p class="caption">{caption}</p>
                }
                .into_any()
            }
            (Some(m), None) => {
                let caption = m.caption.clone();
                let picture = if is_video(m.id) {
                    let covered =
                        Signal::derive(move || attach.get().is_some() || full.get().is_some());
                    view! { <SlideVideo id=m.id voice_over=m.voice_over swiped covered /> }
                        .into_any()
                } else {
                    view! { <MediaView id=m.id class="hero" /> }.into_any()
                };
                view! {
                    {picture}
                    <p class="caption">{caption}</p>
                }
                .into_any()
            }
            (Some(m), Some(ctx)) => {
                let caption = m.caption.clone();
                let at = selected.get();
                view! {
                    <button
                        type="button"
                        class="hero-edit"
                        title=if m.map.is_some() { "Edit map" } else { "Change picture or video" }
                        aria-label=if m.map.is_some() { "Edit map" } else { "Change picture or video" }
                        on:click=move |_| {
                            if !swiped.get_value() {
                                ctx.on_change_media.run((id, at))
                            }
                        }
                    >
                        {match m.map.clone() {
                            Some(map) => view! { <MapPicture id=m.id map /> }.into_any(),
                            None if is_video(m.id) => {
                                view! {
                                    <video class="hero" src=first_frame(m.id) preload="metadata" muted=true />
                                }
                                    .into_any()
                            }
                            None => view! { <MediaView id=m.id class="hero" /> }.into_any(),
                        }}
                    </button>
                    <p class="caption">{caption}</p>
                }
                .into_any()
            }
            (None, Some(ctx)) => view! {
                <button type="button" class="hero-empty" on:click=move |_| ctx.on_add_media.run(id)>
                    "Add a picture or video"
                </button>
            }
            .into_any(),
            (None, None) => ().into_any(),
        }
    };
    let add_tile = edit.filter(|_| count > 0).map(|ctx| {
        view! {
            <button
                type="button"
                class="thumb-add"
                aria-label="Add a picture or video"
                title="Add a picture or video"
                on:click=move |_| ctx.on_add_media.run(id)
            >
                "+"
            </button>
        }
    });
    // A single picture needs no arrows or dots.
    let arrows = (count > 1).then(|| {
        view! {
            <button type="button" class="car-arrow car-prev" aria-label="Previous picture" on:click=move |_| turn(-1)>
                "←"
            </button>
            <button type="button" class="car-arrow car-next" aria-label="Next picture" on:click=move |_| turn(1)>
                "→"
            </button>
        }
    });
    let dots = (count > 1).then(|| {
        (0..count)
            .map(|i| {
                view! {
                    <button
                        type="button"
                        class="car-dot"
                        data-nostop="true"
                        class:on=move || selected.get() == i
                        aria-label=format!("Picture {} of {count}", i + 1)
                        on:click=move |_| selected.set(i)
                    ></button>
                }
            })
            .collect_view()
    });
    let field = move |field: Field| NodePath::ItemField(id, field);
    let paragraphs = match edit {
        None => {
            let css = style_of(field(Field::Body));
            item.detail
                .body
                .split("\n\n")
                .filter(|p| !p.trim().is_empty())
                .map(|p| {
                    view! { <p>{styled_text(css.clone(), p.trim().to_string())}</p> }
                })
                .collect_view()
                .into_any()
        }
        Some(_) => view! {
            <EditText
                path=field(Field::Body)
                value=item.detail.body.clone()
                placeholder="Add a longer text"
                class="detail-body-text"
            />
        }
        .into_any(),
    };
    let words = |path: NodePath, value: &str, placeholder: &'static str| match edit {
        None => styled_text(style_of(path), value.to_string()),
        Some(_) => view! {
            <EditText path value=value.to_string() placeholder class="detail-words" />
        }
        .into_any(),
    };
    // Only a timeline item has a label.
    let tag = (!item.tag.is_empty()).then(|| words(field(Field::Year), &item.tag, "Label"));
    let title = words(field(Field::Title), &item.detail.title, "Add a title");
    let subtitle = words(
        field(Field::Subtitle),
        &item.detail.subtitle,
        "Add a subtitle",
    );

    let nav = place.filter(|(_, total)| *total > 1).map(|(at, total)| {
        let step = move |by: isize| match (edit, on_step) {
            (Some(ctx), _) => ctx.on_detail_step.run(by),
            (None, Some(go)) => go.run(by),
            (None, None) => {}
        };
        view! {
            <div class="detail-nav">
                <button class="step" aria-label="Previous" title=edit.map(|_| "Previous item (←)") disabled=at == 0 on:click=move |_| step(-1)>
                    "‹"
                </button>
                <span class="step-count">{format!("{} of {total}", at + 1)}</span>
                <button class="step" aria-label="Next" title=edit.map(|_| "Next item (→)") disabled={at + 1 >= total} on:click=move |_| step(1)>
                    "›"
                </button>
            </div>
        }
    });

    view! {
        <div class="detail">
            <div class="detail-head">
                <button
                    class="back"
                    on:click=move |_| match edit {
                        Some(ctx) => ctx.on_detail_back.run(()),
                        None => on_close.run(()),
                    }
                >
                    "← Back"
                </button>
                {nav}
                {logo.map(|id| view! { <div class="frame-logo"><MediaView id class="frame-logo-img" /></div> })}
            </div>
            <div class="detail-text">
                <div class="detail-tag">{tag}</div>
                <h2>{title}</h2>
                <div class="detail-sub">{subtitle}</div>
                <div class="detail-body">{paragraphs}</div>
                <div class="attach-bar">{bar}</div>
            </div>
            <div class="detail-media">
                <div
                    class="car-stage"
                    data-item=edit.map(|_| id.to_string())
                    on:pointerdown=move |e| {
                        swiped.set_value(false);
                        let start = (count > 1 && !on_video_controls(&e))
                            .then(|| (e.client_x(), e.client_y()));
                        from.set_value(start);
                    }
                    on:pointerup=move |e| {
                        let Some((x, y)) = from.get_value() else {
                            return;
                        };
                        from.set_value(None);
                        if let Some(by) = swipe_step(e.client_x() - x, e.client_y() - y) {
                            swiped.set_value(true);
                            turn(by);
                        }
                    }
                    on:pointercancel=move |_| from.set_value(None)
                >
                    {hero}
                    {arrows}
                </div>
                <div class="car-dots">{dots} {add_tile}</div>
            </div>
        </div>
        {overlay}
        {full_map}
    }
}

pub const CSS: &str = r#"
.stage-outer{position:fixed;inset:0;background:#000;overflow:hidden}
.stage{position:absolute;transform-origin:0 0;overflow:hidden;background:var(--bg);color:var(--on-bg);
  font-family:var(--font-body);user-select:none;-webkit-user-select:none;touch-action:manipulation}
.stage *{box-sizing:border-box}
.stage button{font:inherit;cursor:pointer}
/* No weight of its own, so a button with a background can name the colour that goes with it. */
:where(.stage button){color:inherit}
.stage :focus-visible{outline:6px solid var(--accent);outline-offset:4px}
.player{position:absolute;inset:0}
.still-area{position:relative;width:100%;height:100%;overflow:hidden}
.still{pointer-events:none}
.still.live{pointer-events:auto}
.tl2{position:absolute;inset:0}
.fill{width:100%;height:100%;object-fit:contain;display:block}

.idle{position:absolute;inset:0;width:100%;height:100%;border:0;padding:0;background:var(--bg)}
/* Behind the photos is dark, so a change of slide never washes out to the page colour. */
.idle.pictures{background:#101114}
.idle-slide{position:absolute;inset:0;opacity:0;transition:opacity 1s}
.idle-slide.active{opacity:1}
.idle-slide .fill{position:relative}
.idle-back{position:absolute;inset:0;overflow:hidden}
.idle-back-media{width:100%;height:100%;object-fit:cover;display:block;transform:scale(1.2);
  filter:blur(48px) brightness(.55)}
/* Dark enough behind the words for white text to read over any photo (4.5:1 or better). */
.idle-shade{position:absolute;inset:0;
  background:linear-gradient(transparent 36%,rgba(0,0,0,.62) 56%,rgba(0,0,0,.74) 76%,rgba(0,0,0,.86))}
.idle-logo{position:absolute;left:64px;top:56px;height:88px;padding:16px 28px;background:#fff;border-radius:16px;
  display:flex;align-items:center;box-shadow:0 4px 24px rgba(0,0,0,.18)}
.idle-logo .frame-logo-img{max-width:340px}
.idle-words{position:absolute;left:120px;right:120px;bottom:200px;color:#fff;text-align:center;
  text-shadow:0 2px 12px rgba(0,0,0,.5)}
.idle-headline{font-family:var(--font-heading);font-size:var(--fs-heading);font-weight:700;line-height:1.15}
.idle-body{font-size:var(--fs-sub);line-height:1.35;margin-top:14px}
.idle-prompt{position:absolute;left:50%;bottom:72px;transform:translateX(-50%);white-space:nowrap;
  font-family:var(--font-heading);font-size:32px;font-weight:700;padding:20px 48px;border-radius:999px;
  background:var(--accent);color:var(--on-accent);animation:pulse 2.4s ease-in-out infinite}
.idle.pictures .idle-prompt{background:rgba(0,0,0,.55);color:#fff;border:2px solid rgba(255,255,255,.85)}
@keyframes pulse{50%{transform:translateX(-50%) scale(1.05)}}
@media (prefers-reduced-motion:reduce){.idle-prompt{animation:none}}

.main{position:absolute;inset:0;display:flex;flex-direction:column;padding:56px 72px}
.main-head{display:flex;align-items:center;gap:48px;margin-bottom:40px;min-height:64px}
.frame-logo{margin-left:auto;flex:0 0 auto;height:calc(var(--s,1) * 64px);display:flex;align-items:center}
.frame-logo-img{height:100%;width:auto;max-width:calc(var(--s,1) * 320px);object-fit:contain;display:block}
.main-title{font-family:var(--font-heading);font-size:var(--fs-heading);line-height:1.15;margin:0}
.head-words{flex:0 1 auto;min-width:0}
.head-sub{font-size:var(--fs-sub);line-height:1.25;margin-top:4px}
.chips{display:flex;gap:16px;flex-wrap:wrap}
.chips .chip{border:2px solid var(--tag,var(--accent));background:transparent;padding:calc(var(--fu,1px)*14) calc(var(--fu,1px)*30);border-radius:999px;font-size:var(--fs-label)}
.chips .chip.on{background:var(--tag,var(--accent));color:var(--tag-text,var(--accent-text))!important}

.card.marked{outline:8px solid var(--accent);outline-offset:10px;border-radius:var(--radius)}
.tl-card{width:100%;background:var(--surface);color:var(--on-surface);--label:var(--on-surface-accent);border-radius:var(--radius);overflow:hidden}
.cover{width:100%;height:250px;object-fit:contain;display:block;padding:24px 32px 0}
.card-body{padding:calc(var(--fu,1px)*24) calc(var(--fu,1px)*28) calc(var(--fu,1px)*28)}
.card-body h3{font-family:var(--font-heading);font-size:var(--fs-card);margin:0 0 8px}
.card-body p{margin:0;font-size:var(--fs-text)}
.main-single .tl-card{background:var(--card);color:var(--on-card);--label:var(--on-card-accent);
  border:2px solid color-mix(in srgb,var(--bg) 84%,var(--text))}

.showcase{flex:1;overflow-y:auto;display:grid;
  gap:calc(var(--fu,1px)*32);align-content:start;padding-bottom:40px}
.card{background:none;border:0;padding:0;text-align:left;display:block}
.card-edit{position:relative;cursor:pointer}
.card-edit.card-selected{z-index:5}
.card .tl-card{height:100%}
.card .cover{height:var(--cover-h,280px)}

.detail{position:absolute;inset:0;display:grid;grid-template-columns:minmax(0,5fr) minmax(0,6fr);
  grid-template-rows:auto minmax(0,1fr);column-gap:64px;row-gap:36px;padding:48px 72px 56px}
.detail-head{grid-column:1/-1;display:grid;grid-template-columns:1fr auto 1fr;align-items:center;min-height:80px}
.detail-head .back{justify-self:start;margin:0}
.detail-head .frame-logo{grid-column:3;justify-self:end;margin:0}
.detail-nav{grid-column:2;display:flex;align-items:center;gap:24px}
.step{width:76px;height:76px;border-radius:50%;border:3px solid var(--accent);background:transparent;padding:0 0 8px;
  font-size:48px!important;line-height:1;color:var(--label)!important}
.step:disabled{opacity:.3;cursor:default}
.step-count{font-size:30px;font-weight:700;min-width:4.5em;text-align:center}
.detail-text{display:flex;flex-direction:column;min-height:0}
.back{align-self:flex-start;background:var(--accent);color:var(--on-accent)!important;border:0;padding:18px 40px;
  border-radius:999px;font-size:28px!important;font-weight:700!important;margin-bottom:40px}
.detail-tag{color:var(--label);font-size:var(--fs-sub);font-weight:700;margin-bottom:8px}
.detail-text h2{font-family:var(--font-heading);font-size:var(--fs-heading);line-height:1.1;margin:0 0 12px}
.detail-sub{font-size:var(--fs-sub);margin-bottom:32px}
.detail-body{flex:1;min-height:0;overflow-y:auto;font-size:calc(var(--fs-sub) * 1.15);line-height:1.5}
.detail-body p{margin:0 0 1em}
.detail-media{display:flex;flex-direction:column;min-height:0}
.hero{flex:1;min-height:0;width:100%;object-fit:contain;padding:20px;background:color-mix(in srgb,var(--bg) 94%,var(--text));border-radius:var(--radius)}
.caption{font-size:24px;margin:12px 0 0;min-height:32px}
.car-stage{position:relative;flex:1;min-height:0;display:flex;flex-direction:column;touch-action:pan-y}
.car-stage .caption{flex:0 0 auto}
.car-arrow{position:absolute;top:calc(50% - 60px);width:80px;height:80px;border-radius:50%;padding:0;z-index:2;
  border:2px solid rgba(255,255,255,.85);background:rgba(0,0,0,.55);color:#fff!important;font-size:40px!important;line-height:1}
.car-prev{left:16px}
.car-next{right:16px}
.car-dots{display:flex;justify-content:center;align-items:center;gap:8px;margin-top:8px;min-height:48px}
.car-dot{width:48px;height:48px;border:0;background:transparent;padding:0}
.car-dot::before{content:"";display:block;width:20px;height:20px;margin:auto;border-radius:50%;border:3px solid var(--accent)}
.car-dot.on::before{background:var(--accent)}

.hero-edit{flex:1;min-height:0;display:flex;padding:0;border:0;background:none;cursor:pointer}
.hero-edit:hover{outline:6px solid var(--accent);outline-offset:4px;border-radius:var(--radius)}
.hero-empty{flex:1;border:4px dashed var(--muted);background:none;border-radius:var(--radius);
  font-size:32px!important;cursor:pointer}
.thumb-add{width:64px;height:48px;border:3px dashed var(--muted);border-radius:10px;background:none;padding:0;
  margin-left:16px;font-size:32px!important;line-height:1}
.detail-body-text{white-space:pre-wrap}
.attach-bar{display:flex;gap:16px;flex-wrap:wrap;margin-top:28px}
.attach-btn{background:var(--accent);color:var(--on-accent)!important;border:0;padding:20px 40px;border-radius:999px;
  font-size:30px;font-weight:700}
.attach{position:absolute;inset:0;z-index:25;background:var(--bg);display:flex;flex-direction:column;padding:56px 72px}
.attach-head{display:flex;align-items:center;gap:40px;margin-bottom:32px}
.attach-head .back{margin:0}
.attach-head h2{font-family:var(--font-heading);font-size:48px;margin:0}
.attach-body{flex:1;min-height:0}
.map-layout{display:flex;gap:48px;height:100%}
.map-frame{position:relative;align-self:flex-start;line-height:0;max-width:1200px;max-height:820px}
.map-img{max-width:1200px;max-height:820px;display:block}
.map-layer{position:absolute;inset:0}
.regions{position:absolute;inset:0;width:100%;height:100%}
.region{fill:var(--accent);fill-opacity:.25;stroke:var(--accent);stroke-width:.4;cursor:pointer}
.region.on{fill-opacity:.55}
.route{fill:none;stroke:var(--accent);stroke-width:5;stroke-dasharray:14 10}
.pin{position:absolute;transform:translate(-50%,-50%);width:64px;height:64px;border-radius:50%;
  background:var(--accent);color:var(--on-accent);border:4px solid #fff;font-size:28px;font-weight:700;line-height:1;padding:0}
.pin.on{transform:translate(-50%,-50%) scale(1.25);box-shadow:0 0 0 10px rgba(255,255,255,.25)}
.map-side{flex:1;min-width:0;display:flex;flex-direction:column;gap:32px}
.map-label{font-size:40px;line-height:1.3}
.touch-card h3{font-family:var(--font-heading);font-size:48px;margin:0 0 16px}
.touch-card p{font-size:30px;line-height:1.5;margin:0}
.video-layout{display:flex;flex-direction:column;gap:24px;height:100%}
.video-main{flex:1;min-height:0;display:flex;flex-direction:column;gap:16px}
.chapter-video{flex:1;min-height:0;width:100%;object-fit:contain;background:#000}
.transcript{margin:0;font-size:28px;min-height:40px}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sideways_swipe_turns_the_pictures_and_goes_round() {
        assert_eq!(swipe_step(-120, 10), Some(1));
        assert_eq!(swipe_step(80, -20), Some(-1));
        // Too short, or mostly up and down.
        assert_eq!(swipe_step(30, 0), None);
        assert_eq!(swipe_step(60, 200), None);
        assert_eq!(wrapped(2, 1, 3), 0);
        assert_eq!(wrapped(0, -1, 3), 2);
    }
}

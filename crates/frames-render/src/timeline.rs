//! The timeline: one line across the middle (down the middle on a portrait frame) with cards
//! alternating on either side of it. The layout comes only from the frame's size and theme; people
//! never position cards by hand.

use crate::{
    edit::{edit_ctx, EditCtx, EditText, Field, NodePath},
    icons::{tool_icon, MarkerIcon},
    items::Item,
    layouts::{self, LayoutPlan},
    media::{MediaKinds, MediaView},
    pan::Panner,
    stage::css_safe,
};
use frames_core::{Filter, FilterId, Marker, TimelineLayout};
use leptos::{html, prelude::*, wasm_bindgen::JsCast, web_sys};
use std::sync::Arc;

/// Pixel measurements of the timeline, in the frame's own design pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub portrait: bool,
    /// Everything scales with the short side, relative to 1080.
    pub scale: f64,
    pub pad: f64,
    /// Height of the heading block.
    pub head: f64,
    /// How many cards are in view at once.
    pub visible: usize,
    /// Space along the line for each card.
    pub slot: f64,
    pub card_w: f64,
    pub img_h: f64,
    pub conn: f64,
    pub text_h: f64,
}

/// Picture area ratio, height over width (16:10).
const IMG_RATIO: f64 = 0.625;

pub fn layout(width: u32, height: u32) -> Layout {
    let (w, h) = (f64::from(width), f64::from(height));
    let portrait = h > w;
    let s = w.min(h) / 1080.0;
    let (pad, head, bottom, conn, text_h) = (72.0 * s, 120.0 * s, 48.0 * s, 36.0 * s, 170.0 * s);
    let long = if portrait { h } else { w };
    let visible = (long / (480.0 * s)).round().clamp(2.0, 8.0) as usize;
    let n = visible as f64;
    let (slot, card_w) = if portrait {
        let slot = (h - head - bottom) / n;
        (slot, (w / 2.0 - pad - conn).max(120.0 * s))
    } else {
        let slot = (w - 2.0 * pad) / n;
        let half = (h - head - bottom) / 2.0;
        let by_height = ((half - conn - text_h) / IMG_RATIO).max(120.0 * s);
        (slot, (slot * 0.9).min(by_height))
    };
    Layout {
        portrait,
        scale: s,
        pad,
        head,
        visible,
        slot,
        card_w,
        img_h: card_w * IMG_RATIO,
        conn,
        text_h,
    }
}

impl Layout {
    /// Length of the scrolling track for `n` cards.
    pub fn track_len(&self, n: usize, frame_len: f64) -> f64 {
        if self.portrait {
            (n as f64 * self.slot + 48.0 * self.scale).max(frame_len - self.head)
        } else {
            (2.0 * self.pad + n as f64 * self.slot).max(frame_len)
        }
    }

    /// Where card `i` is centred along the line.
    pub fn centre(&self, i: usize) -> f64 {
        if self.portrait {
            self.slot * (i as f64 + 0.5)
        } else {
            self.pad + self.slot * (i as f64 + 0.5)
        }
    }

    pub fn card_h(&self) -> f64 {
        self.img_h + self.text_h
    }
}

fn tag_color(filters: &[Filter], id: Option<FilterId>) -> String {
    id.and_then(|id| filters.iter().find(|f| f.id == id))
        .map(|f| css_safe(&f.color))
        .unwrap_or_default()
}

fn attachment_names(item: &Item) -> Vec<&'static str> {
    item.detail
        .attachments
        .iter()
        .map(|a| match a {
            frames_core::Attachment::Map { .. } => "map",
            frames_core::Attachment::Video { .. } => "video",
            frames_core::Attachment::Touchpoints { .. } => "touchpoints",
        })
        .collect()
}

/// The small bar above a selected card (editor only).
#[component]
fn Toolbar(ctx: EditCtx, item: Item, index: usize, count: usize) -> impl IntoView {
    let id = item.id;
    let has = attachment_names(&item);
    let extras = ctx.extras.get_untracked();
    let can_add: Vec<(&'static str, &'static str)> = [
        (extras.map, "map", "Map"),
        (extras.video, "video", "Video"),
        (extras.touchpoints, "touchpoints", "Touchpoints"),
    ]
    .into_iter()
    .filter(|(on, kind, _)| *on && !has.contains(kind))
    .map(|(_, kind, label)| (kind, label))
    .collect();
    let menu = RwSignal::new(false);
    // Where the bar goes: below the card when there is no room above, and nudged sideways to stay
    // inside the view. Looked at again whenever the timeline moves.
    let bar = NodeRef::<html::Div>::new();
    let below = RwSignal::new(false);
    let nudge = RwSignal::new(0.0f64);
    Effect::new(move |_| {
        ctx.scroll.track();
        if bar.get().is_none() {
            return;
        }
        // Once the track has moved to where it is going.
        request_animation_frame(move || {
            let Some(el) = bar.try_get_untracked().flatten() else {
                return;
            };
            let Some(card) = el
                .parent_element()
                .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let Ok(Some(view)) = card.closest(".pan") else {
                return;
            };
            let (c, v) = (
                card.get_bounding_client_rect(),
                view.get_bounding_client_rect(),
            );
            // Screen pixels per design pixel.
            let scale = c.width() / f64::from(card.offset_width().max(1));
            let (wide, tall) = (f64::from(el.offset_width()), f64::from(el.offset_height()));
            let (left, right) = ((v.x() - c.x()) / scale, (v.right() - c.x()) / scale);
            let (above, under) = ((c.y() - v.y()) / scale, (v.bottom() - c.bottom()) / scale);
            below.set(goes_below(above, under, tall));
            nudge.set(sideways(f64::from(card.offset_width()), wide, left, right));
        });
    });
    let path = NodePath::Item(id);
    let add_menu = (!can_add.is_empty()).then(|| {
        let buttons = can_add
            .into_iter()
            .map(|(kind, label)| {
                view! {
                    <button
                        type="button"
                        on:click=move |e| {
                            e.stop_propagation();
                            menu.set(false);
                            ctx.on_add_attachment.run((id, kind));
                        }
                    >
                        {label}
                    </button>
                }
            })
            .collect_view();
        view! {
            <span class="tl2-menu-wrap">
                <button
                    type="button"
                    title="Add attachment"
                    aria-label="Add attachment"
                    aria-haspopup="true"
                    aria-expanded=move || menu.get().to_string()
                    on:click=move |e| {
                        e.stop_propagation();
                        menu.update(|m| *m = !*m);
                    }
                >
                    {tool_icon("attach")}
                </button>
                {move || menu.get().then(|| view! { <span class="tl2-menu">{buttons.clone()}</span> })}
            </span>
        }
    });
    view! {
        <div
            node_ref=bar
            class="tl2-toolbar"
            class:tl2-below=move || below.get()
            style=move || format!("margin-left:{}px", nudge.get())
            role="toolbar"
            aria-label="Card"
            on:click=|e| e.stop_propagation()
        >
            <button
                type="button"
                aria-label="Move left"
                title="Move left (Alt+←)"
                disabled=index == 0
                on:click=move |_| ctx.on_move.run((path, -1))
            >
                {tool_icon("left")}
            </button>
            <button
                type="button"
                aria-label="Move right"
                title="Move right (Alt+→)"
                disabled=count.saturating_sub(index + 1) == 0
                on:click=move |_| ctx.on_move.run((path, 1))
            >
                {tool_icon("right")}
            </button>
            <button
                type="button"
                title="Duplicate (Ctrl+D)"
                aria-label="Duplicate"
                on:click=move |_| ctx.on_duplicate.run(path)
            >
                {tool_icon("duplicate")}
            </button>
            {add_menu}
            <button
                type="button"
                title="Marker"
                aria-label="Marker"
                on:click=move |e| ctx.on_open_marker.run((id, e.client_x().into(), e.client_y().into()))
            >
                {tool_icon("marker")}
            </button>
            <button
                type="button"
                title="Delete (Del)"
                aria-label="Delete"
                on:click=move |_| ctx.on_delete.run(path)
            >
                {tool_icon("delete")}
            </button>
        </div>
    }
}

/// Space between a card and its toolbar, clear of the selection outline.
const BAR_GAP: f64 = 18.0;

/// Whether the toolbar goes under the card: only when it doesn't fit above and there is more room
/// under it. `above` and `under` are the free space in the view on each side of the card.
fn goes_below(above: f64, under: f64, tall: f64) -> bool {
    above < tall + BAR_GAP && under > above
}

/// How far to move a bar centred on its card so that it stays between `left` and `right`, both
/// measured from the card's left edge.
fn sideways(card: f64, bar: f64, left: f64, right: f64) -> f64 {
    let start = (card - bar) / 2.0;
    let (min, max) = (left + 8.0, right - bar - 8.0);
    start.min(max).max(min) - start
}

/// One card. A button in the player; in the editor a box that selects and edits in place.
#[component]
fn Card(
    item: Item,
    index: usize,
    count: usize,
    filters: Arc<Vec<Filter>>,
    on_open: Callback<usize>,
    /// Original position in the frame's items (what `on_open` wants).
    ix: usize,
) -> impl IntoView {
    let edit = edit_ctx();
    let id = item.id;
    let filter_color = tag_color(&filters, item.filter);
    let style = if filter_color.is_empty() {
        String::new()
    } else {
        format!("--tag:{filter_color}")
    };

    // The chip shows the item's marker: the year, an icon or a picture.
    let is_video = |media| use_context::<MediaKinds>().is_some_and(|k| k.is_video(media));
    let chip = match &item.marker {
        Marker::Icon(name) => Some(view! { <MarkerIcon id=name.clone() /> }.into_any()),
        Marker::Image(media) if !is_video(*media) => {
            Some(view! { <MediaView id=*media class="tl2-mark-img" /> }.into_any())
        }
        _ => None,
    };
    let year = view! {
        <EditText
            path=NodePath::ItemField(id, Field::Year)
            value=item.tag.clone()
            placeholder="Year"
            class="tl2-year"
        />
    };
    // With an icon or picture in the chip, the year moves into a line above the title.
    let (year, year_line) = match chip {
        Some(chip) => (
            view! { <div class="tl2-year tl2-mark">{chip}</div> }.into_any(),
            Some(view! {
                <EditText
                    path=NodePath::ItemField(id, Field::Year)
                    value=item.tag.clone()
                    placeholder="Year"
                    class="tl2-yearline"
                />
            }),
        ),
        None => (year.into_any(), None),
    };
    let picture = {
        let has = item.cover;
        match (has, edit) {
            (Some(media), Some(ctx)) => view! {
                <div
                    class="tl2-img"
                    on:click=move |e| {
                        e.stop_propagation();
                        if ctx.selected.get_untracked().and_then(NodePath::item) == Some(id) {
                            ctx.on_pick_media.run(NodePath::Item(id));
                        } else {
                            ctx.on_select.run(Some(NodePath::Item(id)));
                        }
                    }
                >
                    <MediaView id=media class="tl2-media" />
                </div>
            }
            .into_any(),
            (Some(media), None) => view! {
                <div class="tl2-img">
                    <MediaView id=media class="tl2-media" />
                </div>
            }
            .into_any(),
            (None, Some(ctx)) => view! {
                <div
                    class="tl2-img tl2-img-empty"
                    on:click=move |e| {
                        e.stop_propagation();
                        if ctx.selected.get_untracked().and_then(NodePath::item) == Some(id) {
                            ctx.on_pick_media.run(NodePath::Item(id));
                        } else {
                            ctx.on_select.run(Some(NodePath::Item(id)));
                        }
                    }
                >
                    "Add picture"
                </div>
            }
            .into_any(),
            (None, None) => ().into_any(),
        }
    };
    let body = view! {
        <div class="tl2-body">
            {year_line}
            <EditText
                path=NodePath::ItemField(id, Field::Title)
                value=item.detail.title.clone()
                placeholder="Add a title"
                class="tl2-title"
            />
            <EditText
                path=NodePath::ItemField(id, Field::Subtitle)
                value=item.detail.subtitle.clone()
                placeholder="Add a subtitle"
                class="tl2-sub"
            />
        </div>
    };

    match edit {
        None => view! {
            <button class="tl2-card" style=style data-stop=index.to_string() on:click=move |_| on_open.run(ix)>
                {year} {picture} {body}
            </button>
        }
        .into_any(),
        Some(ctx) => {
            let selected = move || ctx.selected.get().and_then(NodePath::item) == Some(id);
            let toolbar_item = item.clone();
            view! {
                <div
                    class="tl2-card tl2-editable"
                    class:tl2-selected=selected
                    class:tl2-hover=move || ctx.hover.get() == Some(id)
                    style=style
                    data-item=id.to_string()
                    on:click=move |e| {
                        e.stop_propagation();
                        ctx.on_select.run(Some(NodePath::Item(id)));
                    }
                >
                    {year} {picture} {body}
                    {move || {
                        selected()
                            .then(|| view! { <Toolbar ctx item=toolbar_item.clone() index count /> })
                    }}
                </div>
            }
            .into_any()
        }
    }
}

#[component]
pub fn Timeline(
    width: u32,
    height: u32,
    items: Arc<Vec<Item>>,
    filters: Arc<Vec<Filter>>,
    filter: RwSignal<Option<FilterId>>,
    on_open: Callback<usize>,
) -> impl IntoView {
    let edit = edit_ctx();
    let lay = layout(width, height);

    // Items in view (a filter hides the rest), each with its place in the frame's own list.
    let shown = {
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

    let track = move || {
        let list = shown();
        let n = list.len();
        // Positions come from the layout engine, as for every other style.
        let plan: LayoutPlan = layouts::layout(TimelineLayout::Cards, width, height, n);
        let head = if lay.portrait { lay.head } else { 0.0 };
        let len = plan.track_length - head;
        let centres: Vec<f64> = plan
            .slots
            .iter()
            .map(|s| {
                if lay.portrait {
                    s.marker.cy() - head
                } else {
                    s.marker.cx()
                }
            })
            .collect();
        let marks = list
            .iter()
            .enumerate()
            .map(|(pos, (_, item))| (item.id, centres[pos]))
            .collect::<Vec<_>>();
        let view_len = if lay.portrait {
            f64::from(height) - lay.head
        } else {
            f64::from(width)
        };
        let track_style = if lay.portrait {
            format!("height:{len}px")
        } else {
            format!("width:{len}px")
        };

        let at_card = centres.clone();
        let cards = list
            .into_iter()
            .enumerate()
            .map(|(pos, (ix, item))| {
                let c = at_card[pos];
                let first_side = pos % 2 == 0;
                let (item_style, side) = if lay.portrait {
                    let edge = if first_side {
                        format!("right:calc(50% + {}px)", lay.conn)
                    } else {
                        format!("left:calc(50% + {}px)", lay.conn)
                    };
                    (
                        format!(
                            "top:{c}px;transform:translateY(-50%);width:{}px;{edge}",
                            lay.card_w
                        ),
                        if first_side { "tl2-left" } else { "tl2-right" },
                    )
                } else {
                    let left = c - lay.card_w / 2.0;
                    let edge = if first_side {
                        format!("bottom:calc(50% + {}px)", lay.conn)
                    } else {
                        format!("top:calc(50% + {}px)", lay.conn)
                    };
                    (
                        format!("left:{left}px;width:{}px;{edge}", lay.card_w),
                        if first_side { "tl2-up" } else { "tl2-down" },
                    )
                };
                let color = tag_color(&filters, item.filter);
                let dot_style = if lay.portrait {
                    format!(
                        "top:{c}px;--tag:{}",
                        if color.is_empty() {
                            "var(--accent)"
                        } else {
                            &color
                        }
                    )
                } else {
                    format!(
                        "left:{c}px;--tag:{}",
                        if color.is_empty() {
                            "var(--accent)"
                        } else {
                            &color
                        }
                    )
                };
                let conn_style = if lay.portrait {
                    let side = if first_side { "right:50%" } else { "left:50%" };
                    format!("top:{c}px;width:{}px;{side}", lay.conn)
                } else {
                    let side = if first_side { "bottom:50%" } else { "top:50%" };
                    format!("left:{c}px;height:{}px;{side}", lay.conn)
                };
                view! {
                    <span class="tl2-conn" style=conn_style></span>
                    <span class="tl2-dot" style=dot_style></span>
                    <div class=format!("tl2-item {side}") style=item_style>
                        <Card item index=pos count=n filters=filters.clone() on_open ix />
                    </div>
                }
            })
            .collect_view();

        // + buttons on the line before, between and after the cards.
        let adds = edit.map(|ctx| {
            let spots = if n == 0 { 1 } else { n + 1 };
            (0..spots)
                .map(|b| {
                    // Before the first card, then after each one.
                    let at = match b.checked_sub(1).and_then(|i| plan.adds.get(i)) {
                        Some((x, y)) => {
                            if lay.portrait {
                                y - head
                            } else {
                                *x
                            }
                        }
                        None if n == 0 => len / 2.0,
                        None => centres[0] - lay.slot / 2.0,
                    };
                    let style = if lay.portrait {
                        format!("top:{at}px")
                    } else {
                        format!("left:{at}px")
                    };
                    view! {
                        <div class="tl2-hit" style=style>
                            <button
                                type="button"
                                class="tl2-plus"
                                aria-label="Add a card here"
                                on:click=move |e| {
                                    e.stop_propagation();
                                    ctx.on_insert_item.run(b);
                                }
                            >
                                "+"
                            </button>
                        </div>
                    }
                })
                .collect_view()
        });

        view! {
            <Panner
                vertical=lay.portrait
                view_len
                track_len=len
                unit=lay.scale
                marks
                class=if lay.portrait { "tl2-scroll tl2-vertical" } else { "tl2-scroll" }
                style=format!("top:{}px", lay.head)
            >
                <div class="tl2-track" style=track_style>
                    <div class="tl2-line"></div>
                    {cards} {adds}
                </div>
            </Panner>
        }
    };

    track
}

pub const CSS: &str = r#"
.tl2-track{position:relative;min-width:100%;height:100%}
.tl2-vertical .tl2-track{min-height:100%;height:auto}
.tl2-line{position:absolute;background:var(--muted);opacity:.5}
.tl2-track>.tl2-line{left:0;right:0;top:50%;height:4px;margin-top:-2px}
.tl2-vertical .tl2-track>.tl2-line{left:50%;right:auto;top:0;bottom:0;width:4px;height:auto;margin:0 0 0 -2px}
.tl2-dot{position:absolute;top:50%;width:22px;height:22px;margin:-11px 0 0 -11px;border-radius:50%;
  background:var(--tag,var(--accent));border:4px solid var(--bg)}
.tl2-vertical .tl2-dot{left:50%;top:auto;margin:-11px 0 0 -11px}
.tl2-conn{position:absolute;width:3px;margin-left:-1.5px;background:var(--muted);opacity:.5}
.tl2-vertical .tl2-conn{height:3px;margin:-1.5px 0 0 0}
.tl2-item{position:absolute}
.tl2-card{display:flex;flex-direction:column;width:100%;text-align:left;padding:0;border:0;position:relative;
  background:var(--surface);border-radius:var(--radius);overflow:visible}
.tl2-year{align-self:flex-start;margin:16px 0 0 18px;padding:4px 18px;border-radius:999px;background:var(--tag,var(--accent));
  color:var(--accent-text);font-family:var(--font-heading);font-size:calc(var(--s,1) * 28px);font-weight:700;line-height:1.3}
.tl2-mark{display:flex;align-items:center;justify-content:center;min-width:calc(var(--s,1) * 64px);
  min-height:calc(var(--s,1) * 44px)}
.tl2-mark .tlx-icon{width:calc(var(--s,1) * 32px);height:calc(var(--s,1) * 32px)}
.tl2-mark-img{width:calc(var(--s,1) * 44px);height:calc(var(--s,1) * 44px);object-fit:contain}
.tl2-yearline{font-size:calc(var(--s,1) * 22px);font-weight:700;color:var(--muted)}
.tl2-img{position:relative;margin:14px 18px 0;aspect-ratio:16/10;overflow:hidden}
.tl2-media{width:100%;height:100%;display:block;object-fit:contain}
.tl2-body{padding:14px 18px 20px;min-width:0}
.tl2-title{font-family:var(--font-heading);font-weight:700;font-size:calc(var(--s,1) * 32px);line-height:1.2;
  display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;min-height:0}
.tl2-sub{margin-top:6px;color:var(--muted);font-size:calc(var(--s,1) * 24px);line-height:1.25;
  white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.tl2-head{position:absolute;left:0;right:0;top:0;display:flex;align-items:center;gap:48px}
.tl2-heading{font-family:var(--font-heading);font-weight:700;margin:0;flex:0 1 auto;min-width:0}

.tl2-editable{cursor:default}
.tl2-editable.tl2-hover{outline:4px solid color-mix(in srgb,var(--accent) 55%,transparent);outline-offset:6px}
.tl2-editable.tl2-selected{outline:6px solid var(--accent);outline-offset:6px;z-index:5}
.tl2-field:empty::before{content:attr(data-placeholder);opacity:.4;font-weight:400}
.tl2-field.tl2-typing{outline:3px solid var(--accent);outline-offset:3px;border-radius:6px;cursor:text;
  -webkit-line-clamp:unset;white-space:pre-wrap;text-overflow:clip}
.tl2-selected .tl2-field:hover{background:color-mix(in srgb,var(--accent) 14%,transparent);border-radius:6px;cursor:text}
.tl2-img-empty{border-radius:calc(var(--radius) * .6);display:flex;align-items:center;justify-content:center;color:var(--muted);font-size:calc(var(--s,1) * 24px);
  border:3px dashed var(--muted);background:transparent}
.tl2-selected .tl2-img{cursor:pointer}
.tl2-toolbar{position:absolute;top:10px;left:50%;transform:translateX(-50%);z-index:20;display:flex;gap:6px;
  padding:8px;background:rgba(10,12,16,.92);border-radius:14px;box-shadow:0 8px 24px rgba(0,0,0,.5);white-space:nowrap}
.tl2-toolbar button{background:#2a303b;color:#fff!important;border:0;border-radius:9px;padding:8px 14px;font-size:20px}
.tl2-toolbar>button,.tl2-toolbar>.tl2-menu-wrap>button{width:50px;height:50px;padding:0;display:flex;align-items:center;justify-content:center}
.tool-icon{width:28px;height:28px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.tl2-toolbar button:hover:not(:disabled){background:#3a4250}
.tl2-toolbar button:disabled{opacity:.35;cursor:default}
.tl2-card>.tl2-toolbar{top:auto;bottom:calc(100% + 18px)}
.tl2-card>.tl2-toolbar.tl2-below{bottom:auto;top:calc(100% + 18px)}
.tl2-item:has(.tl2-selected){z-index:20}
.tl2-menu-wrap{position:relative;display:inline-block}
.tl2-menu{position:absolute;top:100%;left:0;margin-top:6px;display:flex;flex-direction:column;gap:4px;padding:6px;
  background:rgba(10,12,16,.97);border-radius:10px}
.tl2-hit{position:absolute;top:50%;width:96px;height:96px;margin:-48px 0 0 -48px;display:flex;align-items:center;justify-content:center;z-index:3}
.tl2-vertical .tl2-hit{left:50%;top:auto;margin:-48px 0 0 -48px}
.tl2-plus{width:56px;height:56px;border-radius:50%;border:0;background:var(--accent);color:var(--accent-text);
  font-size:36px;line-height:1;opacity:0;transform:scale(.7);transition:opacity .12s,transform .12s;padding:0}
.tl2-hit:hover .tl2-plus,.tl2-plus:focus-visible{opacity:1;transform:scale(1)}
.edit-chips{pointer-events:none}
.tl2-single .tl2-card{background:color-mix(in srgb,var(--bg) 96%,var(--text));
  border:2px solid color-mix(in srgb,var(--bg) 84%,var(--text))}
.tl2-single .tl2-year{background:color-mix(in srgb,var(--accent) 12%,var(--bg));color:var(--accent)}
.tl2-single .tl2-yearline{color:var(--accent)}
.tl2-single .tl2-sub{color:var(--text);opacity:.75}
.tl2-single .tl2-dot{background:var(--accent)}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_four_cards_at_full_hd_and_the_same_look_when_scaled() {
        assert_eq!(layout(1920, 1080).visible, 4);
        assert_eq!(layout(3840, 2160).visible, 4);
        assert_eq!(layout(1280, 720).visible, 4);
        // More width at the same height shows more cards.
        assert_eq!(layout(3840, 1080).visible, 8);
    }

    #[test]
    fn narrow_and_portrait_frames_show_at_least_two() {
        assert_eq!(layout(1080, 1080).visible, 2);
        assert!(layout(600, 600).visible >= 2);
        let p = layout(1080, 1920);
        assert!(p.portrait);
        assert_eq!(p.visible, 4);
    }

    #[test]
    fn cards_fit_between_the_line_and_the_edge() {
        for (w, h) in [
            (1920, 1080),
            (3840, 1080),
            (1280, 800),
            (1920, 540),
            (1080, 1920),
        ] {
            let l = layout(w, h);
            assert!(l.card_w > 0.0 && l.img_h > 0.0);
            assert!((l.img_h / l.card_w - 0.625).abs() < 1e-9, "16:10 picture");
            if !l.portrait {
                let half = (f64::from(h) - l.head) / 2.0;
                assert!(l.card_h() + l.conn <= half + 1.0, "{w}x{h} card too tall");
                assert!(l.card_w <= l.slot, "{w}x{h} card wider than its slot");
            } else {
                assert!(l.card_w + l.conn + l.pad <= f64::from(w) / 2.0 + 1.0);
            }
        }
    }

    #[test]
    fn track_is_at_least_as_long_as_the_frame() {
        let l = layout(1920, 1080);
        assert!(l.track_len(0, 1920.0) >= 1920.0);
        assert!(l.track_len(20, 1920.0) > 1920.0);
        assert!((l.centre(1) - l.centre(0) - l.slot).abs() < 1e-9);
    }

    #[test]
    fn the_toolbar_goes_above_unless_there_is_only_room_below() {
        assert!(!goes_below(300.0, 500.0, 60.0));
        assert!(goes_below(0.0, 500.0, 60.0));
        assert!(!goes_below(40.0, 10.0, 60.0));
        // Centred where it fits; pushed in at either edge of the view.
        assert_eq!(sideways(300.0, 500.0, -400.0, 700.0), 0.0);
        assert_eq!(sideways(300.0, 500.0, -40.0, 1700.0), 68.0);
        assert_eq!(sideways(300.0, 500.0, -1400.0, 340.0), -68.0);
    }
}

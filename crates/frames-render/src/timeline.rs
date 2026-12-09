//! The timeline: one line across the middle (down the middle on a portrait frame) with cards
//! alternating on either side of it. The layout comes only from the frame's size and theme; people
//! never position cards by hand.

use crate::{
    edit::{edit_ctx, EditText, Field, NodePath},
    icons::MarkerIcon,
    items::Item,
    layouts::{self, LayoutPlan},
    media::{MediaKinds, MediaView, Turned},
    pan::Panner,
    stage::css_safe,
};
use frames_core::{text_lines, Filter, FilterId, Marker, TimelineLayout};
use leptos::prelude::*;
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

    /// CSS that keeps every card's words whole: a card grows with them, its picture gives way
    /// when the room runs out, and after that the text is a step smaller.
    fn fit_words(&self, height: u32, items: &[Item]) -> String {
        let s = self.scale;
        let room = if self.portrait {
            self.slot - 16.0 * s
        } else {
            (f64::from(height) - self.head - 48.0 * s) / 2.0 - self.conn
        };
        let width = self.card_w - 36.0;
        // The year line, the picture's margin and the padding around the words.
        let around = 47.0 * s + 34.0 + 14.0;
        let words = |step: f64| {
            let (title, sub) = (32.0 * s * step, 24.0 * s * step);
            items
                .iter()
                .map(|i| {
                    let titles = text_lines(&i.detail.title, width, title).clamp(1, 2);
                    let subs = text_lines(&i.detail.subtitle, width, sub);
                    titles as f64 * title * 1.2 + 6.0 + subs as f64 * sub * 1.25
                })
                .fold(0.0, f64::max)
        };
        let least = 100.0 * s;
        let (step, need) = if room - around - words(1.0) >= least {
            (1.0, words(1.0))
        } else {
            (0.85, words(0.85))
        };
        let img = (room - around - need).max(least);
        let mut css = format!("--img-h:{img:.1}px");
        if step < 1.0 {
            css += &format!(
                ";--fs-card:{:.1}px;--fs-text:{:.1}px",
                32.0 * s * step,
                24.0 * s * step
            );
        }
        css
    }
}

fn tag_color(filters: &[Filter], id: Option<FilterId>) -> String {
    id.and_then(|id| filters.iter().find(|f| f.id == id))
        .map(|f| css_safe(&f.color))
        .unwrap_or_default()
}

/// One card. A button in the player; in the editor a box that selects and edits in place.
#[component]
fn Card(
    item: Item,
    index: usize,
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
        let words = frames_core::contrast_text(&filter_color);
        format!("--tag:{filter_color};--tag-text:{words}")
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
            placeholder="Add a label"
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
                    placeholder="Add a label"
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
                    // The editor then selects the picture, if the section already was selected.
                    on:click=move |e| {
                        e.stop_propagation();
                        ctx.on_select.run(Some(NodePath::Item(id)));
                    }
                >
                    <Turned id=media rotate=item.cover_turn() class="tl2-media" corner=item.cover_corner() opacity=item.cover_opacity() />
                </div>
            }
            .into_any(),
            (Some(media), None) => view! {
                <div class="tl2-img">
                    <Turned id=media rotate=item.cover_turn() class="tl2-media" corner=item.cover_corner() opacity=item.cover_opacity() />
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
            <button class="tl2-card" style=style data-stop=index.to_string() data-pin=format!("item:{id}") on:click=move |_| on_open.run(ix)>
                {year} {picture} {body}
            </button>
        }
        .into_any(),
        Some(ctx) => {
            let selected = move || ctx.selected.get().and_then(NodePath::item) == Some(id);
            view! {
                <div
                    class="tl2-card tl2-editable"
                    title=format!("Section {}", index + 1)
                    class:tl2-selected=selected
                    class:tl2-hover=move || ctx.hover.get() == Some(id)
                    style=style
                    data-item=id.to_string()
                    data-pin=format!("item:{id}")
                    on:click=move |e| {
                        e.stop_propagation();
                        ctx.on_select.run(Some(NodePath::Item(id)));
                    }
                >
                    {year} {picture} {body}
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
        let track_style = format!("{track_style};{}", lay.fit_words(height, &items));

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
                        <Card item index=pos filters=filters.clone() on_open ix />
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
                                aria-label="Add section here"
                                title="Add section here"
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
  background:var(--surface);color:var(--on-surface);--label:var(--on-surface-accent);border-radius:var(--radius);overflow:visible}
.tl2-year{align-self:flex-start;margin:16px 0 0 18px;padding:4px 18px;border-radius:999px;background:var(--tag,var(--accent));
  color:var(--tag-text,var(--on-accent));font-family:var(--font-heading);font-size:var(--fs-label);font-weight:700;line-height:1.3}
.tl2-mark{display:flex;align-items:center;justify-content:center;min-width:calc(var(--s,1) * 64px);
  min-height:calc(var(--s,1) * 44px)}
.tl2-mark .tlx-icon{width:calc(var(--s,1) * 32px);height:calc(var(--s,1) * 32px)}
.tl2-mark-img{width:calc(var(--s,1) * 44px);height:calc(var(--s,1) * 44px);object-fit:contain}
.tl2-yearline{font-size:var(--fs-label);font-weight:700;color:var(--label)}
.tl2-img{position:relative;margin:14px 18px 0;aspect-ratio:16/10;max-height:var(--img-h);overflow:hidden}
.tl2-media{width:100%;height:100%;display:block;object-fit:contain}
.tl2-body{padding:14px 18px 20px;min-width:0}
.tl2-title{font-family:var(--font-heading);font-weight:700;font-size:var(--fs-card);line-height:1.2;
  display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;min-height:0}
.tl2-sub{margin-top:6px;font-size:var(--fs-text);line-height:1.25;overflow-wrap:anywhere}
.tl2-head{position:absolute;left:0;right:0;top:0;display:flex;align-items:center;gap:48px;z-index:5;
  pointer-events:none}
.tl2-head>*{pointer-events:auto}
.tl2-heading{font-family:var(--font-heading);font-weight:700;font-size:var(--fs-heading);line-height:1.15;margin:0;flex:0 1 auto;min-width:0}

.tl2-editable{cursor:default}
.tl2-editable.tl2-hover{outline:4px solid color-mix(in srgb,var(--accent) 55%,transparent);outline-offset:6px}
.tl2-editable.tl2-selected{outline:6px solid var(--accent);outline-offset:6px;z-index:5}
.tl2-field:empty::before{content:attr(data-placeholder);font-style:italic;font-weight:400}
.tl2-field.tl2-typing{outline:3px solid var(--accent);outline-offset:3px;border-radius:6px;cursor:text;
  user-select:text;-webkit-user-select:text;
  -webkit-line-clamp:unset;white-space:pre-wrap;text-overflow:clip}
.tl2-selected .tl2-field:hover{background:color-mix(in srgb,var(--accent) 14%,transparent);border-radius:6px;cursor:text}
.tl2-img-empty{border-radius:calc(var(--radius) * .6);display:flex;align-items:center;justify-content:center;font-size:calc(var(--s,1) * 24px);
  border:3px dashed var(--muted);background:transparent}
.tl2-selected .tl2-img{cursor:pointer}
.tl2-toolbar{position:absolute;top:10px;left:50%;transform:translateX(-50%);z-index:20;display:flex;gap:6px;
  padding:8px;background:rgba(10,12,16,.92);border-radius:14px;box-shadow:0 8px 24px rgba(0,0,0,.5);white-space:nowrap}
.tl2-toolbar button{background:#2a303b;color:#fff!important;border:0;border-radius:9px;padding:8px 14px;
  font-size:max(20px,calc(14 * var(--px,0px)))}
.tl2-toolbar>button,.tl2-toolbar>.tl2-menu-wrap>button{width:max(50px,calc(34 * var(--px,0px)));
  height:max(50px,calc(34 * var(--px,0px)));padding:0;display:flex;align-items:center;justify-content:center}
.tool-icon{width:max(28px,calc(18 * var(--px,0px)));height:max(28px,calc(18 * var(--px,0px)));fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.tl2-toolbar button:hover:not(:disabled){background:#3a4250}
.tl2-toolbar button:disabled{opacity:.35;cursor:default}
.tl2-card>.tl2-toolbar,.card>.tl2-toolbar,.sc-edit>.tl2-toolbar{top:auto;bottom:calc(100% + 18px)}
.tl2-card>.tl2-toolbar.tl2-below,.card>.tl2-toolbar.tl2-below{bottom:auto;top:calc(100% + 18px)}
.tl2-item:has(.tl2-selected){z-index:20}
.tl2-menu-wrap{position:relative;display:inline-block}
.tl2-menu button{white-space:nowrap;text-align:left}
.tl2-menu{position:absolute;top:100%;left:0;margin-top:6px;display:flex;flex-direction:column;gap:4px;padding:6px;
  background:rgba(10,12,16,.97);border-radius:10px}
.tl2-hit{--hit:max(96px,calc(40 * var(--px,0px)));position:absolute;top:50%;width:var(--hit);height:var(--hit);
  margin:calc(var(--hit) / -2) 0 0 calc(var(--hit) / -2);display:flex;align-items:center;justify-content:center;z-index:3}
.tl2-vertical .tl2-hit{left:50%;top:auto}
.tl2-plus{width:max(56px,calc(30 * var(--px,0px)));height:max(56px,calc(30 * var(--px,0px)));flex:none;border-radius:50%;
  border:0;background:var(--accent);color:var(--on-accent);font-size:max(36px,calc(22 * var(--px,0px)))!important;
  line-height:1;padding:0}
.edit-chips{pointer-events:none}
.tl2-single .tl2-card{background:var(--card);color:var(--on-card);--label:var(--on-card-accent);
  border:2px solid color-mix(in srgb,var(--bg) 84%,var(--text))}
.tl2-single .tl2-year{background:var(--tint);color:var(--on-tint-accent)}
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
}

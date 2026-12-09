//! The styled timelines (everything except Cards): paths and shapes are positioned by
//! `layouts::layout`, drawn as SVG; markers and text are HTML on top so fonts, inline editing and
//! images work normally. All items are on one track; `pan` drags it.

use crate::{
    edit::{edit_ctx, EditText, Field, NodePath},
    icons::MarkerIcon,
    items::Item,
    layouts::{group_shift, layout, LayoutPlan, PathKind, Rect, Shape, Side},
    media::{MediaKinds, MediaView, Turned},
    pan::Panner,
    stage::accent_on,
};
use frames_core::{contrast_text, mix, text_lines, FilterId, Marker, Theme, TimelineLayout};
use leptos::prelude::*;
use std::sync::Arc;

fn pos(r: &Rect) -> String {
    format!(
        "left:{:.1}px;top:{:.1}px;width:{:.1}px;height:{:.1}px",
        r.x, r.y, r.w, r.h
    )
}

fn side_class(side: Side) -> &'static str {
    match side {
        Side::Above => "tlx-above",
        Side::Below => "tlx-below",
        Side::Left => "tlx-left",
        Side::Right => "tlx-right",
    }
}

fn path_class(kind: PathKind, closed: bool) -> &'static str {
    match (kind, closed) {
        (PathKind::Line, _) => "tlx-path tlx-line",
        (PathKind::Dotted, _) => "tlx-path tlx-dotted",
        (PathKind::Road, true) => "tlx-path tlx-road tlx-fill",
        (PathKind::Road, false) => "tlx-path tlx-road",
        (PathKind::RoadCentre, _) => "tlx-path tlx-centre",
        (PathKind::Stem, _) => "tlx-path tlx-stem",
        (PathKind::Link, _) => "tlx-path tlx-link",
        (PathKind::Dot, _) => "tlx-path tlx-dot",
    }
}

/// CSS clip for a marker box of this shape.
fn clip(shape: Shape, w: f64, h: f64) -> String {
    match shape {
        Shape::Circle => "border-radius:50%".into(),
        Shape::Tab => "border-radius:999px".into(),
        Shape::Hex => "clip-path:polygon(50% 0,100% 25%,100% 75%,50% 100%,0 75%,0 25%)".into(),
        Shape::Pin => {
            let r = w / 2.0;
            format!(
                "clip-path:path('M0 {r:.1}A{r:.1} {r:.1} 0 1 1 {w:.1} {r:.1}C{w:.1} {:.1} {:.1} {:.1} {r:.1} {h:.1}C{:.1} {:.1} 0 {:.1} 0 {r:.1}Z')",
                r * 1.7,
                r * 1.35,
                h * 0.82,
                r * 0.65,
                h * 0.82,
                r * 1.7
            )
        }
    }
}

/// The font size for a year in a marker.
fn year_size(shape: Shape, m: &Rect) -> f64 {
    match shape {
        Shape::Circle => m.w.min(m.h) * 0.3,
        Shape::Hex => m.w * 0.27,
        Shape::Pin => m.w * 0.26,
        Shape::Tab => m.h * 0.5,
    }
}

fn marker_face(item: &Item, shape: Shape, m: &Rect) -> AnyView {
    let id = item.id;
    let is_video = |media| use_context::<MediaKinds>().is_some_and(|k| k.is_video(media));
    let inner = match &item.marker {
        Marker::Icon(name) => view! { <MarkerIcon id=name.clone() /> }.into_any(),
        Marker::Image(media) if !is_video(*media) => {
            view! { <MediaView id=*media class="tlx-img" /> }.into_any()
        }
        _ => view! {
            <EditText
                path=NodePath::ItemField(id, Field::Year)
                value=item.tag.clone()
                placeholder="Add a label"
                class="tlx-year"
            />
        }
        .into_any(),
    };
    view! { <div class="tlx-face-in" style=format!("font-size:{:.1}px", year_size(shape, m))>{inner}</div> }
        .into_any()
}

#[component]
pub fn StyledTimeline(
    kind: TimelineLayout,
    width: u32,
    height: u32,
    items: Arc<Vec<Item>>,
    filter: RwSignal<Option<FilterId>>,
    on_open: Callback<usize>,
    theme: Theme,
    /// Play the entrance animation (the player only).
    #[prop(optional)]
    animate: bool,
) -> impl IntoView {
    let edit = edit_ctx();
    let colours = Arc::new(theme.item_palette());
    let plain = theme.plain_items;
    let brand = Arc::new(theme.clone());

    let shown = {
        let items = items.clone();
        Signal::derive(move || {
            let wanted = filter.get();
            items
                .iter()
                .enumerate()
                .filter(|(_, i)| wanted.is_none() || i.filter == wanted)
                .map(|(ix, i)| (ix, i.clone()))
                .collect::<Vec<_>>()
        })
    };
    let open = move |ix: usize| on_open.run(ix);

    let colours_for = colours.clone();
    let body = move || {
        let list = shown.get();
        let slice = list;
        let mut plan = layout(kind, width, height, slice.len());
        // Where the whole line has no picture, a screen's tab cards are only as tall as text.
        let text_only = edit.is_none() && slice.iter().all(|(_, i)| i.cover.is_none());
        // The card text is a step smaller where the cards cannot grow enough for it.
        let mut smaller = false;
        if kind == TimelineLayout::TabCards {
            if text_only {
                plan.without_pictures();
            }
            smaller = fit_tab_cards(&mut plan, items.iter());
        }
        let u = plan.unit;
        let colour_of = |slot: u32| colours_for[slot as usize % colours_for.len()].clone();

        let paths = plan
            .paths
            .iter()
            .map(|p| {
                let item = p.item.unwrap_or(0);
                let c = p
                    .item
                    .and_then(|i| slice.get(i))
                    .map(|(_, i)| colour_of(i.colour))
                    .unwrap_or_default();
                view! {
                    <path
                        d=p.d.clone()
                        class=path_class(p.kind, p.d.ends_with('Z'))
                        style=format!("--i:{item};--c:{c}")
                    />
                }
            })
            .collect_view();

        let (_, drop) = group_shift(kind, &plan, text_only);
        let mut markers = Vec::new();
        let mut texts = Vec::new();
        let mut adds = Vec::new();
        for (i, ((ix, item), slot)) in slice.iter().zip(&plan.slots).enumerate() {
            let (ix, id) = (*ix, item.id);
            let colour = colour_of(item.colour);
            let ink = contrast_text(&colour);
            let selected =
                move || edit.is_some_and(|c| c.selected.get().and_then(NodePath::item) == Some(id));
            let hovered = move || edit.is_some_and(|c| c.hover.get() == Some(id));

            let face = marker_face(item, slot.shape, &slot.marker);
            let mut mstyle = format!(
                "{};--i:{i};{}",
                pos(&slot.marker),
                clip(slot.shape, slot.marker.w, slot.marker.h)
            );
            // In the single-colour look the fills come from the style sheet.
            if !plain {
                mstyle.push_str(&format!(";background:{colour};color:{ink}"));
                if slot.shape == Shape::Tab {
                    // A darker shade of its card, solid so the words on it are picked for what shows.
                    let shade = mix("#000000", &colour, 0.24);
                    let words = contrast_text(&shade);
                    mstyle.push_str(&format!(";background:{shade};color:{words}"));
                }
                if matches!(item.marker, Marker::Image(_)) {
                    mstyle.push_str(";background:var(--surface)");
                }
            }
            // A ring keeps a marker's circle visible where it sits on the road.
            if kind == TimelineLayout::Road && slot.shape == Shape::Circle {
                mstyle.push_str(";box-shadow:0 0 0 5px var(--bg)");
            }
            let shape_class = format!("tlx-marker tlx-{:?}", slot.shape).to_lowercase();
            let face = view! {
                <div class="tlx-face" class:tlx-pin-face=slot.shape == Shape::Pin>{face}</div>
            };
            markers.push(match edit {
                None => view! {
                    <button
                        class=shape_class
                        style=mstyle
                        data-pin=format!("mark:{id}")
                        tabindex="-1"
                        data-nostop=""
                        aria-label=item.detail.title.clone()
                        on:click=move |_| open(ix)
                    >
                        {face}
                    </button>
                }
                .into_any(),
                Some(ctx) => view! {
                    <div
                        class=shape_class
                        data-pin=format!("mark:{id}")
                        title=format!("Section {}", ix + 1)
                        class:tlx-selected=selected
                        class:tlx-hover=hovered
                        style=mstyle
                        data-item=id.to_string()
                        on:click=move |e| {
                            e.stop_propagation();
                            ctx.on_select.run(Some(NodePath::Item(id)));
                        }
                    >
                        {face}
                    </div>
                }
                .into_any(),
            });

            let year_line = (!matches!(item.marker, Marker::Year)).then(|| {
                view! {
                    <EditText
                        path=NodePath::ItemField(id, Field::Year)
                        value=item.tag.clone()
                        placeholder="Add a label"
                        class="tlx-yearline"
                    />
                }
            });
            let cover = item.cover;
            let tab_card = slot.card.is_some();
            // Tab cards show the item's first picture or video: across the top of a landscape
            // card, and in the lower part of a portrait one.
            let pic_style = slot
                .card
                .filter(|_| !plan.vertical)
                .map(|c| {
                    format!(
                        "position:absolute;margin:0;left:{:.1}px;top:{:.1}px;width:{:.1}px;height:{:.1}px",
                        14.0 * u,
                        14.0 * u,
                        c.w - 28.0 * u,
                        slot.marker.y - c.y - 26.0 * u,
                    )
                })
                .unwrap_or_default();
            let picture =
                (tab_card && !(text_only && !plan.vertical)).then(|| match (cover, edit) {
                    (Some(id), _) => view! {
                        <div class="tlx-pic" style=pic_style.clone()>
                            <Turned id rotate=item.cover_turn() class="tlx-img" corner=item.cover_corner() opacity=item.cover_opacity() />
                        </div>
                    }
                    .into_any(),
                    (None, Some(ctx)) => view! {
                        <button
                            type="button"
                            class="tlx-pic tlx-pic-empty"
                            style=pic_style.clone()
                            on:click=move |e| {
                                e.stop_propagation();
                                ctx.on_select.run(Some(NodePath::Item(id)));
                                ctx.on_add_media.run(id);
                            }
                        >
                            "Add picture or video"
                        </button>
                    }
                    .into_any(),
                    (None, None) => {
                        view! { <div class="tlx-pic tlx-pic-none" style=pic_style.clone()></div> }
                            .into_any()
                    }
                });
            let no_media = item.detail.media.is_empty();
            let add_media = edit.filter(|_| !tab_card).map(|ctx| {
                move || {
                    (selected() && no_media).then(|| {
                        view! {
                            <button
                                type="button"
                                class="tlx-media-add"
                                on:click=move |e| {
                                    e.stop_propagation();
                                    ctx.on_add_media.run(id);
                                }
                            >
                                "Add picture or video"
                            </button>
                        }
                    })
                }
            });
            let content = view! {
                {year_line}
                <EditText
                    path=NodePath::ItemField(id, Field::Title)
                    value=item.detail.title.clone()
                    placeholder="Add a title"
                    class="tlx-title"
                />
                <EditText
                    path=NodePath::ItemField(id, Field::Text)
                    value=item.text.clone()
                    placeholder="Add a short text"
                    class="tlx-body"
                />
                {picture}
                {add_media}
            };
            // A tab card is as tall as what is in it, up to the slot's height.
            let (tclass, tstyle) = match slot.card {
                Some(card) => (
                    "tlx-text tlx-tabcard".to_string(),
                    format!(
                        "left:{:.1}px;top:{:.1}px;width:{:.1}px;{}:{:.1}px;padding-top:{:.1}px;\
                         --i:{i}{}{}",
                        card.x,
                        card.y,
                        card.w,
                        if !plan.vertical || cover.is_some() || edit.is_some() {
                            "height"
                        } else {
                            "max-height"
                        },
                        card.h,
                        slot.text.y - card.y,
                        if smaller {
                            format!(
                                ";--fs-card:{:.1}px;--fs-text:{:.1}px",
                                32.0 * u * SMALLER,
                                24.0 * u * SMALLER
                            )
                        } else {
                            String::new()
                        },
                        if plain {
                            String::new()
                        } else {
                            // The card is in the item's own colour: labels on it follow it.
                            let label = accent_on(&brand, &colour);
                            format!(";color:{ink};background:{colour};--label:{label}")
                        },
                    ),
                ),
                None => (
                    format!("tlx-text {}", side_class(slot.side)),
                    format!("{};--i:{i}", pos(&slot.text)),
                ),
            };
            texts.push(match edit {
                None => view! {
                    <button class=tclass style=tstyle data-stop=i.to_string() data-pin=format!("item:{id}") on:click=move |_| open(ix)>
                        {content}
                    </button>
                }
                .into_any(),
                Some(ctx) => view! {
                    <div
                        class=tclass
                        title=format!("Section {}", ix + 1)
                        class:tlx-selected=selected
                        style=tstyle
                        data-item=id.to_string()
                        data-pin=format!("item:{id}")
                        on:click=move |e| {
                            e.stop_propagation();
                            ctx.on_select.run(Some(NodePath::Item(id)));
                        }
                    >
                        // Wraps the words alone, so the outline is as tall as they are.
                        <div class="tlx-words">{content}</div>
                    </div>
                }
                .into_any(),
            });

            if let Some(ctx) = edit {
                let (ax, ay) = plan.adds[i];
                adds.push(view! {
                    <button
                        type="button"
                        class="tlx-add"
                        aria-label="Add section here"
                        title="Add section here"
                        style=format!("left:{ax:.1}px;top:{ay:.1}px")
                        on:click=move |e| {
                            e.stop_propagation();
                            ctx.on_insert_item.run(ix + 1);
                        }
                    >
                        "+"
                    </button>
                });
            }
        }

        let empty = slice.is_empty().then(|| {
            edit.map(|ctx| {
                view! {
                    <button type="button" class="tlx-first" on:click=move |_| ctx.on_insert_item.run(0)>
                        "+ Add the first section"
                    </button>
                }
            })
        });
        // Where each item is along the track, measured from the start of what can be seen.
        let y0 = 110.0 * u;
        let lead = if plan.vertical { y0 } else { 0.0 };
        let marks = slice
            .iter()
            .zip(&plan.slots)
            .map(|((_, item), s)| {
                let c = if plan.vertical {
                    s.marker.cy()
                } else {
                    s.marker.cx()
                };
                (item.id, c - lead)
            })
            .collect::<Vec<_>>();
        let view_len = if plan.vertical {
            f64::from(height) - y0
        } else {
            f64::from(width)
        };

        view! {
            <Panner
                vertical=plan.vertical
                view_len
                track_len=plan.track_length - lead
                unit=u
                marks
                class="tlx-pan"
                style=format!("top:{y0:.1}px")
            >
                <div style=format!("position:absolute;left:0;top:{:.1}px", drop - y0)>
                    <svg
                        class="tlx-svg"
                        viewBox=format!("0 0 {} {}", plan.width, plan.height)
                        width=plan.width
                        height=plan.height
                        aria-hidden="true"
                        style=format!("--len:{:.0}", (plan.width + plan.height) * 2.0)
                    >
                        {paths}
                    </svg>
                    {markers} {texts} {adds}
                </div>
            </Panner>
            {empty}
        }
    };

    let u = f64::from(width.min(height)) / 1080.0;
    view! {
        <div
            class="tlx"
            class:tlx-single=plain
            class:tlx-anim=animate
            style=format!("--u:{u};width:{width}px;height:{height}px")
        >
            {body}
        </div>
    }
}

/// One step down in card text size.
const SMALLER: f64 = 0.85;

/// Makes tab cards tall enough for the longest words among them. Says whether the text has to be a
/// step smaller because the cards cannot grow that far.
pub(crate) fn fit_tab_cards<'a>(
    plan: &mut LayoutPlan,
    items: impl Iterator<Item = &'a Item> + Clone,
) -> bool {
    let u = plan.unit;
    let Some(width) = plan.slots.first().map(|s| s.text.w) else {
        return false;
    };
    let need = |step: f64| {
        let (title, body) = (32.0 * u * step, 24.0 * u * step);
        items
            .clone()
            .map(|i| {
                let year = if matches!(i.marker, Marker::Year) {
                    0.0
                } else {
                    35.0 * u
                };
                let titles = text_lines(&i.detail.title, width, title).clamp(1, 2);
                let words = text_lines(&i.text, width, body);
                year + titles as f64 * title * 1.15 + words as f64 * body * 1.3 + 6.0 * u
            })
            .fold(0.0, f64::max)
    };
    if plan.clone().fit_text(need(1.0)) {
        plan.fit_text(need(1.0));
        return false;
    }
    plan.fit_text(need(SMALLER));
    true
}

pub const CSS: &str = r#"
.tlx{position:absolute;left:0;top:0;pointer-events:none}
.tlx>*{pointer-events:auto}
.tlx-svg{pointer-events:none;position:absolute;left:0;top:0;overflow:visible}
.tlx-path{fill:none;stroke-linecap:round;stroke-linejoin:round}
.tlx-line{stroke:var(--muted);stroke-width:calc(var(--u)*4)}
.tlx-dotted{stroke:var(--muted);stroke-width:calc(var(--u)*5);stroke-dasharray:1 calc(var(--u)*14)}
.tlx-stem{stroke:var(--c,var(--accent));stroke-width:calc(var(--u)*4)}
.tlx-dot{fill:var(--c,var(--accent));stroke:none}
.tlx-link{stroke:var(--muted);stroke-width:calc(var(--u)*5)}
.tlx-road{stroke:var(--surface);stroke-width:calc(var(--u)*64)}
.tlx-road.tlx-fill{fill:var(--surface);stroke:none}
.tlx-centre{stroke:var(--muted);stroke-width:calc(var(--u)*4);stroke-dasharray:calc(var(--u)*18) calc(var(--u)*16)}
.tlx-marker{position:absolute;padding:0;border:0;display:block;overflow:hidden;box-shadow:none;z-index:2}
.tlx-text.tlx-tabcard{justify-content:flex-start;align-items:stretch;text-align:center;border-radius:calc(var(--u)*22px);
  padding-left:calc(var(--u)*14px);padding-right:calc(var(--u)*14px);padding-bottom:calc(var(--u)*14px)}
.tlx-pic-none{background:rgba(0,0,0,.14)}
.tlx-pic-none,.tlx-pic-empty{border-radius:calc(var(--u)*12px)}
.tlx-pic{position:relative;flex:1 1 0;min-height:calc(var(--u)*90px);margin-top:calc(var(--u)*14px);overflow:hidden;
  width:100%}
button.tlx-pic-empty{border:3px dashed currentColor;background:none;color:inherit;padding:8px;
  font-size:calc(var(--u)*20px)}
.tlx-face{position:absolute;left:0;top:0;width:100%;height:100%;display:flex;align-items:center;justify-content:center;overflow:hidden}
.tlx-face.tlx-pin-face{height:auto;aspect-ratio:1;border-radius:50%}
.tlx-face-in{width:100%;height:100%;display:flex;align-items:center;justify-content:center;font-weight:800;
  font-family:var(--font-heading);line-height:1}
.tlx-icon{width:56%;height:56%}
.tlx-img{width:100%;height:100%;object-fit:contain;display:block}
/* A picture in a marker is small enough to sit wholly inside the shape. */
.tlx-circle .tlx-img,.tlx-pin .tlx-img{width:68%;height:68%}
.tlx-hex .tlx-img{width:62%;height:62%}
.tlx-tab .tlx-img{width:50%;height:76%}
.tlx-year{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:100%;text-align:center}
.tlx-text{position:absolute;display:flex;flex-direction:column;overflow:hidden;background:none;border:0;padding:0;
  color:inherit;font-family:var(--font-body)}
.tlx-above{justify-content:flex-end;text-align:center;align-items:center}
.tlx-below{justify-content:flex-start;text-align:center;align-items:center}
.tlx-left{justify-content:center;text-align:right;align-items:flex-end}
.tlx-right{justify-content:center;text-align:left;align-items:flex-start}
.tlx-title{font-family:var(--font-heading);font-weight:700;font-size:var(--fs-card);line-height:1.15;
  display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;overflow-wrap:anywhere;flex:none}
.tlx-title.tl2-typing{-webkit-line-clamp:unset}
.tlx-body{font-size:var(--fs-text);line-height:1.3;margin-top:calc(var(--u)*6px)}
.tlx-yearline{font-size:var(--fs-label);font-weight:700;color:var(--label);margin-bottom:calc(var(--u)*4px)}
.tlx-selected{outline:calc(var(--u)*5px) solid var(--accent);outline-offset:calc(var(--u)*5px);z-index:5}
.tlx-marker.tlx-hover{filter:brightness(1.15)}
/* The text's slot is taller than the text: outline the words, not the slot. A card is its own box. */
.tlx-words{display:flex;flex-direction:column;align-items:inherit;max-width:100%;min-height:0}
.tlx-tabcard>.tlx-words{display:contents}
.tlx-text.tlx-selected:not(.tlx-tabcard){outline:none;overflow:visible}
.tlx-text.tlx-selected:not(.tlx-tabcard)>.tlx-words{outline:calc(var(--u)*5px) solid var(--accent);
  outline-offset:calc(var(--u)*5px)}
/* A tab card is drawn over its own year tab, so the tab stays on top without its own outline. */
.tlx-marker.tlx-tab{z-index:6;outline:none}
.tlx-text .tlx-field:empty::before{content:attr(data-placeholder);font-style:italic;font-weight:400}
.tlx-selected .tl2-field:hover,.tlx-selected.tl2-field:hover{background:color-mix(in srgb,var(--accent) 14%,transparent);cursor:text}
.tlx-media-add{margin-top:calc(var(--u)*10px);border:2px dashed var(--muted);background:none;border-radius:999px;
  padding:calc(var(--u)*6px) calc(var(--u)*16px);font-size:calc(var(--u)*18px);color:inherit}
.tlx-tb{position:absolute;transform:translateX(-50%);z-index:30}
.tlx-tb .tl2-toolbar{position:static;transform:none}
.tlx-add{position:absolute;transform:translate(-50%,-50%);width:max(calc(var(--u)*40px),calc(30 * var(--px,0px)));
  height:max(calc(var(--u)*40px),calc(30 * var(--px,0px)));
  border-radius:50%;border:2px solid var(--accent);background:var(--bg);color:var(--on-bg-accent);padding:0;
  font-size:max(calc(var(--u)*26px),calc(22 * var(--px,0px)))!important;line-height:1;z-index:6}
.tlx-first{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);border:3px dashed var(--accent);
  background:none;border-radius:20px;padding:24px 48px;font-size:30px;color:var(--label)}
.tlx-single .tlx-marker{background:var(--marker);color:var(--on-marker-accent)}
.tlx-single .tlx-marker.tlx-circle{border:2px solid color-mix(in srgb,var(--bg) 80%,var(--text))}
.tlx-single .tlx-marker.tlx-tab{background:var(--tint);color:var(--on-tint-accent)}
.tlx-single .tlx-text.tlx-tabcard{background:var(--card);color:var(--on-card);--label:var(--on-card-accent);
  border:2px solid color-mix(in srgb,var(--bg) 84%,var(--text))}
.tlx-anim .tlx-line,.tlx-anim .tlx-road:not(.tlx-fill){stroke-dasharray:var(--len);animation:tlx-draw .7s ease-out both}
.tlx-anim .tlx-dotted,.tlx-anim .tlx-fill,.tlx-anim .tlx-centre{animation:tlx-fade .6s ease-out both}
.tlx-anim .tlx-stem,.tlx-anim .tlx-dot,.tlx-anim .tlx-link{animation:tlx-fade .3s ease-out both;animation-delay:calc(.2s + var(--i)*.1s)}
.tlx-anim .tlx-marker{animation:tlx-pop .35s cubic-bezier(.2,1.4,.4,1) both;animation-delay:calc(.25s + var(--i)*.1s)}
.tlx-anim .tlx-text{animation:tlx-fade .4s ease-out both;animation-delay:calc(.45s + var(--i)*.1s)}
@keyframes tlx-draw{from{stroke-dashoffset:var(--len)}to{stroke-dashoffset:0}}
@keyframes tlx-fade{from{opacity:0}}
@keyframes tlx-pop{from{transform:scale(.2);opacity:0}}
@media (prefers-reduced-motion:reduce){.tlx-anim *{animation:none!important}}
"#;

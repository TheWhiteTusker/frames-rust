//! The right panel for the selection: how it looks (limited to the brand), then where it leads.

use super::{cards, frame::Dialog, slider, Pick, State};
use crate::dialogs::Modal;
use frames_core::{
    contrast_ratio, Ink, LayerShape, Link, PictureCorners, SlideElement, SlideKind, Table,
    TextStyle, Transition, ICON_IDS,
};
use frames_render::MarkerIcon;
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use uuid::Uuid;

fn change(state: State, id: Uuid, f: impl FnOnce(&mut SlideElement)) {
    state.on_slide(|s| {
        if let Some(e) = s.element_mut(id) {
            f(e);
        }
    });
}

pub(super) fn change_style(state: State, id: Uuid, f: impl Fn(&mut TextStyle)) {
    // The words of a card: that kind of text on every card.
    if let Some((_, field)) = state.card_text().filter(|c| c.0 == id) {
        state.on_slide(|s| {
            if let Some(block) = s.block_mut() {
                block.set_role_style(field, f, |_| {}, |_| {});
            }
        });
        return;
    }
    change(state, id, |e| {
        if let SlideKind::Text { style, .. } = &mut e.kind {
            f(style);
        }
    });
}

/// A drop-down of named values.
pub(super) fn choice<T: Copy + PartialEq + Send + Sync + 'static, S: AsRef<str> + 'static>(
    label: &'static str,
    options: Vec<(T, S)>,
    now: T,
    set: impl Fn(T) + 'static,
) -> impl IntoView {
    let rows = options
        .iter()
        .enumerate()
        .map(|(i, (value, words))| {
            view! { <option value=i.to_string() selected=*value == now>{words.as_ref().to_string()}</option> }
        })
        .collect_view();
    view! {
        <label class="sd-tool">
            {label}
            <select class="fx-input fx-select" on:change=move |e| {
                if let Some((value, _)) = event_target_value(&e)
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| options.get(i))
                {
                    set(*value);
                }
            }>{rows}</select>
        </label>
    }
}

pub(super) fn toggle(words: &'static str, on: bool, run: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="fx-btn fx-btn-sm" class:on=on aria-pressed=on.to_string() on:click=move |_| run()>
            {words}
        </button>
    }
}

/// The brand's colours. For words (`text`: what is behind them) there is also "Auto", which picks
/// a readable colour, and a colour that is hard to read there (under 4.5:1) is greyed.
pub(super) fn swatches(
    label: &'static str,
    inks: Vec<(Ink, String)>,
    now: Ink,
    text: Option<(String, String)>,
    set: impl Fn(Ink) + Clone + 'static,
) -> impl IntoView {
    swatches_plus(label, inks, now, text, set, None)
}

/// `swatches` with something first in the row (a shape's "No fill").
pub(super) fn swatches_plus(
    label: &'static str,
    inks: Vec<(Ink, String)>,
    now: Ink,
    text: Option<(String, String)>,
    set: impl Fn(Ink) + Clone + 'static,
    first: Option<AnyView>,
) -> impl IntoView {
    let auto = text.as_ref().map(|_| {
        let set = set.clone();
        view! {
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-auto"
                class:on=now == Ink::Auto
                aria-pressed=(now == Ink::Auto).to_string()
                title="Picks the most readable colour for what is behind"
                on:click=move |_| set(Ink::Auto)
            >
                "Auto"
            </button>
        }
    });
    let colours = inks
        .into_iter()
        .map(|(ink, hex)| {
            let on = ink == now;
            let hard = text
                .as_ref()
                .is_some_and(|(b, _)| contrast_ratio(&hex, b).is_none_or(|r| r < 4.5));
            let set = set.clone();
            let title = if hard {
                "Hard to read on this background".to_string()
            } else {
                hex.clone()
            };
            view! {
                <button
                    type="button"
                    class="sd-swatch"
                    class:on=on
                    style=format!("background:{hex}")
                    title=title
                    aria-label=hex.clone()
                    on:click=move |_| set(ink)
                ></button>
            }
        })
        .collect_view();
    view! {
        <span class="sd-tool sd-colours">
            <span class="sd-label">{label}</span>
            <span class="sd-swatches">{first} {auto} {colours}</span>
        </span>
    }
}

/// A value with a slider and its number beside it (which can be typed too).
fn slide_number(
    state: State,
    id: Uuid,
    label: &'static str,
    now: i64,
    max: i64,
    unit: &'static str,
    set: impl Fn(&mut SlideElement, i64) + Copy + 'static,
) -> impl IntoView {
    number_control(label, now, max, unit, move |to, again| {
        if again {
            state.on_slide_again(|s| {
                if let Some(e) = s.element_mut(id) {
                    set(e, to);
                }
            });
        } else {
            change(state, id, |e| set(e, to));
        }
    })
}

/// A slider with a typed number beside it. `apply(value, again)`: `again` is true for the moves of
/// a drag after the first, which are not undo steps of their own.
pub(super) fn number_control(
    label: &'static str,
    now: i64,
    max: i64,
    unit: &'static str,
    apply: impl Fn(i64, bool) + Copy + 'static,
) -> impl IntoView {
    let shown = RwSignal::new(now.clamp(0, max));
    // While a slider is dragged, only its first move is an undo step.
    let dragging = RwSignal::new(false);
    let commit = move |to: i64| {
        let to = to.clamp(0, max);
        shown.set(to);
        apply(to, false);
        dragging.set(false);
    };
    view! {
        <label class="sd-tool sd-slide-tool">
            {label}
            <span class="sd-slide-row">
                <input
                    type="range"
                    min="0"
                    max=max.to_string()
                    prop:value=move || shown.get().to_string()
                    on:input=move |e| {
                        if let Ok(to) = event_target_value(&e).parse::<i64>() {
                            let to = to.clamp(0, max);
                            shown.set(to);
                            if dragging.get_untracked() {
                                apply(to, true);
                            } else {
                                apply(to, false);
                                dragging.set(true);
                            }
                        }
                    }
                    on:change=move |_| dragging.set(false)
                />
                <input
                    class="fx-input sd-percent"
                    type="text"
                    inputmode="numeric"
                    maxlength="3"
                    aria-label=label
                    prop:value=move || shown.get().to_string()
                    on:change=move |e| {
                        let words = event_target_value(&e);
                        match words.trim().parse::<i64>() {
                            Ok(to) => commit(to),
                            Err(_) => shown.set(now.clamp(0, max)),
                        }
                    }
                />
                {unit}
            </span>
        </label>
    }
}

/// How see-through something is, 0 (solid) to 100 percent.
fn transparency(state: State, id: Uuid, now: u8) -> impl IntoView {
    slide_number(
        state,
        id,
        "Transparency",
        i64::from(now),
        100,
        "%",
        |e, v| e.transparency = v as u8,
    )
}

fn table_tools(state: State, id: Uuid, table: Table) -> impl IntoView {
    let (rows, cols, size) = (table.rows.len(), table.cols.len(), table.size);
    // A table of another shape keeps the words that still have a cell.
    let reshape = move |down: usize, across: usize| {
        let mut next = Table::new(down, across, size);
        for r in 0..next.rows.len().min(rows) {
            for c in 0..next.cols.len().min(cols) {
                if let (Some(from), Some(to)) = (table.cell(r, c), next.cell_mut(r, c)) {
                    to.text.clone_from(&from.text);
                    to.bold = from.bold;
                }
            }
        }
        change(state, id, |e| e.kind = SlideKind::Table(Box::new(next)));
    };
    let sizes = [18, 24, 28, 36, 48];
    let counts = |most: usize| {
        (1..=most)
            .map(|n| (n, ["1", "2", "3", "4", "5", "6", "7", "8"][n - 1]))
            .collect::<Vec<_>>()
    };
    let other = reshape.clone();
    let words = state.deck.with_untracked(|d| {
        let slide = d.slides.get(state.at.get_untracked())?;
        match &slide.element(id)?.kind {
            SlideKind::Table(t) => {
                serde_json::to_string(&t.cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>())
                    .ok()
            }
            _ => None,
        }
    });
    let edit = move |_| {
        state.draft.set(words.clone().unwrap_or_default());
        state.typing.set(Some(id));
    };
    view! {
        <button type="button" class="fx-btn fx-btn-sm" on:click=edit>
            "Edit words"
        </button>
        {choice("Rows", counts(8), rows, move |n| reshape(n, cols))}
        {choice("Columns", counts(6), cols, move |n| other(rows, n))}
        {choice(
            "Text size",
            sizes.iter().copied().zip(["Small", "Medium", "Large", "Larger", "Largest"]).collect(),
            size,
            move |v| {
                change(state, id, |e| {
                    if let SlideKind::Table(t) = &mut e.kind {
                        t.size = v;
                    }
                })
            },
        )}
    }
}

fn icon_tools(state: State, id: Uuid, icon: &str, ink: Ink) -> impl IntoView {
    let inks = state.deck.with_untracked(|d| d.theme.inks());
    let now = icon.to_string();
    let set_ink = move |v: Ink| {
        change(state, id, |e| {
            if let SlideKind::Icon { ink, .. } = &mut e.kind {
                *ink = v;
            }
        })
    };
    view! {
        <button type="button" class="fx-btn fx-btn-sm sd-icon-now" title="Change icon"
            on:click=move |_| state.showing.set(Some(Dialog::Icon(Some(id))))>
            <MarkerIcon id=now />
            "Change icon"
        </button>
        {swatches("Colour", inks, ink, None, set_ink)}
    }
}

/// A box of every icon, drawn. Picking one changes `target`, or puts a new icon on the slide.
pub(super) fn icon_picker(
    state: State,
    target: Option<Uuid>,
    close: Callback<()>,
) -> impl IntoView {
    let current = target.and_then(|id| {
        state.slide().and_then(|s| {
            s.elements
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| match &e.kind {
                    SlideKind::Icon { icon, .. } => Some(icon.clone()),
                    _ => None,
                })
        })
    });
    let pick = Callback::new(move |name: &'static str| {
        let icon = name.to_string();
        match target {
            Some(id) => change(state, id, |e| {
                if let SlideKind::Icon { icon: now, .. } = &mut e.kind {
                    *now = icon;
                }
            }),
            None => state.insert(
                SlideKind::Icon {
                    icon,
                    ink: Default::default(),
                },
                8.0,
                14.0,
            ),
        }
        close.run(());
    });
    view! {
        <Modal title="Choose an icon" on_close=close>
            {icon_grid(current, pick)}
        </Modal>
    }
}

/// Every bundled icon as a picture with its name; `current` is marked.
pub(super) fn icon_grid(current: Option<String>, pick: Callback<&'static str>) -> impl IntoView {
    let tiles = ICON_IDS
        .iter()
        .map(|&name| {
            let on = current.as_deref() == Some(name);
            view! {
                <button type="button" class="sd-icon-tile" class:on=on title=name
                    on:click=move |_| pick.run(name)>
                    <MarkerIcon id=name />
                    <span>{name}</span>
                </button>
            }
        })
        .collect_view();
    view! { <div class="sd-icons">{tiles}</div> }
}

fn picture_tools(state: State, e: &SlideElement) -> impl IntoView {
    let id = e.id;
    let first = if e.map.is_some() {
        view! {
            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.mapping.set(Some((id, None)))>
                "Edit map"
            </button>
        }
        .into_any()
    } else {
        view! {
            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.picking.set(Some(Pick::Replace(id)))>
                "Replace"
            </button>
        }
        .into_any()
    };
    let turn = slide_number(
        state,
        id,
        "Rotation",
        i64::from(e.rotate % 360),
        359,
        "°",
        |e, v| e.rotate = v as u16,
    );
    let corners = matches!(e.kind, SlideKind::Image { .. }).then(|| {
        let now = match e.corners {
            PictureCorners::Square => 0,
            _ => e.radius.unwrap_or(24),
        };
        slide_number(
            state,
            id,
            "Corner radius",
            i64::from(now),
            200,
            "px",
            |e, v| {
                e.radius = Some(v as u16);
                e.corners = if v == 0 {
                    PictureCorners::Square
                } else {
                    PictureCorners::Rounded
                };
            },
        )
    });
    view! {
        {first}
        {turn}
        {corners}
        {transparency(state, id, e.transparency)}
        {e.takes_touches().then(|| slider::add_touch_button(state))}
    }
}

fn shape_tools(state: State, e: &SlideElement, shape: LayerShape, ink: Ink) -> impl IntoView {
    let id = e.id;
    let inks = state.deck.with_untracked(|d| d.theme.inks());
    // A shape can have no fill at all (only its border); a line cannot.
    let no_fill = e.no_fill;
    let nothing = (shape != LayerShape::Line && e.sides < 3).then(|| {
        view! {
            <button
                type="button"
                class="sd-swatch sd-nofill"
                class:on=no_fill
                title="No fill"
                aria-label="No fill"
                aria-pressed=no_fill.to_string()
                on:click=move |_| change(state, id, |e| e.no_fill = true)
            ></button>
        }
        .into_any()
    });
    let colour = swatches_plus(
        "Colour",
        inks.clone(),
        if no_fill { Ink::Palette(255) } else { ink },
        None,
        move |v| {
            change(state, id, |e| {
                e.no_fill = false;
                if let SlideKind::Shape { ink, .. } = &mut e.kind {
                    *ink = v;
                }
            })
        },
        nothing,
    );
    if shape == LayerShape::Line {
        let (dashed, arrows) = (e.dashed, e.arrows);
        return view! {
            {colour}
            {choice("Weight", vec![(1, "Thin"), (0, "Medium"), (2, "Thick")], e.weight, move |v| {
                change(state, id, |e| e.weight = v)
            })}
            {toggle("Dashed", dashed, move || change(state, id, |e| e.dashed = !dashed))}
            {choice(
                "Arrows",
                vec![(0, "None"), (1, "Start"), (2, "End"), (3, "Both")],
                arrows,
                move |v| change(state, id, |e| e.arrows = v),
            )}
            {slide_number(state, id, "Rotation", i64::from(e.rotate % 360), 359, "°", |e, v| e.rotate = v as u16)}
            {transparency(state, id, e.transparency)}
        }
        .into_any();
    }
    let polygon = e.sides >= 3;
    let sides = (shape == LayerShape::Rect).then(|| {
        slide_number(
            state,
            id,
            "Sides",
            if polygon { i64::from(e.sides) } else { 4 },
            12,
            "",
            |e, v| {
                // Fewer than three is no shape; four is the rectangle itself.
                e.sides = if v < 3 || v == 4 { 0 } else { v as u8 };
            },
        )
    });
    let turn = slide_number(
        state,
        id,
        "Rotation",
        i64::from(e.rotate % 360),
        359,
        "°",
        |e, v| e.rotate = v as u16,
    );
    let corners = (shape == LayerShape::Rect && !polygon).then(|| {
        choice(
            "Corners",
            vec![
                (None, "Brand"),
                (Some(0), "Square"),
                (Some(999), "Pill"),
                (Some(16), "Soft"),
                (Some(48), "Round"),
            ],
            e.radius,
            move |v| change(state, id, |e| e.radius = v),
        )
    });
    let radius = (shape == LayerShape::Rect && !polygon).then(|| {
        slide_number(
            state,
            id,
            "Corner radius",
            i64::from(e.radius.unwrap_or(16)),
            200,
            "px",
            |e, v| e.radius = Some(v as u16),
        )
    });
    view! {
        {colour}
        {sides}
        {turn}
        {(!polygon).then(|| view! {
        {choice("Border", vec![(0, "None"), (1, "Thin"), (3, "Thick")], e.border, move |v| {
            change(state, id, |e| e.border = v)
        })}
        {swatches("Border colour", inks, e.border_ink, None, move |v| {
            change(state, id, |e| e.border_ink = v)
        })}
        })}
        {corners}
        {radius}
        {transparency(state, id, e.transparency)}
    }
    .into_any()
}

/// The "Link" section at the bottom of a panel: where the selection leads now, and the places it
/// can lead. Ctrl+K and the right-click row open this same list.
pub(super) fn link_tool(state: State, now: Option<Link>) -> impl IntoView {
    let name = state.deck.with_untracked(|d| now.map(|l| d.link_name(l)));
    let section = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if state.linking.get() {
            if let Some(el) = section.get() {
                el.scroll_into_view();
            }
        }
    });
    let rows = move || {
        let places = state.deck.with_untracked(|d| {
            d.slides
                .iter()
                .filter(|s| frames_core::SHOW_WELCOME_LOOP || !s.welcome_loop)
                .map(|s| Link::Slide(s.id))
                .chain([Link::Previous, Link::Next, Link::Back])
                .map(|l| (Some(l), d.link_name(l)))
                .chain(now.map(|_| (None, "Remove link".to_string())))
                .collect::<Vec<_>>()
        });
        let new = view! {
            <button type="button" class="sd-link-row" on:click=move |_| state.link_new_slide()>
                "New slide"
            </button>
        };
        let places = places
            .into_iter()
            .map(|(link, words)| {
                view! {
                    <button
                        type="button"
                        class="sd-link-row"
                        class:on=link.is_some() && link == now
                        on:click=move |_| state.set_link(link)
                    >
                        {words}
                    </button>
                }
            })
            .collect_view();
        view! {
            {new}
            {places}
        }
    };
    view! {
        <div class="sd-link" node_ref=section>
            <h3 class="fx-props-sub">"Link"</h3>
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-link-now"
                class:on=now.is_some()
                title="Link (Ctrl+K)"
                aria-expanded=move || state.linking.get().to_string()
                on:click=move |_| state.linking.update(|l| *l = !*l)
            >
                "🔗 " {name.unwrap_or_else(|| "No link".to_string())}
            </button>
            {move || state.linking.get().then(|| view! { <div class="sd-link-list">{rows()}</div> })}
        </div>
    }
}

/// The title of the panel for one selected element.
fn title_of(e: &SlideElement, video: bool) -> &'static str {
    match &e.kind {
        SlideKind::Text { .. } | SlideKind::Button { .. } => "Text",
        SlideKind::Shape {
            shape: LayerShape::Line,
            ..
        } => "Line",
        SlideKind::Shape { .. } => "Shape",
        SlideKind::Image { .. } if e.map.is_some() => "Map",
        SlideKind::Image { .. } if video => "Video",
        SlideKind::Image { .. } => "Picture",
        SlideKind::Logo => "Logo",
        SlideKind::Table(_) => "Table",
        SlideKind::Icon { .. } => "Icon",
        SlideKind::Slider { .. } => "Media slider",
        SlideKind::Qr { .. } => "QR code",
        SlideKind::Block(_) => "Smart block",
    }
}

/// With nothing selected: the slide itself (its background and how it comes on).
fn slide_controls(state: State, slide: &frames_core::Slide) -> AnyView {
    let remove = slide.background.is_some().then(|| {
        view! {
            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.on_slide(|s| s.background = None)>
                "Remove background"
            </button>
        }
    });
    let can_delete = state
        .deck
        .with_untracked(|d| d.can_delete(state.at.get_untracked()));
    let welcome = if state.in_welcome() {
        "Remove from welcome loop"
    } else {
        "Add to welcome loop"
    };
    view! {
        <h3 class="fx-props-sub">"This slide"</h3>
        <div class="fx-button-row">
            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.add()>
                "New slide"
            </button>
            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.duplicate()>
                "Duplicate slide"
            </button>
            <button type="button" class="fx-btn fx-btn-sm" disabled=!can_delete on:click=move |_| state.delete()>
                "Delete slide"
            </button>
            {frames_core::SHOW_WELCOME_LOOP
                .then(|| {
                    view! {
                        <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.toggle_welcome()>
                            {welcome}
                        </button>
                    }
                })}
        </div>
        <h3 class="fx-props-sub" id="sd-sec-background">"Background"</h3>
        <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.picking.set(Some(Pick::Background))>
            "Background picture"
        </button>
        {remove}
        <h3 class="fx-props-sub" id="sd-sec-transition">"Transition"</h3>
        {choice(
            "Comes on with",
            vec![
                (Transition::None, "Nothing"),
                (Transition::Fade, "Fade"),
                (Transition::Slide, "Slide"),
            ],
            slide.transition,
            move |v| state.transition(v),
        )}
    }
    .into_any()
}

/// The controls of one selected element, as they were on the toolbar.
fn element_controls(state: State, e: &SlideElement) -> AnyView {
    if matches!(e.kind, SlideKind::Text { .. }) {
        return super::words::controls(state, e).unwrap_or_else(|| ().into_any());
    }
    match &e.kind {
        SlideKind::Image { .. } | SlideKind::Logo => picture_tools(state, e).into_any(),
        SlideKind::Shape { shape, ink } => shape_tools(state, e, *shape, *ink).into_any(),
        SlideKind::Table(table) => table_tools(state, e.id, (**table).clone()).into_any(),
        SlideKind::Icon { icon, ink } => icon_tools(state, e.id, icon, *ink).into_any(),
        _ => ().into_any(),
    }
}

/// A section: its name, then the same actions as right-click. Its Link is the panel's bottom.
fn section_panel(state: State, items: Vec<Uuid>, name: String) -> AnyView {
    let rename = items.clone();
    view! {
        <label class="sd-tool">
            "Name"
            <input
                class="fx-input"
                maxlength="60"
                aria-label="Section name"
                prop:value=name
                on:change=move |e| state.rename_section(&rename, &event_target_value(&e))
            />
        </label>
        {super::selection_actions(state, super::panel_at())}
    }
    .into_any()
}

/// The right panel for the selection: a title, the controls, and "Link" at the bottom for what can
/// lead somewhere. With nothing selected it is the slide's.
pub(super) fn selection_panel(
    state: State,
    kinds: RwSignal<frames_render::MediaKinds>,
) -> impl IntoView {
    move || {
        let sel = state.sel.get();
        let Some(slide) = state.slide() else {
            return view! { <aside class="sd-panel sd-props" aria-label="Slide"></aside> }
                .into_any();
        };
        let card = state.card.get().is_some();
        // A card's words that are selected: their own Text panel, over the card's.
        let words = state
            .card
            .get()
            .and_then(|c| state.part_sel.get().filter(|p| p.0 == c))
            .and_then(|(id, field)| {
                super::words::card_controls(state, id, field).map(|body| (id, field, body))
            });
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| sel.contains(&e.id))
            .collect();
        let has_words = words.is_some();
        let (title, body, closable): (String, AnyView, bool) = if let Some((_, _, body)) = words {
            ("Text".into(), body, true)
        } else if card {
            // The card, then the smart block it belongs to: its own controls live here.
            let block = slide.block().map(|b| {
                view! {
                    <h3 class="fx-props-sub">"Smart block"</h3>
                    {cards::block_tools(state, b)}
                }
            });
            (
                "Card".into(),
                view! {
                    {cards::card_tools(state)}
                    {block}
                }
                .into_any(),
                true,
            )
        } else if let Some(name) = picked.iter().find_map(|e| e.section.clone()) {
            let items = state
                .deck
                .with_untracked(|d| d.section_items(state.at.get_untracked(), &sel));
            ("Section".into(), section_panel(state, items, name), true)
        } else {
            match picked.as_slice() {
                [] => ("Slide".into(), slide_controls(state, &slide), false),
                [one] => {
                    let video = matches!(one.kind, SlideKind::Image { media: Some(m) } if kinds.with(|k| k.is_video(m)));
                    (
                        title_of(one, video).into(),
                        element_controls(state, one),
                        true,
                    )
                }
                many => (
                    format!("{} selected", many.len()),
                    super::selection_actions(state, super::panel_at()).into_any(),
                    true,
                ),
            }
        };
        let link = state
            .link_target()
            .filter(|_| !has_words)
            .map(|now| link_tool(state, now));
        let close = closable.then(|| {
            view! {
                <button
                    type="button"
                    class="fx-icon-btn"
                    title="Close (Esc)"
                    aria-label="Close"
                    on:click=move |_| {
                        state.sel.set(Vec::new());
                        // Words of a card: back to the card; the card: closed.
                        if has_words {
                            state.finish_typing();
                            state.part_sel.set(None);
                        } else {
                            state.card.set(None);
                        }
                    }
                >
                    "×"
                </button>
            }
        });
        let label = title.clone();
        view! {
            <aside
                class="sd-panel sd-props"
                aria-label=label
                on:mousedown=move |e| {
                    // Using the panel while typing keeps the caret and the selection in the words
                    // (a box to type in is the exception).
                    let box_to_type_in = e
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|t| {
                            matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA")
                        });
                    let typing = state.typing.get_untracked().is_some()
                        || state.part.get_untracked().is_some();
                    if typing && !box_to_type_in {
                        e.prevent_default();
                    }
                }
            >
                <div class="sd-panel-head">
                    <h2 class="fx-props-title">{title}</h2>
                    {close}
                </div>
                {body}
                {link}
            </aside>
        }
        .into_any()
    }
}

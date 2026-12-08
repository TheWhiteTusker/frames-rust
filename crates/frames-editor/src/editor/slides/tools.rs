//! The toolbar under the menus: how the selected thing looks, limited to the brand.

use super::{cards, frame::Dialog, slider, Pick, State};
use crate::{dialogs::Modal, ui};
use frames_core::{
    contrast_ratio, Align, ButtonLook, ButtonShape, FontRole, Ink, LayerShape, Link, SlideElement,
    SlideKind, Spacing, Table, TextRole, TextSize, TextStyle, ICON_IDS,
};
use frames_render::MarkerIcon;
use leptos::prelude::*;
use uuid::Uuid;

fn change(state: State, id: Uuid, f: impl FnOnce(&mut SlideElement)) {
    state.on_slide(|s| {
        if let Some(e) = s.element_mut(id) {
            f(e);
        }
    });
}

fn change_style(state: State, id: Uuid, f: impl FnOnce(&mut TextStyle)) {
    change(state, id, |e| {
        if let SlideKind::Text { style, .. } = &mut e.kind {
            f(style);
        }
    });
}

/// A drop-down of named values.
pub(super) fn choice<T: Copy + PartialEq + Send + Sync + 'static>(
    label: &'static str,
    options: Vec<(T, &'static str)>,
    now: T,
    set: impl Fn(T) + 'static,
) -> impl IntoView {
    let rows = options
        .iter()
        .enumerate()
        .map(|(i, (value, words))| {
            view! { <option value=i.to_string() selected=*value == now>{*words}</option> }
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

/// The brand's colours, with "Auto". For words (`text`: what is behind them and the colour they
/// are drawn in) there is no "Auto": the colour in use is the one marked, and a colour that is
/// hard to read there says so when pointed at.
pub(super) fn swatches(
    label: &'static str,
    mut inks: Vec<(Ink, String)>,
    now: Ink,
    text: Option<(String, String)>,
    set: impl Fn(Ink) + Clone + 'static,
) -> impl IntoView {
    let auto = text.is_none().then(|| {
        let set = set.clone();
        toggle("Auto", now == Ink::Auto, move || set(Ink::Auto))
    });
    // The colour in use may be none of the brand's: it is then shown first.
    if let Some((_, used)) = &text {
        if !inks.iter().any(|(_, hex)| hex.eq_ignore_ascii_case(used)) {
            inks.insert(0, (Ink::Auto, used.clone()));
        }
    }
    let colours = inks
        .into_iter()
        .map(|(ink, hex)| {
            let on = match &text {
                Some((_, used)) => hex.eq_ignore_ascii_case(used),
                None => ink == now,
            };
            let hard = text
                .as_ref()
                .is_some_and(|(b, _)| contrast_ratio(&hex, b).is_none_or(|r| r < 4.5));
            let set = set.clone();
            let title = if hard {
                "Hard to read here".to_string()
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
    view! { <span class="sd-tool">{label} {auto} {colours}</span> }
}

fn percent(state: State, id: Uuid, now: u8) -> impl IntoView {
    choice(
        "See-through",
        vec![(0, "None"), (25, "25%"), (50, "50%"), (75, "75%")],
        now,
        move |v| change(state, id, |e| e.transparency = v),
    )
}

fn text_tools(state: State, e: &SlideElement, style: TextStyle) -> impl IntoView {
    let id = e.id;
    let Some((theme, behind)) = state.deck.with_untracked(|d| {
        let slide = d.slides.get(state.at.get_untracked())?;
        Some((d.theme.clone(), slide.behind(id, &d.theme)))
    }) else {
        return ().into_any();
    };
    let bold = style.bold.unwrap_or(false);
    // As the slide draws it: a step label left alone takes the accent where that reads.
    let label = matches!(
        e.kind,
        SlideKind::Text {
            role: TextRole::Label,
            ..
        }
    );
    let used = if label && theme.ink(style.ink).is_none() && behind == theme.background {
        theme.text_ink(Ink::Accent, &behind)
    } else {
        theme.picked_ink(style.ink, &behind)
    };
    view! {
        {choice(
            "Font",
            vec![(FontRole::Auto, "Auto"), (FontRole::Heading, "Heading"), (FontRole::Body, "Body")],
            style.font,
            move |v| change_style(state, id, |s| s.font = v),
        )}
        {choice(
            "Size",
            vec![(TextSize::S, "Small"), (TextSize::M, "Medium"), (TextSize::L, "Large")],
            style.size,
            move |v| change_style(state, id, |s| s.size = v),
        )}
        {swatches("Colour", theme.inks(), style.ink, Some((behind, used)), move |v| {
            change_style(state, id, |s| s.ink = v)
        })}
        <div class="sd-row">
            {toggle("B", bold, move || change_style(state, id, |s| s.bold = Some(!bold)))}
            {toggle("I", style.italic, move || change_style(state, id, |s| s.italic = !s.italic))}
        </div>
        {choice(
            "Align",
            vec![(Align::Left, "Left"), (Align::Center, "Centre"), (Align::Right, "Right")],
            style.align.unwrap_or(Align::Left),
            move |v| change_style(state, id, |s| s.align = Some(v)),
        )}
        {choice(
            "Spacing",
            vec![
                (Spacing::Tight, "Tight"),
                (Spacing::Normal, "Normal"),
                (Spacing::Wide, "Wide"),
                (Spacing::Wider, "Wider"),
            ],
            style.spacing,
            move |v| change_style(state, id, |s| s.spacing = v),
        )}
    }
    .into_any()
}

fn button_tools(state: State, id: Uuid, look: ButtonLook) -> impl IntoView {
    let inks = state.deck.with_untracked(|d| d.theme.inks());
    let set = move |to: ButtonLook| {
        change(state, id, |e| {
            if let SlideKind::Button { look, .. } = &mut e.kind {
                *look = to;
            }
        })
    };
    view! {
        {swatches("Colour", inks, look.fill, None, move |fill| set(ButtonLook { fill, ..look }))}
        {choice(
            "Shape",
            vec![
                (ButtonShape::Pill, "Pill"),
                (ButtonShape::Rounded, "Rounded"),
                (ButtonShape::Outline, "Outline"),
                (ButtonShape::Text, "Text only"),
            ],
            look.shape,
            move |shape| set(ButtonLook { shape, ..look }),
        )}
        {choice(
            "Text size",
            vec![(TextSize::S, "Small"), (TextSize::M, "Medium"), (TextSize::L, "Large")],
            look.size,
            move |size| set(ButtonLook { size, ..look }),
        )}
    }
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
            <button
                type="button"
                class="fx-btn fx-btn-sm"
                title="Turn a quarter"
                on:click=move |_| change(state, id, SlideElement::turn)
            >
                "Rotate ↻"
            </button>
        }
        .into_any()
    };
    view! {
        {first}
        {percent(state, id, e.transparency)}
        {e.takes_touches().then(|| slider::add_touch_button(state))}
    }
}

fn shape_tools(state: State, e: &SlideElement, shape: LayerShape, ink: Ink) -> impl IntoView {
    let id = e.id;
    let inks = state.deck.with_untracked(|d| d.theme.inks());
    let colour = swatches("Colour", inks.clone(), ink, None, move |v| {
        change(state, id, |e| {
            if let SlideKind::Shape { ink, .. } = &mut e.kind {
                *ink = v;
            }
        })
    });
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
        }
        .into_any();
    }
    let corners = (shape == LayerShape::Rect).then(|| {
        choice(
            "Corners",
            vec![
                (None, "Brand"),
                (Some(0), "Square"),
                (Some(16), "Soft"),
                (Some(48), "Round"),
            ],
            e.radius,
            move |v| change(state, id, |e| e.radius = v),
        )
    });
    view! {
        {colour}
        {choice("Border", vec![(0, "None"), (1, "Thin"), (3, "Thick")], e.border, move |v| {
            change(state, id, |e| e.border = v)
        })}
        {swatches("Border colour", inks, e.border_ink, None, move |v| {
            change(state, id, |e| e.border_ink = v)
        })}
        {corners}
        {percent(state, id, e.transparency)}
    }
    .into_any()
}

/// "Link" and the list under it.
pub(super) fn link_tool(state: State, now: Option<Link>) -> impl IntoView {
    let name = state.deck.with_untracked(|d| now.map(|l| d.link_name(l)));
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
        places
            .into_iter()
            .map(|(link, words)| {
                view! {
                    <button
                        type="button"
                        role="menuitem"
                        class:on=link.is_some() && link == now
                        on:click=move |_| state.set_link(link)
                    >
                        {words}
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <div class="fx-menu-wrap">
            <button
                type="button"
                class="fx-btn fx-btn-sm"
                class:on=now.is_some()
                title="Link (Ctrl+K)"
                aria-haspopup="menu"
                on:click=move |_| state.linking.update(|l| *l = !*l)
            >
                "🔗 " {name.unwrap_or_else(|| "Link".to_string())}
            </button>
            {move || {
                state
                    .linking
                    .get()
                    .then(|| {
                        let close = Callback::new(move |()| state.linking.set(false));
                        view! { <ui::Menu on_close=close>{rows()}</ui::Menu> }
                    })
            }}
        </div>
    }
}

/// The right panel for a selected text: how it looks, then where it leads.
pub(super) fn text_panel(state: State, id: Uuid) -> impl IntoView {
    let body = move || {
        let slide = state.slide()?;
        let e = slide.element(id)?;
        let SlideKind::Text { style, .. } = &e.kind else {
            return None;
        };
        let link = e.can_link().then(|| link_tool(state, e.link));
        Some(view! {
            {text_tools(state, e, *style)}
            {link}
        })
    };
    view! {
        <aside class="sd-panel sd-text" aria-label="Text">
            {super::slider::heading("Text", move || state.sel.set(Vec::new()))}
            {body}
        </aside>
    }
}

pub(super) fn toolbar(state: State) -> impl IntoView {
    move || {
        let Some(slide) = state.slide() else {
            return ().into_any();
        };
        let sel = state.sel.get();
        if state.card.get().is_some() {
            return cards::card_tools(state).into_any();
        }
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| sel.contains(&e.id))
            .collect();
        let e = match picked.as_slice() {
            [] => {
                let remove = slide.background.is_some().then(|| {
                    view! {
                        <button
                            type="button"
                            class="fx-btn fx-btn-sm"
                            on:click=move |_| state.on_slide(|s| s.background = None)
                        >
                            "Remove background"
                        </button>
                    }
                });
                return view! {
                    <button
                        type="button"
                        class="fx-btn fx-btn-sm"
                        on:click=move |_| state.picking.set(Some(Pick::Background))
                    >
                        "Background picture"
                    </button>
                    {remove}
                    {slide.block().map(|b| cards::block_tools(state, b))}
                }
                .into_any();
            }
            [one] => *one,
            many => {
                let link = state.link_target().map(|now| link_tool(state, now));
                let count = format!("{} selected", many.len());
                return view! {
                    <span>{count}</span>
                    {link}
                }
                .into_any();
            }
        };
        // A text's looks and link are in the right panel.
        if matches!(e.kind, SlideKind::Text { .. }) {
            return ().into_any();
        }
        if matches!(e.kind, SlideKind::Slider { .. }) {
            return slider::tools(state, e.id);
        }
        if e.takes_touches() {
            if let Some(bar) = slider::touch_tools(state, e.id) {
                return bar;
            }
        }
        let looks = match &e.kind {
            SlideKind::Image { .. } | SlideKind::Logo => picture_tools(state, e).into_any(),
            SlideKind::Shape { shape, ink } => shape_tools(state, e, *shape, *ink).into_any(),
            SlideKind::Button { look, .. } => button_tools(state, e.id, *look).into_any(),
            SlideKind::Table(table) => table_tools(state, e.id, (**table).clone()).into_any(),
            SlideKind::Icon { icon, ink } => icon_tools(state, e.id, icon, *ink).into_any(),
            _ => ().into_any(),
        };
        let link = e.can_link().then(|| link_tool(state, e.link));
        view! {
            {looks}
            {link}
        }
        .into_any()
    }
}

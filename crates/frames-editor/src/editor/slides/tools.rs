//! The toolbar under the menus: how the selected thing looks, limited to the brand.

use super::{cards, slider, Pick, State};
use crate::ui;
use frames_core::{
    contrast_ratio, Align, ButtonLook, ButtonShape, FontRole, Ink, LayerShape, Link, SlideElement,
    SlideKind, Spacing, TextSize, TextStyle,
};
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

/// The brand's colours. For words, one that cannot be read on `behind` is greyed out.
pub(super) fn swatches(
    label: &'static str,
    inks: Vec<(Ink, String)>,
    now: Ink,
    behind: Option<String>,
    set: impl Fn(Ink) + Clone + 'static,
) -> impl IntoView {
    let auto = {
        let set = set.clone();
        toggle("Auto", now == Ink::Auto, move || set(Ink::Auto))
    };
    let colours = inks
        .into_iter()
        .map(|(ink, hex)| {
            let hard = behind
                .as_deref()
                .is_some_and(|b| contrast_ratio(&hex, b).is_none_or(|r| r < 4.5));
            let set = set.clone();
            let title = if hard {
                "Too hard to read here".to_string()
            } else {
                hex.clone()
            };
            view! {
                <button
                    type="button"
                    class="sd-swatch"
                    class:on=ink == now
                    style=format!("background:{hex}")
                    title=title
                    aria-label=hex.clone()
                    disabled=hard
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
        {swatches("Colour", theme.inks(), style.ink, Some(behind), move |v| {
            change_style(state, id, |s| s.ink = v)
        })}
        {toggle("B", bold, move || change_style(state, id, |s| s.bold = Some(!bold)))}
        {toggle("I", style.italic, move || change_style(state, id, |s| s.italic = !s.italic))}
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
        if matches!(e.kind, SlideKind::Slider { .. }) {
            return slider::tools(state, e.id);
        }
        if e.takes_touches() {
            if let Some(bar) = slider::touch_tools(state, e.id) {
                return bar;
            }
        }
        let looks = match &e.kind {
            SlideKind::Text { style, .. } => text_tools(state, e, *style).into_any(),
            SlideKind::Image { .. } | SlideKind::Logo => picture_tools(state, e).into_any(),
            SlideKind::Shape { shape, ink } => shape_tools(state, e, *shape, *ink).into_any(),
            SlideKind::Button { look, .. } => button_tools(state, e.id, *look).into_any(),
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

//! The controls that follow the selection, all above the page. The toolbar has text formatting, and
//! the page's own settings when nothing is picked; `Options`, beside Edit | Preview, has the rest.
//! Only a touchpoint is set in a panel on the right.

use super::{
    geom::Edge,
    state::DEd,
    table::{self, Change},
    Target,
};
use crate::editor::toolbar::Drop;
use frames_core::{
    contrast_ratio, Align, Borders, Element, ElementKind, Ink, Motion, ShapeKind, Table,
    Transition, BUNDLED_FONTS,
};
use leptos::prelude::*;
use uuid::Uuid;

/// What the toolbar is showing controls for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Showing {
    Page,
    Text(Uuid),
    Shape(Uuid),
    Picture(Uuid),
    Video(Uuid),
    Logo(Uuid),
    Icon(Uuid),
    Table(Uuid),
    /// Its settings are all in the panel on the right.
    Touch(Uuid),
    Several,
}

/// A button that shows whether its setting is on.
fn toggle(
    words: &'static str,
    title: &'static str,
    class: &'static str,
    on: impl Fn() -> bool + Copy + Send + 'static,
    run: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class=format!("fx-tool {class}")
            class:on=on
            aria-pressed=move || on().to_string()
            title=title
            on:click=move |_| run()
        >
            {words}
        </button>
    }
}

/// The brand's colours, with a button for "no colour of its own" first. `behind` marks the ones
/// that would not read there as words.
#[component]
fn Swatches(
    ed: DEd,
    label: &'static str,
    #[prop(into)] current: Signal<Option<Ink>>,
    /// The words of the first button.
    unset: &'static str,
    #[prop(into)] behind: Signal<Option<String>>,
    on_pick: Callback<Option<Ink>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let swatches = move || {
        let inks = ed.frame.with_untracked(|f| f.theme.inks());
        let behind = behind.get_untracked();
        let rows = inks
            .into_iter()
            .enumerate()
            .map(|(n, (ink, hex))| {
                let faint = behind
                    .as_deref()
                    .and_then(|b| contrast_ratio(&hex, b))
                    .is_some_and(|r| r < 4.5);
                let name = match faint {
                    true => format!("Brand colour {}: hard to read here", n + 1),
                    false => format!("Brand colour {}", n + 1),
                };
                view! {
                    <button
                        type="button"
                        class="fx-ink"
                        class:dc-faint=faint
                        class:on=move || current.get() == Some(ink)
                        disabled=faint
                        style=format!("background:{hex}")
                        title=name.clone()
                        aria-label=name
                        on:click=move |_| on_pick.run(Some(ink))
                    ></button>
                }
            })
            .collect_view();
        view! {
            <crate::ui::Button on:click=move |_| on_pick.run(None)>{unset}</crate::ui::Button>
            <div class="fx-inks">{rows}</div>
        }
    };
    view! {
        <span class="fx-menu-wrap">
            <button type="button" class="fx-tool" aria-haspopup="dialog" on:click=move |_| open.update(|o| *o = !*o)>
                {format!("{label} ▾")}
            </button>
            {move || {
                open.get()
                    .then(|| {
                        view! {
                            <crate::ui::Popover label=label on_close=Callback::new(move |()| open.set(false))>
                                {swatches()}
                            </crate::ui::Popover>
                        }
                    })
            }}
        </span>
    }
}

/// A drop-down of whole numbers of pixels.
fn pixels(
    label: &'static str,
    list: &'static [u32],
    current: impl Fn() -> u32 + Copy + Send + Sync + 'static,
    set: Callback<u32>,
) -> impl IntoView {
    view! {
        <Drop
            label=Signal::derive(move || label.to_string())
            choices=Callback::new(move |()| {
                list.iter()
                    .map(|&v| {
                        let words = match v {
                            0 => "None".to_string(),
                            v => format!("{v} px"),
                        };
                        (words, current() == v, Callback::new(move |()| set.run(v)))
                    })
                    .collect()
            })
        />
    }
}

fn transparency(ed: DEd, element: Memo<Option<Element>>) -> impl IntoView {
    let value = move || {
        element
            .get()
            .map_or(0, |e| ((1.0 - e.opacity) * 100.0).round() as i32)
    };
    view! {
        <label class="dc-range" title="Transparency">
            <span>"Transparency"</span>
            <input
                type="range"
                min="0"
                max="90"
                step="5"
                prop:value=move || value().to_string()
                on:input=move |e| {
                    if let Ok(t) = event_target_value(&e).parse::<f32>() {
                        ed.edit_selected("opacity", |el| el.opacity = 1.0 - t / 100.0);
                    }
                }
            />
        </label>
    }
}

fn text_tools(ed: DEd, id: Uuid) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let kind = move || element.get().map(|e| e.kind);
    macro_rules! read {
        ($field:ident, $or:expr) => {
            move || match kind() {
                Some(ElementKind::Text { $field, .. }) => $field,
                _ => $or,
            }
        };
    }
    let size = read!(size, 0);
    let bold = read!(bold, false);
    let italic = read!(italic, false);
    let align = read!(align, Align::Left);
    let heading = read!(heading, false);
    let spacing = read!(line_spacing, 1.15);
    let font = read!(font, None);
    let ink = read!(ink, None);
    let (heading_font, body_font) = ed
        .frame
        .with_untracked(|f| (f.theme.heading_font.clone(), f.theme.body_font.clone()));
    let change = move |key: &'static str, f: &dyn Fn(&mut ElementKind)| {
        ed.edit_selected(key, |e| f(&mut e.kind));
    };
    let set_size = move |to: u32| {
        change("size", &|k| {
            if let ElementKind::Text { size, .. } = k {
                *size = to.clamp(8, 600);
            }
        })
    };
    let current_font = move || match font() {
        Some(f) => f,
        None if heading() => "heading".to_string(),
        None => "body".to_string(),
    };
    let options = [
        (
            "heading".to_string(),
            format!("Brand heading ({heading_font})"),
        ),
        ("body".to_string(), format!("Brand body ({body_font})")),
    ]
    .into_iter()
    .chain(BUNDLED_FONTS.iter().map(|f| (f.to_string(), f.to_string())))
    .map(|(value, words)| {
        let mine = value.clone();
        view! {
            <option value=value selected=move || current_font() == mine>{words}</option>
        }
    })
    .collect_view();
    let behind = Signal::derive(move || {
        ed.page_with(|f, p| {
            let at = p.elements.iter().position(|e| e.id == id)?;
            p.colour_behind(at, &f.theme)
        })
    });
    let aligns = [
        (Align::Left, "⇤", "Align left (Ctrl+Shift+L)"),
        (Align::Center, "↔", "Align centre (Ctrl+Shift+E)"),
        (Align::Right, "⇥", "Align right (Ctrl+Shift+R)"),
    ]
    .into_iter()
    .map(|(to, words, title)| {
        toggle(
            words,
            title,
            "",
            move || align() == to,
            move || {
                change("", &|k| {
                    if let ElementKind::Text { align, .. } = k {
                        *align = to;
                    }
                })
            },
        )
    })
    .collect_view();
    view! {
        <select
            class="fx-tool dc-font"
            aria-label="Font"
            title="Font"
            on:change=move |e| {
                let to = event_target_value(&e);
                change(
                    "",
                    &|k| {
                        if let ElementKind::Text { font, heading, .. } = k {
                            match to.as_str() {
                                "heading" | "body" => {
                                    *font = None;
                                    *heading = to == "heading";
                                }
                                name => *font = Some(name.to_string()),
                            }
                        }
                    },
                );
            }
        >
            {options}
        </select>
        <span class="fx-tool-group" role="group" aria-label="Size">
            <button type="button" class="fx-tool" title="Smaller (Ctrl+Shift+,)" on:click=move |_| set_size(size().saturating_sub(4))>
                "−"
            </button>
            <input
                class="fx-tool dc-size"
                type="number"
                aria-label="Size"
                title="Size"
                min="8"
                max="600"
                prop:value=move || size().to_string()
                on:change=move |e| {
                    if let Ok(v) = event_target_value(&e).trim().parse() {
                        set_size(v);
                    }
                }
            />
            <button type="button" class="fx-tool" title="Bigger (Ctrl+Shift+.)" on:click=move |_| set_size(size() + 4)>
                "+"
            </button>
        </span>
        {toggle("B", "Bold (Ctrl+B)", "fx-tool-bold", bold, move || {
            change("", &|k| {
                if let ElementKind::Text { bold, .. } = k {
                    *bold = !*bold;
                }
            })
        })}
        {toggle("I", "Italic (Ctrl+I)", "fx-tool-italic", italic, move || {
            change("", &|k| {
                if let ElementKind::Text { italic, .. } = k {
                    *italic = !*italic;
                }
            })
        })}
        <span class="fx-tool-group" role="group" aria-label="Alignment">{aligns}</span>
        <Swatches
            ed
            label="Colour"
            current=Signal::derive(ink)
            unset="Automatic"
            behind
            on_pick=Callback::new(move |to: Option<Ink>| {
                change(
                    "",
                    &|k| {
                        if let ElementKind::Text { ink, color, .. } = k {
                            *ink = to;
                            *color = None;
                        }
                    },
                )
            })
        />
        <Drop
            label=Signal::derive(|| "Spacing".to_string())
            choices=Callback::new(move |()| {
                [0.9f32, 1.0, 1.15, 1.35, 1.5, 2.0]
                    .into_iter()
                    .map(|to| {
                        let on = (spacing() - to).abs() < 0.01;
                        let run = Callback::new(move |()| {
                            change(
                                "",
                                &|k| {
                                    if let ElementKind::Text { line_spacing, .. } = k {
                                        *line_spacing = to;
                                    }
                                },
                            )
                        });
                        (format!("{to}"), on, run)
                    })
                    .collect()
            })
        />
    }
    .into_any()
}

fn table_tools(ed: DEd, id: Uuid) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let table = move || match element.get().map(|e| e.kind) {
        Some(ElementKind::Table { table }) => table,
        _ => Table::default(),
    };
    let button = |words: &'static str, run: Callback<()>| {
        view! {
            <button type="button" class="fx-btn fx-btn-small" on:click=move |_| run.run(())>
                {words}
            </button>
        }
    };
    let act = move |what: Change| Callback::new(move |()| table::change(ed, id, what));
    let merged = move || {
        let t = table();
        ed.cell.get().is_some_and(|p| {
            let (r, c) = p.anchor;
            p.anchor == p.end && t.cell(r, c).is_some_and(|x| x.across > 1 || x.down > 1)
        })
    };
    let fill = Signal::derive(move || {
        let (t, picked) = (table(), ed.cell.get());
        let (r, c) = picked.map_or((0, 0), |p| p.anchor);
        t.cell(r, c).and_then(|x| x.ink)
    });
    let pick_fill = Callback::new(move |to: Option<Ink>| {
        table::each_picked(ed, id, move |cell| {
            cell.ink = to;
            cell.fill.clear();
            cell.color = None;
        })
    });
    let border = Signal::derive(move || table().border_ink);
    let pick_border = Callback::new(move |to: Option<Ink>| {
        table::edit(ed, id, move |t| {
            t.border_ink = to;
            t.border_color.clear();
        })
    });
    let borders = Callback::new(move |()| {
        let now = table().borders;
        [
            (Borders::All, "All borders"),
            (Borders::Outer, "Outer border"),
            (Borders::None, "No borders"),
        ]
        .into_iter()
        .map(|(to, words)| {
            let run = Callback::new(move |()| table::edit(ed, id, move |t| t.borders = to));
            (words.to_string(), now == to, run)
        })
        .collect()
    });
    let widths = Callback::new(move |()| {
        let now = table().border_width;
        [1u32, 2, 4, 8]
            .into_iter()
            .map(|to| {
                let run =
                    Callback::new(move |()| table::edit(ed, id, move |t| t.border_width = to));
                (format!("{to} px"), now == to, run)
            })
            .collect()
    });
    let aligns = Callback::new(move |()| {
        [
            (Align::Left, "Left"),
            (Align::Center, "Centre"),
            (Align::Right, "Right"),
        ]
        .into_iter()
        .map(|(to, words)| {
            let run =
                Callback::new(move |()| table::each_picked(ed, id, move |cell| cell.align = to));
            (words.to_string(), false, run)
        })
        .collect()
    });
    view! {
        {button("Row above", act(Change::RowAbove))}
        {button("Row below", act(Change::RowBelow))}
        {button("Column left", act(Change::ColumnLeft))}
        {button("Column right", act(Change::ColumnRight))}
        {button("Delete row", act(Change::DeleteRow))}
        {button("Delete column", act(Change::DeleteColumn))}
        {move || match merged() {
            true => button("Unmerge", act(Change::Unmerge)).into_any(),
            false => view! {
                <button
                    type="button"
                    class="fx-btn fx-btn-small"
                    title="Shift-click a second cell, then merge"
                    disabled=move || ed.cell.get().is_none_or(|p| p.anchor == p.end)
                    on:click=move |_| table::change(ed, id, Change::Merge)
                >
                    "Merge cells"
                </button>
            }
            .into_any(),
        }}
        <Swatches
            ed
            label="Cell fill"
            current=fill
            unset="No fill"
            behind=Signal::derive(|| None::<String>)
            on_pick=pick_fill
        />
        <Drop label=Signal::derive(|| "Borders".to_string()) choices=borders />
        <Swatches
            ed
            label="Border colour"
            current=border
            unset="Text colour"
            behind=Signal::derive(|| None::<String>)
            on_pick=pick_border
        />
        <Drop label=Signal::derive(|| "Border width".to_string()) choices=widths />
        <Drop label=Signal::derive(|| "Align text".to_string()) choices=aligns />
        {transparency(ed, element)}
    }
    .into_any()
}

fn icon_tools(ed: DEd, id: Uuid) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let current = Signal::derive(move || match element.get().map(|e| e.kind) {
        Some(ElementKind::Icon { ink, .. }) => ink,
        _ => None,
    });
    let pick = Callback::new(move |to: Option<Ink>| {
        ed.edit_selected("", |e| {
            if let ElementKind::Icon { ink, .. } = &mut e.kind {
                *ink = to;
            }
        })
    });
    view! {
        <Swatches
            ed
            label="Colour"
            current
            unset="Brand accent"
            behind=Signal::derive(|| None::<String>)
            on_pick=pick
        />
        {transparency(ed, element)}
    }
    .into_any()
}

fn shape_tools(ed: DEd, id: Uuid) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let read = move || match element.get().map(|e| e.kind) {
        Some(ElementKind::Shape {
            shape,
            ink,
            hollow,
            radius,
            weight,
            border_ink,
            ..
        }) => (shape, ink, hollow, radius, weight, border_ink),
        _ => (ShapeKind::Rect, None, false, 0, 0, None),
    };
    let line = matches!(read_now(ed, id), Some(ShapeKind::Line | ShapeKind::Arrow));
    let rect = matches!(read_now(ed, id), Some(ShapeKind::Rect));
    let change = move |f: &dyn Fn(&mut ElementKind)| ed.edit_selected("", |e| f(&mut e.kind));
    let nothing_behind = Signal::derive(|| None::<String>);
    let fill = view! {
        <Swatches
            ed
            label=if line { "Colour" } else { "Fill" }
            current=Signal::derive(move || read().1)
            unset="Brand accent"
            behind=nothing_behind
            on_pick=Callback::new(move |to: Option<Ink>| {
                change(
                    &|k| {
                        if let ElementKind::Shape { ink, hollow, fill, .. } = k {
                            *ink = to;
                            *hollow = false;
                            fill.clear();
                        }
                    },
                )
            })
        />
    };
    let set_weight = Callback::new(move |to: u32| {
        change(&|k| {
            if let ElementKind::Shape { weight, .. } = k {
                *weight = to;
            }
        })
    });
    if line {
        return view! {
            {fill}
            {pixels("Thickness", &[2, 4, 8, 12, 20, 32], move || read().4, set_weight)}
        }
        .into_any();
    }
    view! {
        {fill}
        {toggle("No fill", "Show only the border", "", move || read().2, move || {
            change(&|k| {
                if let ElementKind::Shape { hollow, weight, .. } = k {
                    *hollow = !*hollow;
                    // Something has to show.
                    if *hollow && *weight == 0 {
                        *weight = 4;
                    }
                }
            })
        })}
        {pixels("Border", &[0, 2, 4, 8, 16, 32], move || read().4, set_weight)}
        <Show when=move || { read().4 > 0 }>
            <Swatches
                ed
                label="Border colour"
                current=Signal::derive(move || read().5)
                unset="Text colour"
                behind=nothing_behind
                on_pick=Callback::new(move |to: Option<Ink>| {
                    change(
                        &|k| {
                            if let ElementKind::Shape { border_ink, .. } = k {
                                *border_ink = to;
                            }
                        },
                    )
                })
            />
        </Show>
        {rect
            .then(|| {
                pixels(
                    "Corner radius",
                    &[0, 8, 16, 32, 64, 128],
                    move || read().3,
                    Callback::new(move |to| {
                        change(
                            &|k| {
                                if let ElementKind::Shape { radius, .. } = k {
                                    *radius = to;
                                }
                            },
                        )
                    }),
                )
            })}
    }
    .into_any()
}

fn read_now(ed: DEd, id: Uuid) -> Option<ShapeKind> {
    ed.page_now(|_, p| match super::ops::find(p, id).map(|e| &e.kind) {
        Some(ElementKind::Shape { shape, .. }) => Some(*shape),
        _ => None,
    })
}

fn picture_tools(ed: DEd, id: Uuid, picking: RwSignal<Option<Target>>) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let read = move || match element.get().map(|e| e.kind) {
        Some(ElementKind::Image {
            media,
            radius,
            round,
            fill_frame,
        }) => (media, radius, round, fill_frame),
        _ => (None, 0, false, false),
    };
    let change = move |f: &dyn Fn(&mut ElementKind)| ed.edit_selected("", |e| f(&mut e.kind));
    view! {
        <button type="button" class="fx-tool" on:click=move |_| picking.set(Some(Target::Element(id)))>
            {move || if read().0.is_some() { "Change picture" } else { "Choose picture" }}
        </button>
        <button
            type="button"
            class="fx-tool"
            title="Turn 90° clockwise"
            on:click=move |_| ed.edit_selected("", |e| e.rotation = (e.rotation + 90.0) % 360.0)
        >
            "Rotate ↻"
        </button>
        <span class="fx-tool-group" role="group" aria-label="How the picture fits">
            {toggle("Fit", "Show the whole picture", "", move || !read().3, move || {
                change(&|k| {
                    if let ElementKind::Image { fill_frame, .. } = k {
                        *fill_frame = false;
                    }
                })
            })}
            {toggle("Fill frame", "Fill the frame; the picture's edges are cut off", "", move || read().3, move || {
                change(&|k| {
                    if let ElementKind::Image { fill_frame, .. } = k {
                        *fill_frame = true;
                    }
                })
            })}
        </span>
        {toggle("Round", "Cut to a circle", "", move || read().2, move || {
            change(&|k| {
                if let ElementKind::Image { round, .. } = k {
                    *round = !*round;
                }
            })
        })}
        {pixels(
            "Corner radius",
            &[0, 8, 16, 32, 64, 128],
            move || read().1,
            Callback::new(move |to| {
                change(&|k| {
                    if let ElementKind::Image { radius, .. } = k {
                        *radius = to;
                    }
                })
            }),
        )}
        {transparency(ed, element)}
    }
    .into_any()
}

fn video_tools(ed: DEd, id: Uuid, picking: RwSignal<Option<Target>>) -> AnyView {
    let element = Memo::new(move |_| ed.element(id));
    let looped = move || {
        element
            .get()
            .is_some_and(|e| matches!(e.kind, ElementKind::Video { looped: true, .. }))
    };
    view! {
        <button type="button" class="fx-tool" on:click=move |_| picking.set(Some(Target::Element(id)))>
            "Change video"
        </button>
        {toggle("Loop", "Start again when it ends", "", looped, move || {
            ed.edit_selected("", |e| {
                if let ElementKind::Video { looped, .. } = &mut e.kind {
                    *looped = !*looped;
                }
            })
        })}
        {transparency(ed, element)}
    }
    .into_any()
}

fn several_tools(ed: DEd) -> AnyView {
    let grouped = move || {
        let ids = ed.sel.get();
        ed.page_with(|_, p| super::ops::is_one_group(p, &ids))
    };
    let aligns = Callback::new(move |()| {
        [
            ("Left (Alt+A)", Edge::Left),
            ("Centre (Alt+H)", Edge::Centre),
            ("Right (Alt+D)", Edge::Right),
            ("Top (Alt+W)", Edge::Top),
            ("Middle (Alt+V)", Edge::Middle),
            ("Bottom (Alt+S)", Edge::Bottom),
        ]
        .into_iter()
        .map(|(words, edge)| {
            (
                words.to_string(),
                false,
                Callback::new(move |()| ed.align(edge)),
            )
        })
        .collect()
    });
    let spreads = Callback::new(move |()| {
        [
            ("Across (Alt+Shift+H)", true),
            ("Down (Alt+Shift+V)", false),
        ]
        .into_iter()
        .map(|(words, across)| {
            (
                words.to_string(),
                false,
                Callback::new(move |()| ed.distribute(across)),
            )
        })
        .collect()
    });
    view! {
        <span class="fx-hint">{move || format!("{} selected", ed.sel.with(Vec::len))}</span>
        <Drop label=Signal::derive(|| "Align".to_string()) choices=aligns />
        <Drop
            label=Signal::derive(|| "Distribute".to_string())
            title="Space three or more evenly"
            choices=spreads
        />
        <Show
            when=grouped
            fallback=move || {
                view! {
                    <button type="button" class="fx-tool" title="Group (Ctrl+G)" on:click=move |_| ed.group()>
                        "Group"
                    </button>
                }
            }
        >
            <button type="button" class="fx-tool" title="Ungroup (Ctrl+Shift+G)" on:click=move |_| ed.ungroup()>
                "Ungroup"
            </button>
        </Show>
    }
    .into_any()
}

fn page_tools(ed: DEd, picking: RwSignal<Option<Target>>) -> AnyView {
    let ink = Signal::derive(move || ed.page_with(|_, p| p.background_ink));
    let picture = move || ed.page_with(|_, p| p.background_media);
    view! {
        <Swatches
            ed
            label="Background"
            current=ink
            unset="Brand background"
            behind=Signal::derive(|| None::<String>)
            on_pick=Callback::new(move |to: Option<Ink>| {
                ed.edit_page(
                    "",
                    |p| {
                        p.background_ink = to;
                        p.background = None;
                    },
                )
            })
        />
        <button type="button" class="fx-tool" on:click=move |_| picking.set(Some(Target::Background))>
            {move || if picture().is_some() { "Replace background picture" } else { "Background picture or video" }}
        </button>
        <Show when=move || picture().is_some()>
            <button
                type="button"
                class="fx-tool"
                on:click=move |_| ed.edit_page("", |p| p.background_media = None)
            >
                "Remove background picture"
            </button>
        </Show>
        {transition(ed)}
        <span class="fx-hint">"Add things from the panels on the left."</span>
    }
    .into_any()
}

/// How the selection comes in when its page appears on a screen.
fn animation(ed: DEd) -> impl IntoView {
    let now = move || ed.selected().first().map_or(Motion::None, |e| e.enter);
    let words = |m: Motion| match m {
        Motion::None => "None",
        Motion::Fade => "Fade",
        Motion::Slide => "Slide",
        Motion::Zoom => "Zoom in",
    };
    view! {
        <Drop
            label=Signal::derive(move || format!("Animation: {}", words(now())))
            title="How it comes in on the screen; see it in Preview"
            choices=Callback::new(move |()| {
                [Motion::None, Motion::Fade, Motion::Slide, Motion::Zoom]
                    .into_iter()
                    .map(|to| {
                        let run = Callback::new(move |()| ed.edit_selected("", |e| e.enter = to));
                        (words(to).to_string(), now() == to, run)
                    })
                    .collect()
            })
        />
    }
}

/// How a page takes over from the one before it.
fn transition(ed: DEd) -> impl IntoView {
    let now = move || ed.page_with(|_, p| p.transition);
    let words = |t: Transition| match t {
        Transition::None => "None",
        Transition::Fade => "Fade",
        Transition::Slide => "Slide",
    };
    view! {
        <Drop
            label=Signal::derive(move || format!("Page transition: {}", words(now())))
            title="How this page comes in on the screen; see it in Preview"
            choices=Callback::new(move |()| {
                [Transition::None, Transition::Fade, Transition::Slide]
                    .into_iter()
                    .map(|to| {
                        let run = Callback::new(move |()| ed.edit_page("", |p| p.transition = to));
                        (words(to).to_string(), now() == to, run)
                    })
                    .collect()
            })
        />
    }
}

fn showing(ed: DEd) -> Memo<Showing> {
    Memo::new(move |_| {
        let selected = ed.selected();
        match selected.as_slice() {
            [] => Showing::Page,
            [e] => match e.kind {
                ElementKind::Text { .. } => Showing::Text(e.id),
                ElementKind::Shape { .. } => Showing::Shape(e.id),
                ElementKind::Image { .. } => Showing::Picture(e.id),
                ElementKind::Video { .. } => Showing::Video(e.id),
                ElementKind::Logo => Showing::Logo(e.id),
                ElementKind::Icon { .. } => Showing::Icon(e.id),
                ElementKind::Table { .. } => Showing::Table(e.id),
                ElementKind::Touch(_) => Showing::Touch(e.id),
            },
            _ => Showing::Several,
        }
    })
}

#[component]
pub fn Toolbar(ed: DEd, picking: RwSignal<Option<Target>>) -> impl IntoView {
    let showing = showing(ed);
    let tools = move || match showing.get() {
        Showing::Page => page_tools(ed, picking),
        Showing::Text(id) => text_tools(ed, id),
        _ => ().into_any(),
    };
    view! {
        <div class="fx-toolbar dc-toolbar" role="toolbar" aria-label="Text and page settings">
            {tools}
        </div>
    }
}

/// The settings of what is selected, beside Edit | Preview.
#[component]
pub fn Options(ed: DEd, picking: RwSignal<Option<Target>>) -> impl IntoView {
    let showing = showing(ed);
    move || {
        let tools = match showing.get() {
            Showing::Page | Showing::Touch(_) => return ().into_any(),
            // Its formatting is in the toolbar below.
            Showing::Text(_) => ().into_any(),
            Showing::Shape(id) => shape_tools(ed, id),
            Showing::Picture(id) => picture_tools(ed, id, picking),
            Showing::Video(id) => video_tools(ed, id, picking),
            Showing::Logo(id) => transparency(ed, Memo::new(move |_| ed.element(id))).into_any(),
            Showing::Icon(id) => icon_tools(ed, id),
            Showing::Table(id) => table_tools(ed, id),
            Showing::Several => several_tools(ed),
        };
        view! { {tools} {animation(ed)} }.into_any()
    }
}

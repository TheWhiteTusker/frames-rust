//! The toolbar above the canvas: how the selected thing looks, limited to the brand. It shows
//! only while something is selected. What can be done to it is on the floating bar.

use super::{
    model::{self, ScreenKey},
    state::{Editor, Sel},
    CanvasUi,
};
use frames_core::{
    Align, FontRole, Ink, LayerItem, LayerKind, LayerShape, MainView, PictureFocus, ShowKind,
    ShowcaseStyle, Spacing, TextSize, TextStyle, Touch, TouchSize, TouchStyle, ICON_IDS,
};
use frames_render::{Field, NodePath, ScreenText};
use leptos::prelude::*;
use uuid::Uuid;

/// What the toolbar is showing controls for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Showing {
    Typing(NodePath),
    Layer(Uuid),
    Card(Uuid),
    Media(Uuid, usize),
    Nothing,
}

/// One line of a drop-down: its words, whether it is the current choice, and what it does.
type Choice = (String, bool, Callback<()>);

/// A button that opens a list of choices under it.
#[component]
pub(super) fn Drop(
    #[prop(into)] label: Signal<String>,
    #[prop(optional)] title: &'static str,
    choices: Callback<(), Vec<Choice>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let title = (!title.is_empty()).then_some(title);
    view! {
        <span class="fx-menu-wrap">
            <button
                type="button"
                class="fx-tool"
                title=title
                aria-haspopup="menu"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                {move || label.get()}
                " ▾"
            </button>
            {move || {
                open.get()
                    .then(|| {
                        let rows = choices
                            .run(())
                            .into_iter()
                            .map(|(words, on, run)| {
                                view! {
                                    <button
                                        type="button"
                                        role="menuitemradio"
                                        aria-checked=on.to_string()
                                        class:fx-checked=on
                                        on:click=move |_| {
                                            open.set(false);
                                            run.run(());
                                        }
                                    >
                                        {words}
                                    </button>
                                }
                            })
                            .collect_view();
                        view! {
                            <crate::ui::Menu on_close=Callback::new(move |()| open.set(false))>
                                {rows}
                            </crate::ui::Menu>
                        }
                    })
            }}
        </span>
    }
}

fn tool(words: &'static str, title: &'static str, run: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="fx-tool" title=title aria-label=title on:click=move |_| run()>
            {words}
        </button>
    }
}

/// The brand's colours to choose from. Those that would not read are greyed out.
#[component]
fn Colours(
    ed: Editor,
    label: &'static str,
    #[prop(into)] current: Signal<Ink>,
    set: Callback<Ink>,
    /// Which colours can be chosen; all of them when not given.
    #[prop(optional)]
    reads: Option<Callback<Ink, bool>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let swatches = move || {
        let inks = ed.frame.with_untracked(|f| f.theme.inks());
        let rows = inks
            .into_iter()
            .enumerate()
            .map(|(n, (ink, hex))| {
                let off = reads.is_some_and(|r| !r.run(ink));
                let name = format!("Brand colour {}", n + 1);
                let title = if off {
                    "Too hard to read here".to_string()
                } else {
                    name.clone()
                };
                view! {
                    <button
                        type="button"
                        class="fx-ink"
                        class:on=move || current.get() == ink
                        style=format!("background:{hex}")
                        title=title
                        aria-label=name
                        disabled=off
                        on:click=move |_| set.run(ink)
                    ></button>
                }
            })
            .collect_view();
        view! {
            <crate::ui::Button on:click=move |_| set.run(Ink::Auto)>"Automatic"</crate::ui::Button>
            <div class="fx-inks">{rows}</div>
        }
    };
    view! {
        <span class="fx-menu-wrap">
            <button
                type="button"
                class="fx-tool"
                aria-haspopup="dialog"
                on:click=move |_| open.update(|o| *o = !*o)
            >
                {label}
                " ▾"
            </button>
            {move || {
                open.get()
                    .then(|| {
                        view! {
                            <crate::ui::Popover
                                label=label
                                on_close=Callback::new(move |()| open.set(false))
                            >
                                {swatches()}
                            </crate::ui::Popover>
                        }
                    })
            }}
        </span>
    }
}

/// A drop-down of fixed values: `now` reads the current one, `set` saves the chosen one.
fn pick<T: Copy + PartialEq + Send + Sync + 'static>(
    title: &'static str,
    values: &'static [(T, &'static str)],
    now: Signal<T>,
    set: Callback<T>,
) -> impl IntoView {
    let label = Signal::derive(move || {
        let at = now.get();
        let words = values.iter().find(|v| v.0 == at).map_or("", |v| v.1);
        format!("{title}: {words}")
    });
    let choices = Callback::new(move |()| {
        let at = now.get_untracked();
        values
            .iter()
            .map(|&(to, words)| {
                let run = Callback::new(move |()| set.run(to));
                (words.to_string(), to == at, run)
            })
            .collect()
    });
    view! { <Drop label choices /> }
}

/// An on/off button.
fn toggle(
    words: &'static str,
    title: &'static str,
    on: Signal<bool>,
    run: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="fx-tool"
            class:on=move || on.get()
            aria-pressed=move || on.get().to_string()
            title=title
            on:click=move |_| run.run(())
        >
            {words}
        </button>
    }
}

/// Bold and italic, reading from `style` and saving with `set`.
fn style_controls(
    style: Signal<TextStyle>,
    bold_by_itself: impl Fn(TextStyle) -> bool + Copy + Send + Sync + 'static,
    set: Callback<TextStyle>,
) -> impl IntoView {
    let bold = move || {
        let s = style.get();
        s.bold.unwrap_or_else(|| bold_by_itself(s))
    };
    view! {
        <button
            type="button"
            class="fx-tool fx-tool-bold"
            class:on=bold
            aria-pressed=move || bold().to_string()
            title="Bold (Ctrl+B)"
            on:click=move |_| {
                let s = style.get_untracked();
                set.run(flip(s, bold_by_itself(s), true))
            }
        >
            "B"
        </button>
        <button
            type="button"
            class="fx-tool fx-tool-italic"
            class:on=move || style.get().italic
            aria-pressed=move || style.get().italic.to_string()
            title="Italic (Ctrl+I)"
            on:click=move |_| {
                let s = style.get_untracked();
                set.run(flip(s, bold_by_itself(s), false))
            }
        >
            "I"
        </button>
    }
}

/// What the text controls read and save.
#[derive(Clone, Copy)]
struct TextTarget {
    style: Signal<TextStyle>,
    set: Callback<TextStyle>,
    align: Signal<Align>,
    set_align: Callback<Align>,
    ink: Signal<Ink>,
    set_ink: Callback<Ink>,
    /// Whether a colour can be read where the text is.
    reads: Callback<Ink, bool>,
}

/// Everything a piece of text can look like: font, size, colour, bold, italic, alignment and the
/// room between letters.
fn text_controls(
    ed: Editor,
    target: TextTarget,
    bold_by_itself: impl Fn(TextStyle) -> bool + Copy + Send + Sync + 'static,
) -> AnyView {
    let TextTarget {
        style,
        set,
        align,
        set_align,
        ink,
        set_ink,
        reads,
    } = target;
    let (heading, body) = ed
        .frame
        .with_untracked(|f| (f.theme.heading_font.clone(), f.theme.body_font.clone()));
    let font_name = Signal::derive(move || {
        match style.get().font {
            FontRole::Auto => "Font",
            FontRole::Heading => "Font: heading",
            FontRole::Body => "Font: body",
        }
        .to_string()
    });
    let fonts = Callback::new(move |()| {
        let now = style.get_untracked().font;
        [
            (FontRole::Auto, "As designed".to_string()),
            (FontRole::Heading, format!("Heading font ({heading})")),
            (FontRole::Body, format!("Body font ({body})")),
        ]
        .into_iter()
        .map(|(font, words)| {
            let run = Callback::new(move |()| {
                set.run(TextStyle {
                    font,
                    ..style.get_untracked()
                })
            });
            (words, font == now, run)
        })
        .collect()
    });
    let size = pick(
        "Size",
        &[(TextSize::S, "S"), (TextSize::M, "M"), (TextSize::L, "L")],
        Signal::derive(move || style.get().size),
        Callback::new(move |size| {
            set.run(TextStyle {
                size,
                ..style.get_untracked()
            })
        }),
    );
    let aligns = pick(
        "Align",
        &[
            (Align::Left, "Left"),
            (Align::Center, "Centre"),
            (Align::Right, "Right"),
        ],
        align,
        set_align,
    );
    let spacing = pick(
        "Letter spacing",
        &[
            (Spacing::Tight, "Tight"),
            (Spacing::Normal, "Normal"),
            (Spacing::Wide, "Wide"),
            (Spacing::Wider, "Wider"),
        ],
        Signal::derive(move || style.get().spacing),
        Callback::new(move |spacing| {
            set.run(TextStyle {
                spacing,
                ..style.get_untracked()
            })
        }),
    );
    view! {
        <Drop label=font_name choices=fonts />
        {size}
        <Colours ed label="Colour" current=ink set=set_ink reads />
        {style_controls(style, bold_by_itself, set)}
        {aligns}
        {spacing}
    }
    .into_any()
}

/// The same for the text at `path`, for the keyboard.
pub(super) fn toggled(path: NodePath, style: TextStyle, bold: bool) -> TextStyle {
    flip(style, heavy(path, style), bold)
}

/// The style with bold (or else italic) turned the other way.
fn flip(s: TextStyle, bold_by_itself: bool, bold: bool) -> TextStyle {
    if bold {
        TextStyle {
            bold: Some(!s.bold.unwrap_or(bold_by_itself)),
            ..s
        }
    } else {
        TextStyle {
            italic: !s.italic,
            ..s
        }
    }
}

/// Which text is heavy before anyone chooses.
fn heavy(path: NodePath, style: TextStyle) -> bool {
    match path {
        NodePath::Heading => true,
        NodePath::ItemField(_, field) => {
            matches!(field, Field::Title | Field::Year | Field::ResultValue(_))
        }
        NodePath::Screen(text) => matches!(
            text,
            ScreenText::QrTitle | ScreenText::Headline | ScreenText::SlideHeadline(_)
        ),
        NodePath::Layer(_) => style.size == TextSize::L,
        _ => false,
    }
}

/// The toolbar while a section's or the screen's own text is typed in.
fn typing_tools(ed: Editor, ui: CanvasUi, path: NodePath) -> AnyView {
    let style: Signal<TextStyle> = ui.typing_style.into();
    let target = TextTarget {
        style,
        set: Callback::new(move |to| ui.typing_style.set(to)),
        align: Signal::derive(move || style.get().align.unwrap_or_default()),
        set_align: Callback::new(move |to| ui.typing_style.update(|s| s.align = Some(to))),
        ink: Signal::derive(move || style.get().ink),
        set_ink: Callback::new(move |to| ui.typing_style.update(|s| s.ink = to)),
        reads: Callback::new(move |to| {
            ed.frame
                .with_untracked(|f| frames_render::readable(path, &f.item_theme(), to))
        }),
    };
    text_controls(ed, target, move |s| heavy(path, s))
}

/// The toolbar's formatting for a free-hand text, whether it is selected or being typed in. The
/// toolbar is not rebuilt when typing starts or ends, so an open list of choices stays open.
fn layer_text_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    // While it is typed in, the style chosen so far is saved with the words.
    let typing = move || ui.editing.get() == Some(NodePath::Layer(id));
    let words = move || {
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Text {
                    style, align, ink, ..
                }) => (*style, *align, *ink),
                _ => Default::default(),
            })
    };
    let target = TextTarget {
        style: Signal::derive(move || {
            if typing() {
                ui.typing_style.get()
            } else {
                words().0
            }
        }),
        set: Callback::new(move |to: TextStyle| {
            if ui.editing.get_untracked() == Some(NodePath::Layer(id)) {
                return ui.typing_style.set(to);
            }
            ed.edit("", |f| {
                model::change_layer(f, id, |l| {
                    if let LayerKind::Text { style, .. } = &mut l.kind {
                        *style = to;
                    }
                })
            });
        }),
        align: Signal::derive(move || words().1),
        set_align: Callback::new(move |to| {
            ed.edit("", |f| {
                model::change_layer(f, id, |l| {
                    if let LayerKind::Text { align, .. } = &mut l.kind {
                        *align = to;
                    }
                })
            });
        }),
        ink: Signal::derive(move || words().2),
        set_ink: Callback::new(move |to| set_layer_ink(ed, id, to)),
        reads: Callback::new(move |to: Ink| {
            let mut f = ed.frame.get_untracked();
            let theme = f.theme.clone();
            let Some(colour) = theme.ink(to).map(str::to_string) else {
                return true;
            };
            let behind = model::layer_beside(&mut f, id).map_or_else(
                || theme.background.clone(),
                |list| frames_render::layer_behind(&list, id, &theme),
            );
            frames_core::contrast_ratio(&colour, &behind).is_some_and(|r| r >= 4.5)
        }),
    };
    text_controls(ed, target, |s| s.size == TextSize::L)
}

fn set_layer_ink(ed: Editor, id: Uuid, to: Ink) {
    ed.edit("", |f| {
        model::change_layer(f, id, |l| {
            if let LayerKind::Text { ink, .. } | LayerKind::Shape { ink, .. } = &mut l.kind {
                *ink = to;
            }
        })
    });
}

/// One setting of a free-hand item, as a signal and the way to save it.
fn setting<T: Copy + PartialEq + Default + Send + Sync + 'static>(
    ed: Editor,
    id: Uuid,
    get: fn(&LayerItem) -> T,
    put: fn(&mut LayerItem, T),
) -> (Signal<T>, Callback<T>) {
    let now = Signal::derive(move || {
        ed.frame
            .with(|f| model::find_layer(f, id).map(get).unwrap_or_default())
    });
    let set = Callback::new(move |to: T| {
        ed.edit("", |f| model::change_layer(f, id, |l| put(l, to)));
    });
    (now, set)
}

fn transparency(ed: Editor, id: Uuid) -> impl IntoView {
    let (now, set) = setting(ed, id, |l| l.transparency, |l, v| l.transparency = v);
    pick(
        "Transparency",
        &[(0u8, "0%"), (25, "25%"), (50, "50%"), (75, "75%")],
        now,
        set,
    )
}

/// Replace (a picture of one's own), turn and fade: for a free-hand picture or logo.
fn picture_tools(ed: Editor, ui: CanvasUi, id: Uuid, logo: bool) -> AnyView {
    let turn = move || {
        ed.edit("", |f| {
            model::change_layer(f, id, |l| l.rotate = (l.rotate + 90) % 360)
        })
    };
    let replace = (!logo).then(|| {
        tool("Replace", "Choose another picture", move || {
            ui.layer_picking.set(Some(id))
        })
    });
    view! {
        {replace}
        {tool("Rotate ↻", "Turn 90° clockwise", turn)}
        {transparency(ed, id)}
    }
    .into_any()
}

fn shape_tools(ed: Editor, id: Uuid, shape: LayerShape) -> AnyView {
    let ink = Signal::derive(move || {
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Shape { ink, .. }) => *ink,
                _ => Ink::Auto,
            })
    });
    let colour = view! {
        <Colours ed label="Colour" current=ink set=Callback::new(move |to| set_layer_ink(ed, id, to)) />
    };
    if shape == LayerShape::Line {
        let (weight, set_weight) = setting(ed, id, |l| l.weight, |l, v| l.weight = v);
        let (dashed, set_dashed) = setting(ed, id, |l| l.dashed, |l, v| l.dashed = v);
        let (arrows, set_arrows) = setting(ed, id, |l| l.arrows, |l, v| l.arrows = v);
        let flip_dashed = Callback::new(move |()| set_dashed.run(!dashed.get_untracked()));
        return view! {
            {colour}
            {pick("Weight", &[(1u8, "Thin"), (0, "Medium"), (2, "Thick")], weight, set_weight)}
            {toggle("Dashed", "Dashed line", dashed, flip_dashed)}
            {pick(
                "Arrow ends",
                &[(0u8, "None"), (1, "Start"), (2, "End"), (3, "Both")],
                arrows,
                set_arrows,
            )}
        }
        .into_any();
    }
    let (border, set_border) = setting(ed, id, |l| l.border, |l, v| l.border = v);
    let (border_ink, set_border_ink) = setting(ed, id, |l| l.border_ink, |l, v| l.border_ink = v);
    let (radius, set_radius) = setting(ed, id, |l| l.radius, |l, v| l.radius = v);
    let corners = (shape == LayerShape::Rect).then(|| {
        pick(
            "Corner radius",
            &[
                (None, "Brand"),
                (Some(0u16), "Square"),
                (Some(8), "Slightly round"),
                (Some(24), "Round"),
                (Some(64), "Very round"),
            ],
            radius,
            set_radius,
        )
    });
    view! {
        {colour}
        {pick("Border", &[(0u8, "None"), (1, "Thin"), (3, "Thick")], border, set_border)}
        <Colours ed label="Border colour" current=border_ink set=set_border_ink />
        {corners}
        {transparency(ed, id)}
    }
    .into_any()
}

/// A touchpoint's look. What its popup says is in the right panel.
fn touch_tools(ed: Editor, id: Uuid) -> AnyView {
    let touch = move || {
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Touch(t)) => t.as_ref().clone(),
                _ => Touch::default(),
            })
    };
    let change = move |f: &dyn Fn(&mut Touch)| {
        ed.edit("", |frame| {
            model::change_layer(frame, id, |l| {
                if let LayerKind::Touch(t) = &mut l.kind {
                    f(t);
                }
            })
        });
    };
    let style = Signal::derive(move || touch().style);
    let icons = move || {
        (style.get() == TouchStyle::Icon).then(|| {
            let label = Signal::derive(move || format!("Icon: {}", touch().icon));
            let choices = Callback::new(move |()| {
                let now = touch().icon;
                ICON_IDS
                    .iter()
                    .map(|&name| {
                        let run = Callback::new(move |()| change(&|t| t.icon = name.to_string()));
                        (name.to_string(), now == name, run)
                    })
                    .collect()
            });
            view! { <Drop label choices /> }
        })
    };
    let styles = pick(
        "Style",
        &[
            (TouchStyle::Dot, "Dot"),
            (TouchStyle::Pulse, "Pulsing dot"),
            (TouchStyle::Ring, "Ring"),
            (TouchStyle::Numbered, "Numbered"),
            (TouchStyle::Pin, "Pin"),
            (TouchStyle::Icon, "Icon"),
        ],
        style,
        Callback::new(move |to| change(&|t| t.style = to)),
    );
    let sizes = pick(
        "Size",
        &[
            (TouchSize::Xs, "XS"),
            (TouchSize::S, "S"),
            (TouchSize::M, "M"),
            (TouchSize::L, "L"),
        ],
        Signal::derive(move || touch().marker),
        Callback::new(move |to| change(&|t| t.marker = to)),
    );
    let shown = Signal::derive(move || touch().show_label);
    let flip_shown = Callback::new(move |()| change(&|t| t.show_label = !t.show_label));
    view! {
        {styles}
        {icons}
        {sizes}
        <Colours
            ed
            label="Colour"
            current=Signal::derive(move || touch().ink)
            set=Callback::new(move |to| change(&|t| t.ink = to))
        />
        {toggle("Show label", "Show the label beside the marker", shown, flip_shown)}
    }
    .into_any()
}

/// A section's card on the main view.
fn card_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    let (timeline, filtered, strips, screens) = ed.frame.with_untracked(|f| {
        let timeline = matches!(f.main, MainView::Timeline { .. });
        let products = f.showcase.kind == ShowKind::Products;
        let strips = !timeline && products && f.showcase.style == ShowcaseStyle::Strips;
        (
            timeline,
            // Strips have no filters.
            !timeline && products && !strips,
            strips,
            // A case study is already on its own screen when its card is picked.
            products,
        )
    });
    let has_picture = Memo::new(move |_| ed.frame.with(|f| model::cover(f, id).is_some()));
    let pictures = Callback::new(move |()| {
        let row = |words: &str, run: Callback<()>| (words.to_string(), false, run);
        let choose = Callback::new(move |()| ui.picking.set(Some((id, super::PickFor::Cover))));
        if !has_picture.get_untracked() {
            return vec![row("Choose a picture", choose)];
        }
        vec![
            row("Change", choose),
            row(
                "Rotate ↻",
                Callback::new(move |()| ed.edit("", |f| model::turn_cover(f, id, 90))),
            ),
            row(
                "Remove",
                Callback::new(move |()| ed.edit("", |f| model::remove_cover(f, id))),
            ),
        ]
    });
    let marker = timeline.then(|| {
        view! {
            <button
                type="button"
                class="fx-tool"
                aria-haspopup="dialog"
                on:click=move |e| {
                    ui.marking.set(Some((id, e.client_x().into(), e.client_y().into())))
                }
            >
                "Marker ▾"
            </button>
        }
    });
    let open = screens.then(|| {
        tool(
            "Open section",
            "Open this section's own screen",
            move || ui.open.run(id),
        )
    });
    // Feedback cards and welcome guests have no picture to draw.
    let pictured = ed
        .frame
        .with_untracked(|f| !matches!(f.showcase.kind, ShowKind::Feedback | ShowKind::Welcome));
    view! {
        {pictured.then(|| view! { <Drop label="Card picture".to_string() choices=pictures /> })}
        {marker}
        {filtered.then(|| view! { <CardFilters ed id /> })}
        {timeline.then(|| timeline_filter(ed, id))}
        {strips.then(|| picture_focus(ed, id))}
        {open}
    }
    .into_any()
}

/// A timeline section is in one filter, or none.
fn timeline_filter(ed: Editor, id: Uuid) -> impl IntoView {
    let now = move || {
        ed.frame.with(|f| match &f.main {
            MainView::Timeline { events, .. } => {
                events.iter().find(|e| e.id == id).and_then(|e| e.filter)
            }
            MainView::Showcase { .. } => None,
        })
    };
    let all = move || {
        ed.frame.with(|f| {
            model::filters(f)
                .iter()
                .map(|x| (x.id, x.label.clone()))
                .collect::<Vec<_>>()
        })
    };
    let label = Signal::derive(move || {
        let at = now();
        let name = all().into_iter().find(|f| Some(f.0) == at).map(|f| f.1);
        format!("Filter: {}", name.unwrap_or_else(|| "None".into()))
    });
    let choices = Callback::new(move |()| {
        let at = now();
        std::iter::once((None, "No filter".to_string()))
            .chain(all().into_iter().map(|(id, name)| (Some(id), name)))
            .map(|(to, name)| {
                let run = Callback::new(move |()| {
                    ed.edit("", |f| super::props::set_item_filter(f, id, to))
                });
                (name, to == at, run)
            })
            .collect()
    });
    move || (!all().is_empty()).then(|| view! { <Drop label choices /> })
}

/// Which part of its picture a strip keeps in view.
fn picture_focus(ed: Editor, id: Uuid) -> impl IntoView {
    let now = Signal::derive(move || {
        let mut f = ed.frame.get();
        model::showcase_item_mut(&mut f, id).map_or(PictureFocus::Centre, |i| i.picture_focus)
    });
    let set = Callback::new(move |to| {
        ed.edit("", |f| {
            if let Some(i) = model::showcase_item_mut(f, id) {
                i.picture_focus = to;
            }
        })
    });
    pick(
        "Picture focus",
        &[
            (PictureFocus::Left, "Left"),
            (PictureFocus::Centre, "Centre"),
            (PictureFocus::Right, "Right"),
        ],
        now,
        set,
    )
}

/// The filters a section is in, as a checklist.
#[component]
fn CardFilters(ed: Editor, id: Uuid) -> impl IntoView {
    let open = RwSignal::new(false);
    let all = Memo::new(move |_| {
        ed.frame.with(|f| {
            model::filters(f)
                .iter()
                .map(|x| (x.id, x.label.clone()))
                .collect::<Vec<_>>()
        })
    });
    let rows = move || {
        all.get()
            .into_iter()
            .map(|(filter, label)| {
                let checked = move || {
                    ed.frame.with(|f| {
                        model::showcase_item(f, id).is_some_and(|i| {
                            i.filter == Some(filter) || i.more_filters.contains(&filter)
                        })
                    })
                };
                view! {
                    <label class="fx-check">
                        <input
                            type="checkbox"
                            prop:checked=checked
                            on:change=move |_| {
                                ed.edit("", |f| {
                                    if let Some(i) = model::showcase_item_mut(f, id) {
                                        model::toggle_filter(i, filter);
                                    }
                                })
                            }
                        />
                        <span>{label}</span>
                    </label>
                }
            })
            .collect_view()
    };
    move || {
        (!all.get().is_empty()).then(|| {
            view! {
                <span class="fx-menu-wrap">
                    <button
                        type="button"
                        class="fx-tool"
                        aria-haspopup="dialog"
                        on:click=move |_| open.update(|o| *o = !*o)
                    >
                        "Filters ▾"
                    </button>
                    {move || {
                        open.get()
                            .then(|| {
                                view! {
                                    <crate::ui::Popover
                                        label="Filters"
                                        on_close=Callback::new(move |()| open.set(false))
                                    >
                                        {rows()}
                                    </crate::ui::Popover>
                                }
                            })
                    }}
                </span>
            }
        })
    }
}

/// A section's photo or video. A map is changed in the right panel.
fn media_tools(ed: Editor, ui: CanvasUi, id: Uuid, i: usize) -> AnyView {
    let map = ed
        .read_detail(id, |d| d.media.get(i).map(|m| m.map.is_some()))
        .flatten();
    if map != Some(false) {
        return ().into_any();
    }
    view! {
        {tool("Replace", "Choose another file", move || {
            ui.picking.set(Some((id, super::PickFor::Replace(i))))
        })}
        {tool("Rotate ↻", "Turn 90° clockwise", move || {
            ed.edit_detail("", id, |d| {
                if let Some(m) = d.media.get_mut(i) {
                    m.rotate = (m.rotate + 90) % 360;
                }
            })
        })}
    }
    .into_any()
}

/// A touchpoint's popup, label and pin.
pub(super) fn touch_settings(ed: Editor, id: Uuid) -> AnyView {
    let value = Signal::derive(move || {
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Touch(t)) => Some(t.as_ref().clone()),
                _ => None,
            })
    });
    let places = Signal::derive(move || ed.frame.with(|f| model::pin_places(f, id)));
    view! {
        <super::touch::TouchSettings
            value
            places
            look=false
            size=ed.frame.with_untracked(|f| (f.width, f.height))
            kinds=ed.kinds
            theme=Signal::derive(move || ed.frame.with(|f| f.theme.clone()))
            on_change=Callback::new(move |(key, touch): (&'static str, Touch)| {
                ed.edit(key, |f| {
                    model::change_layer(f, id, |l| l.kind = LayerKind::Touch(Box::new(touch)))
                });
            })
            on_pin=Callback::new(move |to: Option<String>| {
                ed.edit("", |f| {
                    model::change_layer(f, id, |l| {
                        if let LayerKind::Touch(t) = &mut l.kind {
                            // Chosen from the list, it goes to the middle of the element.
                            t.pin = to.map(|to| frames_core::TouchPin { to, x: 0.5, y: 0.5 });
                        }
                    })
                });
            })
        />
    }
    .into_any()
}

/// "+ Add": a free-hand item on the screen being shown.
#[component]
fn Add(ui: CanvasUi) -> impl IntoView {
    let choices = Callback::new(move |()| {
        let add = |words: &str, kind: LayerKind| {
            let run = Callback::new(move |()| ui.add.run(LayerItem::new(kind.clone())));
            (words.to_string(), false, run)
        };
        let shape = |shape| LayerKind::Shape {
            shape,
            ink: Ink::Auto,
        };
        let list = vec![
            add("Touchpoint", LayerKind::Touch(Box::default())),
            add(
                "Text",
                LayerKind::Text {
                    text: String::new(),
                    style: TextStyle::default(),
                    align: Align::Left,
                    ink: Ink::Auto,
                },
            ),
            add("Picture", LayerKind::Image { media: None }),
            add("Shape: rectangle", shape(LayerShape::Rect)),
            add("Shape: circle", shape(LayerShape::Circle)),
            add("Line", shape(LayerShape::Line)),
        ];
        list
    });
    view! { <Drop label="+ Add".to_string() choices /> }
}

#[component]
pub fn Toolbar(ed: Editor, ui: CanvasUi, #[prop(into)] screen: Signal<ScreenKey>) -> impl IntoView {
    // A case study's card and its screen are shown together.
    let cases = ed
        .frame
        .with_untracked(|f| f.showcase.kind == ShowKind::CaseStudies);
    let showing = Memo::new(move |_| {
        // Typing counts only while what is typed in is still the selection.
        if let Some(path) = ui.editing.get() {
            let layer = ed.layer.get();
            let current = match path {
                NodePath::Layer(id) => layer == Some(id),
                NodePath::Heading | NodePath::Subtitle => {
                    layer.is_none() && ui.selected_item.get().is_none()
                }
                NodePath::Screen(_) => layer.is_none(),
                _ => layer.is_none() && ui.selected_item.get() == path.item(),
            };
            // Free-hand text keeps the same controls while typed in, handled below.
            if current && !matches!(path, NodePath::Layer(_)) {
                return Showing::Typing(path);
            }
        }
        if let Some(id) = ed.layer.get() {
            if ed.frame.with(|f| model::find_layer(f, id).is_some()) {
                return Showing::Layer(id);
            }
        }
        match (ed.valid_sel(), screen.get()) {
            (Sel::Item(id), at) if at == ScreenKey::Main || cases => Showing::Card(id),
            (Sel::Media(id, i), _) => Showing::Media(id, i),
            _ => Showing::Nothing,
        }
    });
    let controls = move || match showing.get() {
        Showing::Typing(path) => typing_tools(ed, ui, path),
        Showing::Layer(id) => match ed
            .frame
            .with_untracked(|f| model::find_layer(f, id).map(|l| l.kind.clone()))
        {
            Some(LayerKind::Text { .. }) => layer_text_tools(ed, ui, id),
            Some(LayerKind::Image { .. }) => picture_tools(ed, ui, id, false),
            Some(LayerKind::Logo) => picture_tools(ed, ui, id, true),
            Some(LayerKind::Shape { shape, .. }) => shape_tools(ed, id, shape),
            Some(LayerKind::Touch(_)) => touch_tools(ed, id),
            None => ().into_any(),
        },
        Showing::Card(id) => card_tools(ed, ui, id),
        Showing::Media(id, i) => media_tools(ed, ui, id, i),
        Showing::Nothing => ().into_any(),
    };
    view! {
        <div
            class="fx-context-bar fx-own-bar"
            role="toolbar"
            aria-label="Canvas"
            // While typing, a click here must not take the cursor out of the text.
            on:mousedown=move |e| {
                if ui.editing.get_untracked().is_some() {
                    e.prevent_default();
                }
            }
        >
            <div class="fx-tool-side">
                <Add ui />
            </div>
            <div class="fx-tool-middle">{controls}</div>
        </div>
    }
}

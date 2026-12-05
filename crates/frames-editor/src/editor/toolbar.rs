//! The toolbar above the canvas. Its controls follow the selection: the timeline's look when
//! nothing is picked, the item's own when one is, a free-hand item's, or the text style while typing.

use super::{
    model::{self, Numbering, ScreenKey},
    props::StylePicker,
    state::Editor,
    CanvasUi,
};
use frames_core::{
    Align, Ink, ItemColors, LayerItem, LayerKind, LayerShape, MainView, ShowKind, ShowcaseStyle,
    TextSize, TextStyle, WallSpeed,
};
use frames_render::{Field, NodePath};
use leptos::prelude::*;
use uuid::Uuid;

/// What the toolbar is showing controls for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Showing {
    Typing(NodePath),
    Layer(Uuid),
    Item(Uuid),
    Screen(ScreenKey),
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

/// The brand's colours to choose from, with "Automatic" first.
#[component]
fn Colours(
    ed: Editor,
    id: Uuid,
    #[prop(default = "Colour")] label: &'static str,
    /// The border's colour rather than the item's own.
    #[prop(optional)]
    border: bool,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let current = move || {
        ed.frame.with(|f| match model::find_layer(f, id) {
            Some(l) if border => l.border_ink,
            Some(l) => match &l.kind {
                LayerKind::Text { ink, .. } | LayerKind::Shape { ink, .. } => *ink,
                _ => Ink::Auto,
            },
            None => Ink::Auto,
        })
    };
    let set = move |to: Ink| {
        ed.edit("", |f| {
            model::change_layer(f, id, |l| {
                if border {
                    l.border_ink = to;
                } else if let LayerKind::Text { ink, .. } | LayerKind::Shape { ink, .. } =
                    &mut l.kind
                {
                    *ink = to;
                }
            })
        });
    };
    let swatches = move || {
        let inks = ed.frame.with_untracked(|f| f.theme.inks());
        let rows = inks
            .into_iter()
            .enumerate()
            .map(|(n, (ink, hex))| {
                let name = format!("Brand colour {}", n + 1);
                view! {
                    <button
                        type="button"
                        class="fx-ink"
                        class:on=move || current() == ink
                        style=format!("background:{hex}")
                        title=name.clone()
                        aria-label=name
                        on:click=move |_| set(ink)
                    ></button>
                }
            })
            .collect_view();
        view! {
            <crate::ui::Button on:click=move |_| set(Ink::Auto)>"Automatic"</crate::ui::Button>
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

/// Size, bold and italic, reading from `style` and saving with `set`.
fn style_controls(
    style: Signal<TextStyle>,
    bold_by_itself: impl Fn(TextStyle) -> bool + Copy + Send + Sync + 'static,
    set: Callback<TextStyle>,
) -> impl IntoView {
    let sizes = [(TextSize::S, "S"), (TextSize::M, "M"), (TextSize::L, "L")]
        .into_iter()
        .map(|(size, words)| {
            view! {
                <button
                    type="button"
                    class="fx-tool"
                    class:on=move || style.get().size == size
                    aria-pressed=move || (style.get().size == size).to_string()
                    title=match size {
                        TextSize::S => "Small text",
                        TextSize::M => "Medium text",
                        TextSize::L => "Large text",
                    }
                    on:click=move |_| set.run(TextStyle { size, ..style.get_untracked() })
                >
                    {words}
                </button>
            }
        })
        .collect_view();
    let bold = move || {
        let s = style.get();
        s.bold.unwrap_or_else(|| bold_by_itself(s))
    };
    view! {
        <span class="fx-tool-group" role="group" aria-label="Text size">{sizes}</span>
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

/// The same for the text at `path`, for the keyboard.
pub(super) fn toggled(path: NodePath, style: TextStyle, bold: bool) -> TextStyle {
    flip(style, heavy(path, style), bold)
}

/// Which text is heavy before anyone chooses.
fn heavy(path: NodePath, style: TextStyle) -> bool {
    match path {
        NodePath::Heading => true,
        NodePath::ItemField(_, field) => matches!(field, Field::Title | Field::Year),
        NodePath::Layer(_) => style.size == TextSize::L,
        _ => false,
    }
}

/// The right panel's settings for a free-hand picture, logo or shape. Text has none there: its
/// formatting is in the toolbar.
pub(super) fn layer_settings(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    let Some(item) = ed
        .frame
        .with_untracked(|f| model::find_layer(f, id).cloned())
    else {
        return ().into_any();
    };
    match item.kind {
        LayerKind::Text { .. } => {
            view! { <p class="fx-hint">"Its text options are above the canvas."</p> }.into_any()
        }
        LayerKind::Image { .. } | LayerKind::Logo => picture_tools(ed, ui, id),
        LayerKind::Shape { shape, .. } => shape_tools(ed, id, shape),
        LayerKind::Touch(_) => touch_settings(ed, id),
    }
}

/// A touchpoint's settings, all in the right panel.
fn touch_settings(ed: Editor, id: Uuid) -> AnyView {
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
            size=ed.frame.with_untracked(|f| (f.width, f.height))
            kinds=ed.kinds
            theme=Signal::derive(move || ed.frame.with(|f| f.theme.clone()))
            on_change=Callback::new(move |(key, touch): (&'static str, frames_core::Touch)| {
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

/// The toolbar's formatting for a free-hand text, whether it is selected or being typed in. The
/// toolbar is not rebuilt when typing starts or ends, so an open list of choices stays open.
fn text_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    // While it is typed in, the style chosen so far is saved with the words.
    let typing = move || ui.editing.get() == Some(NodePath::Layer(id));
    let style = Signal::derive(move || {
        if typing() {
            return ui.typing_style.get();
        }
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Text { style, .. }) => *style,
                _ => TextStyle::default(),
            })
    });
    let set = Callback::new(move |to: TextStyle| {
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
    });
    let aligns = Callback::new(move |()| {
        let now = ed
            .frame
            .with_untracked(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Text { align, .. }) => *align,
                _ => Align::Left,
            });
        [
            (Align::Left, "Left"),
            (Align::Center, "Centre"),
            (Align::Right, "Right"),
        ]
        .into_iter()
        .map(|(to, words)| {
            let run = Callback::new(move |()| {
                ed.edit("", |f| {
                    model::change_layer(f, id, |l| {
                        if let LayerKind::Text { align, .. } = &mut l.kind {
                            *align = to;
                        }
                    })
                });
            });
            (words.to_string(), to == now, run)
        })
        .collect()
    });
    view! {
        {style_controls(style, |s| s.size == TextSize::L, set)}
        <Drop label="Align".to_string() choices=aligns />
        <Colours ed id />
    }
    .into_any()
}

/// Change, turn and fade: for a free-hand picture or logo.
fn picture_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    let turn = move || {
        ed.edit("", |f| {
            model::change_layer(f, id, |l| l.rotate = (l.rotate + 90) % 360)
        })
    };
    let faded = move || {
        ed.frame
            .with(|f| model::find_layer(f, id).map_or(0, |l| l.transparency))
    };
    let label = Signal::derive(move || format!("Transparency: {}%", faded()));
    let choices = Callback::new(move |()| {
        let now = ed
            .frame
            .with_untracked(|f| model::find_layer(f, id).map_or(0, |l| l.transparency));
        [0u8, 25, 50, 75]
            .into_iter()
            .map(|to| {
                let run = Callback::new(move |()| {
                    ed.edit("", |f| model::change_layer(f, id, |l| l.transparency = to))
                });
                (format!("{to}%"), to == now, run)
            })
            .collect()
    });
    view! {
        {tool("Change picture", "Change picture", move || ui.layer_picking.set(Some(id)))}
        {tool("Rotate ↻", "Turn 90° clockwise", turn)}
        <Drop label choices />
    }
    .into_any()
}

/// Fill, border and corners of a free-hand shape. A line has only its fill.
fn shape_tools(ed: Editor, id: Uuid, shape: LayerShape) -> AnyView {
    let now = move || {
        ed.frame.with_untracked(|f| {
            model::find_layer(f, id).map_or((0, None), |l| (l.border, l.radius))
        })
    };
    let borders = Callback::new(move |()| {
        ["None", "Thin", "Medium", "Thick"]
            .into_iter()
            .zip(0u8..)
            .map(|(words, to)| {
                let run = Callback::new(move |()| {
                    ed.edit("", |f| model::change_layer(f, id, |l| l.border = to))
                });
                (words.to_string(), now().0 == to, run)
            })
            .collect()
    });
    let corners = Callback::new(move |()| {
        [
            ("Brand", None),
            ("Square", Some(0)),
            ("Slightly round", Some(8)),
            ("Round", Some(24)),
            ("Very round", Some(64)),
        ]
        .into_iter()
        .map(|(words, to)| {
            let run = Callback::new(move |()| {
                ed.edit("", |f| model::change_layer(f, id, |l| l.radius = to))
            });
            (words.to_string(), now().1 == to, run)
        })
        .collect()
    });
    let border = (shape != LayerShape::Line).then(|| {
        view! {
            <Drop label="Border".to_string() choices=borders />
            <Colours ed id label="Border colour" border=true />
        }
    });
    let radius = (shape == LayerShape::Rect)
        .then(|| view! { <Drop label="Corner radius".to_string() choices=corners /> });
    view! {
        <Colours ed id label="Fill" />
        {border}
        {radius}
    }
    .into_any()
}

fn main_tools(ed: Editor) -> AnyView {
    match ed.frame.with_untracked(|f| f.showcase.kind) {
        ShowKind::Feedback => return wall_tools(ed),
        ShowKind::CaseStudies => return case_tools(ed),
        // A welcome screen's design is its template's.
        ShowKind::Welcome => return ().into_any(),
        ShowKind::Products => {}
    }
    let timeline = ed
        .frame
        .with_untracked(|f| matches!(f.main, MainView::Timeline { .. }));
    let styles = RwSignal::new(false);
    let style = timeline.then(|| {
        view! {
            <span class="fx-menu-wrap">
                <button
                    type="button"
                    class="fx-tool"
                    aria-haspopup="dialog"
                    on:click=move |_| styles.update(|o| *o = !*o)
                >
                    "Style ▾"
                </button>
                {move || {
                    styles
                        .get()
                        .then(|| {
                            view! {
                                <crate::ui::Popover
                                    label="Style"
                                    on_close=Callback::new(move |()| styles.set(false))
                                >
                                    <div class="fx-style-pop">
                                        <StylePicker ed />
                                    </div>
                                </crate::ui::Popover>
                            }
                        })
                }}
            </span>
        }
    });
    let numbering = timeline.then(|| {
        let label = Signal::derive(move || {
            format!("Numbering: {}", ed.frame.with(model::numbering).label())
        });
        let choices = Callback::new(move |()| {
            let now = ed.frame.with_untracked(model::numbering);
            [Numbering::Steps, Numbering::Years, Numbering::Custom]
                .into_iter()
                .map(|to| {
                    let run = Callback::new(move |()| {
                        let year = js_sys::Date::new_0().get_full_year() as i32;
                        ed.edit("", |f| model::set_numbering(f, to, year));
                    });
                    (to.label().to_string(), to == now, run)
                })
                .collect()
        });
        view! { <Drop label choices /> }
    });
    let shows = move || ed.frame.with(|f| f.showcase);
    let showcase = (!timeline).then(|| {
        let label = Signal::derive(move || format!("Style: {}", shows().style.label()));
        let choices = Callback::new(move |()| {
            let now = ed.frame.with_untracked(|f| f.showcase.style);
            ShowcaseStyle::ALL
                .into_iter()
                .map(|to| {
                    let run = Callback::new(move |()| ed.edit("", |f| f.showcase.style = to));
                    (to.label().to_string(), to == now, run)
                })
                .collect()
        });
        let wheel = Memo::new(move |_| shows().style == ShowcaseStyle::Wheel);
        let wheel_tools = move || {
            wheel.get().then(|| {
                let side = Signal::derive(move || {
                    let side = if shows().wheel_right { "Right" } else { "Left" };
                    format!("Wheel from: {side}")
                });
                let sides = Callback::new(move |()| {
                    let now = ed.frame.with_untracked(|f| f.showcase.wheel_right);
                    [(false, "Left"), (true, "Right")]
                        .into_iter()
                        .map(|(to, words)| {
                            let run = Callback::new(move |()| {
                                ed.edit("", |f| f.showcase.wheel_right = to)
                            });
                            (words.to_string(), to == now, run)
                        })
                        .collect()
                });
                let depth = Signal::derive(move || {
                    let depth = if shows().flat_wheel { "Flat" } else { "3D" };
                    format!("Depth: {depth}")
                });
                let depths = Callback::new(move |()| {
                    let now = ed.frame.with_untracked(|f| f.showcase.flat_wheel);
                    [(false, "3D"), (true, "Flat")]
                        .into_iter()
                        .map(|(to, words)| {
                            let run = Callback::new(move |()| {
                                ed.edit("", |f| f.showcase.flat_wheel = to)
                            });
                            (words.to_string(), to == now, run)
                        })
                        .collect()
                });
                view! {
                    <Drop label=side title="On a portrait screen the wheel comes from the bottom" choices=sides />
                    <Drop label=depth choices=depths />
                }
            })
        };
        view! {
            <Drop label choices />
            {wheel_tools}
        }
    });
    // A grid has one fill or the brand's surface; the other styles can colour each section.
    let grid = ed
        .frame
        .with_untracked(|f| f.showcase.style == ShowcaseStyle::Grid);
    let colours: &'static [(ItemColors, &str)] = if timeline || !grid {
        &[
            (ItemColors::Single, "Single colour"),
            (ItemColors::Palette, "Brand palette"),
            (ItemColors::Accent, "Single accent"),
            (ItemColors::Tints, "Tints of accent"),
        ]
    } else {
        &[
            (ItemColors::Single, "Single colour"),
            (ItemColors::Palette, "Brand surface"),
        ]
    };
    let choices = Callback::new(move |()| {
        let now = ed.frame.with_untracked(|f| f.item_colors);
        colours
            .iter()
            .map(|&(to, words)| {
                let run = Callback::new(move |()| ed.edit("", |f| f.item_colors = to));
                (words.to_string(), to == now, run)
            })
            .collect()
    });
    view! {
        {style}
        {showcase}
        {numbering}
        <Drop label="Section colours".to_string() choices />
    }
    .into_any()
}

/// The one style a kind of frame has, shown where the other kinds choose theirs.
fn only_style(name: &'static str) -> impl IntoView {
    let label = Signal::derive(move || format!("Style: {name}"));
    let choices =
        Callback::new(move |()| vec![(name.to_string(), true, Callback::new(move |()| {}))]);
    view! { <Drop label choices /> }
}

fn case_tools(ed: Editor) -> AnyView {
    let choices = Callback::new(move |()| {
        let now = ed.frame.with_untracked(|f| f.item_colors);
        [
            (ItemColors::Single, "Single colour"),
            (ItemColors::Palette, "Brand palette"),
            (ItemColors::Accent, "Single accent"),
            (ItemColors::Tints, "Tints of accent"),
        ]
        .into_iter()
        .map(|(to, words)| {
            let run = Callback::new(move |()| ed.edit("", |f| f.item_colors = to));
            (words.to_string(), to == now, run)
        })
        .collect()
    });
    view! {
        {only_style("Wheel")}
        <Drop label="Section colours".to_string() choices />
    }
    .into_any()
}

fn wall_tools(ed: Editor) -> AnyView {
    let words = |speed| match speed {
        WallSpeed::Slow => "Slow",
        WallSpeed::Medium => "Medium",
    };
    let label =
        Signal::derive(move || format!("Speed: {}", words(ed.frame.with(|f| f.wall.speed))));
    let choices = Callback::new(move |()| {
        let now = ed.frame.with_untracked(|f| f.wall.speed);
        [WallSpeed::Slow, WallSpeed::Medium]
            .into_iter()
            .map(|to| {
                let run = Callback::new(move |()| ed.edit("", |f| f.wall.speed = to));
                (words(to).to_string(), to == now, run)
            })
            .collect()
    });
    view! {
        {only_style("Wall")}
        <Drop label choices />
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
            add("Image", LayerKind::Image { media: None }),
            add("Logo", LayerKind::Logo),
            add("Rectangle", shape(LayerShape::Rect)),
            add("Circle", shape(LayerShape::Circle)),
            add("Line", shape(LayerShape::Line)),
        ];
        list
    });
    view! { <Drop label="+ Add".to_string() choices /> }
}

#[component]
pub fn Toolbar(
    ed: Editor,
    ui: CanvasUi,
    #[prop(into)] screen: Signal<ScreenKey>,
    /// What sits in the middle of the row.
    children: Children,
) -> impl IntoView {
    let showing = Memo::new(move |_| {
        // Typing counts only while what is typed in is still the selection.
        if let Some(path) = ui.editing.get() {
            let layer = ed.layer.get();
            let current = match path {
                NodePath::Layer(id) => layer == Some(id),
                NodePath::Heading | NodePath::Subtitle => {
                    layer.is_none() && ui.selected_item.get().is_none()
                }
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
        match (ui.selected_item.get(), screen.get()) {
            (_, ScreenKey::Welcome) => Showing::Screen(ScreenKey::Welcome),
            (Some(id), _) => Showing::Item(id),
            (None, at) => Showing::Screen(at),
        }
    });
    let grid = Memo::new(move |_| ed.frame.with(|f| f.showcase.style == ShowcaseStyle::Grid));
    let controls = move || match showing.get() {
        Showing::Typing(path) => {
            let set = Callback::new(move |to| ui.typing_style.set(to));
            style_controls(ui.typing_style.into(), move |s| heavy(path, s), set).into_any()
        }
        Showing::Layer(id) => {
            let text = ed.frame.with_untracked(|f| {
                matches!(
                    model::find_layer(f, id).map(|l| &l.kind),
                    Some(LayerKind::Text { .. })
                )
            });
            if text {
                text_tools(ed, ui, id)
            } else {
                ().into_any()
            }
        }
        Showing::Item(_) => ().into_any(),
        Showing::Screen(ScreenKey::Main) => {
            // Which colour choices there are depends on the style.
            grid.track();
            main_tools(ed)
        }
        Showing::Screen(_) => ().into_any(),
    };
    view! {
        <div
            class="fx-context-bar"
            role="toolbar"
            aria-label="Canvas"
            // While typing, a click here must not take the cursor out of the text.
            on:mousedown=move |e| {
                if ui.editing.get_untracked().is_some() {
                    e.prevent_default();
                }
            }
        >
            <div class="fx-tool-side">{controls}</div>
            <div class="fx-tool-middle">{children()}</div>
            <div class="fx-tool-side fx-tool-end">
                <Add ui />
            </div>
        </div>
    }
}

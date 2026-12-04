//! The toolbar above the canvas. Its controls follow the selection: the timeline's look when
//! nothing is picked, the item's own when one is, a free-hand item's, or the text style while typing.

use super::{
    model::{self, Numbering, ScreenKey},
    props::StylePicker,
    state::Editor,
    CanvasUi, PickFor,
};
use frames_core::{
    Align, Ink, ItemColors, LayerItem, LayerKind, LayerShape, MainView, TextSize, TextStyle,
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
fn Colours(ed: Editor, id: Uuid) -> impl IntoView {
    let open = RwSignal::new(false);
    let current = move || {
        ed.frame
            .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                Some(LayerKind::Text { ink, .. } | LayerKind::Shape { ink, .. }) => *ink,
                _ => Ink::Auto,
            })
    };
    let set = move |to: Ink| {
        ed.edit("", |f| {
            model::change_layer(f, id, |l| {
                if let LayerKind::Text { ink, .. } | LayerKind::Shape { ink, .. } = &mut l.kind {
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
                "Colour ▾"
            </button>
            {move || {
                open.get()
                    .then(|| {
                        view! {
                            <crate::ui::Popover
                                label="Colour"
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

fn layer_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    let Some(item) = ed
        .frame
        .with_untracked(|f| model::find_layer(f, id).cloned())
    else {
        return ().into_any();
    };
    let own = match item.kind {
        LayerKind::Text { .. } => {
            let style = Signal::derive(move || {
                ed.frame
                    .with(|f| match model::find_layer(f, id).map(|l| &l.kind) {
                        Some(LayerKind::Text { style, .. }) => *style,
                        _ => TextStyle::default(),
                    })
            });
            let set = Callback::new(move |to: TextStyle| {
                ed.edit("", |f| {
                    model::change_layer(f, id, |l| {
                        if let LayerKind::Text { style, .. } = &mut l.kind {
                            *style = to;
                        }
                    })
                });
            });
            let aligns = Callback::new(move |()| {
                let now =
                    ed.frame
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
        LayerKind::Image { .. } => tool("Choose picture", "Choose picture", move || {
            ui.layer_picking.set(Some(id))
        })
        .into_any(),
        LayerKind::Shape { .. } => view! { <Colours ed id /> }.into_any(),
        LayerKind::Logo => ().into_any(),
    };
    view! {
        {own}
        {tool("To front", "Bring to front (Ctrl+])", move || {
            ed.edit("", |f| model::arrange_layer(f, id, true))
        })}
        {tool("To back", "Send to back (Ctrl+[)", move || {
            ed.edit("", |f| model::arrange_layer(f, id, false))
        })}
        {tool("Copy", "Copy (Ctrl+C)", move || ui.copy.run(id))}
        {tool("Duplicate", "Duplicate (Ctrl+D)", move || ui.duplicate.run(id))}
        {tool("Delete", "Delete (Del)", move || {
            ed.edit("", |f| model::remove_layer(f, id));
            ed.layer.set(None);
        })}
    }
    .into_any()
}

fn item_tools(ed: Editor, ui: CanvasUi, id: Uuid) -> AnyView {
    let timeline = ed
        .frame
        .with_untracked(|f| matches!(f.main, MainView::Timeline { .. }));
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
    let has_picture = Memo::new(move |_| ed.frame.with(|f| model::cover(f, id).is_some()));
    let picture = move || {
        let choose = Callback::new(move |()| ui.picking.set(Some((id, PickFor::Cover))));
        if has_picture.get() {
            let choices = Callback::new(move |()| {
                vec![
                    ("Change picture…".to_string(), false, choose),
                    (
                        "Remove picture".to_string(),
                        false,
                        Callback::new(move |()| ed.edit("", |f| model::remove_cover(f, id))),
                    ),
                ]
            });
            view! { <Drop label="Picture".to_string() choices /> }.into_any()
        } else {
            tool("Picture", "Choose a picture for the card", move || {
                choose.run(())
            })
            .into_any()
        }
    };
    view! {
        {marker}
        {picture}
    }
    .into_any()
}

fn main_tools(ed: Editor) -> AnyView {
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
    // A showcase has no per-item colours, so its choice is the one fill or the brand's surface.
    let colours: &'static [(ItemColors, &str)] = if timeline {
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
        {numbering}
        <Drop label="Item colours".to_string() choices />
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
        let mut list = vec![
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
        list.push((
            "Paste (Ctrl+V)".to_string(),
            false,
            Callback::new(move |()| ui.paste.run(())),
        ));
        list
    });
    view! { <Drop label="+ Add".to_string() choices /> }
}

#[component]
pub fn Toolbar(ed: Editor, ui: CanvasUi, #[prop(into)] screen: Signal<ScreenKey>) -> impl IntoView {
    let showing = Memo::new(move |_| {
        if let Some(path) = ui.editing.get() {
            return Showing::Typing(path);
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
    let controls = move || match showing.get() {
        Showing::Typing(path) => {
            let set = Callback::new(move |to| ui.typing_style.set(to));
            style_controls(ui.typing_style.into(), move |s| heavy(path, s), set).into_any()
        }
        Showing::Layer(id) => layer_tools(ed, ui, id),
        Showing::Item(id) => item_tools(ed, ui, id),
        Showing::Screen(ScreenKey::Main) => main_tools(ed),
        Showing::Screen(_) => ().into_any(),
    };
    let add = move || (!matches!(showing.get(), Showing::Typing(_))).then(|| view! { <Add ui /> });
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
            {controls}
            <span class="fx-tool-space"></span>
            {add}
        </div>
    }
}

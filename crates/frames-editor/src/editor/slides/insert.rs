//! The right panel opened by "Insert" in the menu bar: tiles that put something on the slide.

use super::{slider, tools::icon_grid, Pick, SlideKind, State};
use crate::icons::Icon;
use frames_core::{LayerShape, Table};
use leptos::prelude::*;
use uuid::Uuid;

/// What the Insert panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    Tiles,
    Icons,
}

/// A panel title with a back arrow before it and × after it.
pub(super) fn back_heading(
    words: &'static str,
    back: impl Fn() + 'static,
    close: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <div class="sd-panel-head">
            <button type="button" class="fx-icon-btn" title="Back" aria-label="Back" on:click=move |_| back()>
                <Icon name="back" />
            </button>
            <h2 class="fx-props-title sd-grow">{words}</h2>
            <button type="button" class="fx-icon-btn" title="Close (Esc)" aria-label="Close" on:click=move |_| close()>
                "×"
            </button>
        </div>
    }
}

fn tile(
    icon: &'static str,
    words: &'static str,
    enabled: bool,
    run: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button type="button" class="sd-insert-tile" disabled=!enabled on:click=move |_| run()>
            <Icon name=icon />
            <span>{words}</span>
        </button>
    }
}

fn group(words: &'static str, tiles: impl IntoView + 'static) -> impl IntoView {
    view! {
        <h3 class="fx-props-sub">{words}</h3>
        <div class="sd-insert-grid">{tiles}</div>
    }
}

pub(super) fn panel(state: State) -> impl IntoView {
    let close = move || state.insert.set(None);
    let logo = state.deck.with_untracked(|d| d.theme.logo.is_some());
    view! {
        <aside class="sd-panel sd-frame" aria-label="Insert">
            {slider::heading("Insert", close)}
            {group("Text", tile("text", "Text", true, move || state.insert_text()))}
            {group(
                "Media",
                view! {
                    {tile("picture", "Picture", true, move || state.picking.set(Some(Pick::Picture)))}
                    {tile("video", "Video", true, move || state.picking.set(Some(Pick::Video)))}
                    {tile("map", "Map", true, move || state.mapping.set(Some((Uuid::nil(), None))))}
                },
            )}
            {group(
                "Shapes",
                view! {
                    {tile("rectangle", "Polygon", true, move || state.insert_shape(LayerShape::Rect))}
                    {tile("circle", "Circle", true, move || state.insert_shape(LayerShape::Circle))}
                    {tile("line", "Line", true, move || state.insert_shape(LayerShape::Line))}
                },
            )}
            {group(
                "Brand",
                tile("logo", "Logo", logo, move || state.insert(SlideKind::Logo, 14.0, 9.0)),
            )}
            {group(
                "More",
                view! {
                    {tile("table", "Table", true, move || {
                        let size = state
                            .deck
                            .with_untracked(|d| 28 * d.width.min(d.height) / 1080);
                        state.insert(SlideKind::Table(Box::new(Table::new(3, 3, size))), 50.0, 30.0);
                    })}
                    {tile("smile", "Icon", true, move || state.insert.set(Some(View::Icons)))}
                    {tile("slider", "Media slider", true, move || slider::insert(state))}
                },
            )}
        </aside>
    }
}

/// Every icon, to put one on the slide; the panel stays open for the next.
pub(super) fn icon_panel(state: State) -> impl IntoView {
    let pick = Callback::new(move |name: &'static str| {
        state.insert(
            SlideKind::Icon {
                icon: name.to_string(),
                ink: Default::default(),
            },
            8.0,
            14.0,
        );
    });
    view! {
        <aside class="sd-panel sd-frame" aria-label="Insert an icon">
            {back_heading(
                "Icon",
                move || state.insert.set(Some(View::Tiles)),
                move || state.insert.set(None),
            )}
            {icon_grid(None, pick)}
        </aside>
    }
}

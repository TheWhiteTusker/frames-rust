//! Leptos components that draw a frame. Shared by the editor preview, gallery thumbnails and the
//! player, so all three look identical.
// The nested views of the showcase styles make long types.
#![recursion_limit = "512"]

mod attachments;
mod caret;
mod cases;
#[cfg(test)]
mod contrast_tests;
mod deck;
mod design;
mod edit;
mod fonts;
mod icons;
mod items;
mod layer;
pub mod layouts;
mod mapview;
mod media;
mod pan;
mod player;
mod remote;
mod rich;
mod showcase;
mod stage;
mod still;
mod styled;
mod timeline;
mod touch;
mod video;
mod views;
mod welcome;

pub use caret::{caret_at_end, double_press, place_caret, select_all, set_press, Press};
pub use deck::{DeckPlayer, SlideStill};
pub use design::cell_text_colour;
pub use design::{
    design_background, design_box_style, design_content, design_page_style, design_text_style,
    DesignPage, DesignPlayer, DesignStill, Letterbox, PageTouches,
};
pub use edit::{edit_ctx, EditCtx, EditOff, EditText, Field, NodePath};
pub use edit::{readable, ScreenText};
pub use icons::{icon_path, MarkerIcon};
pub use items::layout_of;
pub use layer::{layer_behind, Box4};
pub use media::{api_url, media_url, MediaKinds, SmallPictures};
pub use player::Player;
pub use player::{STEP_NEXT, STEP_PREVIOUS};
pub use rich::paragraphs_html;
pub use stage::{theme_vars, Stage};
pub use still::{Still, StillScreen, Styles};
pub use timeline::layout as timeline_layout;
pub use touch::shown_box;
pub use touch::{TouchMark, TouchPopup};
pub use views::ShownPicture;

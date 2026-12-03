//! Leptos components that draw a frame. Shared by the editor preview, gallery thumbnails and the
//! player, so all three look identical.

mod attachments;
mod design;
mod edit;
mod icons;
mod items;
pub mod layouts;
mod mapview;
mod media;
mod pan;
mod player;
mod remote;
mod stage;
mod still;
mod styled;
mod timeline;
mod views;

pub use design::{DesignPage, DesignPlayer, DesignStill, Letterbox};
pub use edit::{edit_ctx, EditCtx, EditOff, EditText, Field, NodePath};
pub use icons::{icon_path, MarkerIcon};
pub use items::layout_of;
pub use media::MediaKinds;
pub use player::Player;
pub use stage::Stage;
pub use still::{Still, StillScreen, Styles};
pub use timeline::layout as timeline_layout;

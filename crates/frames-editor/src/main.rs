mod api;
mod app;
mod brands;
mod brands_tab;
mod dialogs;
mod dom;
mod editor;
mod gallery;
mod icons;
mod library;
mod pages;
mod pickers;
mod shell;
mod tabs;
mod templates;
mod themes;
mod ui;
mod wizard;

use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(app::App);
}

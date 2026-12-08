use crate::{
    brands::BrandPage,
    brands_tab::BrandsTab,
    editor::{EditPage, EditTemplatePage, SlidesPage},
    home::{DashboardPage, TemplatesPage, TypePage, YoursPage},
    library::MediaPage,
    pages::{NotFound, OldCompanyAddress},
    shell::Shell,
    wizard::WizardPage,
};
use frames_render::Styles;
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use leptos_router::{
    components::{Redirect, Route, Router, Routes},
    path,
};

/// Every Frames page and its address. Nex can mount this inside its own router and shell.
#[component]
pub fn FramesRoutes() -> impl IntoView {
    view! {
        <Routes fallback=NotFound>
            <Route path=path!("/") view=|| view! { <Redirect path="/frames" /> } />
            <Route path=path!("/frames") view=DashboardPage />
            <Route path=path!("/frames/templates") view=TemplatesPage />
            <Route path=path!("/frames/yours") view=YoursPage />
            <Route path=path!("/frames/settings") view=BrandsTab />
            <Route path=path!("/frames/templates/:type") view=TypePage />
            <Route path=path!("/frames/templates/:id/edit") view=EditTemplatePage />
            <Route path=path!("/frames/brands") view=|| view! { <Redirect path="/frames/settings" /> } />
            <Route path=path!("/frames/brands/:id") view=BrandPage />
            <Route path=path!("/frames/media") view=MediaPage />
            <Route path=path!("/new") view=WizardPage />
            <Route path=path!("/edit/:slug") view=EditPage />
            // The new editor, being built: nothing links to it yet.
            <Route path=path!("/slides/:slug") view=SlidesPage />
            // Earlier addresses.
            <Route path=path!("/c/:company/*any") view=OldCompanyAddress />
            <Route path=path!("/companies") view=|| view! { <Redirect path="/frames/settings" /> } />
            <Route path=path!("/brands") view=|| view! { <Redirect path="/frames/settings" /> } />
            <Route path=path!("/templates") view=|| view! { <Redirect path="/frames/templates" /> } />
            <Route path=path!("/media") view=|| view! { <Redirect path="/frames/media" /> } />
        </Routes>
    }
}

#[component]
pub fn App() -> impl IntoView {
    // Enter in a text field never submits a form or confirms a dialog. The map's address search is
    // the one box where Enter does something: it searches.
    let enter = window_event_listener(leptos::ev::keydown, |e| {
        let in_form = e.key() == "Enter"
            && e.target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.form())
                .is_some_and(|f| !f.class_list().contains("fx-map-search"));
        if in_form {
            e.prevent_default();
        }
    });
    on_cleanup(move || enter.remove());
    view! {
        // The renderer's stylesheet, once, for the thumbnails.
        <Styles />
        <Router>
            <Shell>
                <FramesRoutes />
            </Shell>
        </Router>
    }
}

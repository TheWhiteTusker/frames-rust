use crate::{
    brands::BrandPage,
    brands_tab::BrandsTab,
    editor::{EditPage, EditTemplatePage},
    gallery::GalleryPage,
    library::MediaPage,
    pages::{NotFound, OldCompanyAddress},
    shell::Shell,
    templates::TemplatesTab,
    wizard::WizardPage,
};
use frames_render::Styles;
use leptos::prelude::*;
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
            <Route path=path!("/frames") view=GalleryPage />
            <Route path=path!("/frames/templates") view=TemplatesTab />
            <Route path=path!("/frames/templates/:id/edit") view=EditTemplatePage />
            <Route path=path!("/frames/brands") view=BrandsTab />
            <Route path=path!("/frames/brands/:id") view=BrandPage />
            <Route path=path!("/frames/media") view=MediaPage />
            <Route path=path!("/new") view=WizardPage />
            <Route path=path!("/edit/:slug") view=EditPage />
            // Earlier addresses.
            <Route path=path!("/c/:company/*any") view=OldCompanyAddress />
            <Route path=path!("/companies") view=|| view! { <Redirect path="/frames/brands" /> } />
            <Route path=path!("/brands") view=|| view! { <Redirect path="/frames/brands" /> } />
            <Route path=path!("/templates") view=|| view! { <Redirect path="/frames/templates" /> } />
            <Route path=path!("/media") view=|| view! { <Redirect path="/frames/media" /> } />
        </Routes>
    }
}

#[component]
pub fn App() -> impl IntoView {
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

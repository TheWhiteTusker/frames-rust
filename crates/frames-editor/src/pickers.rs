//! Pieces shared by the places that pick a brand: brands are always grouped under their company.

/// Themes are hidden for now: each brand has one look, edited on its page. The tables, the API and
/// the screens stay, so turning this on brings them back.
pub const SHOW_THEMES: bool = false;

/// DIY is hidden: it can't be chosen when making a frame or browsing templates. Saved DIY frames
/// still open, and the DIY code stays, so turning this on brings it back.
pub const SHOW_DIY: bool = false;

use crate::api::BrandGroup;
use leptos::prelude::*;

/// `<optgroup>`s of brands, one per company, to put inside a `<select>`. `selected` is the brand
/// id (as text) that should show as chosen.
#[component]
pub fn BrandOptions(
    #[prop(into)] groups: Signal<Vec<BrandGroup>>,
    #[prop(into)] selected: Signal<String>,
) -> impl IntoView {
    move || {
        groups
            .get()
            .into_iter()
            .map(|g| {
                let options = g
                    .brands
                    .into_iter()
                    .map(|b| {
                        let id = b.id.to_string();
                        let on = selected.get_untracked() == id;
                        view! { <option value=id selected=on>{b.name}</option> }
                    })
                    .collect_view();
                view! { <optgroup label=g.company.name>{options}</optgroup> }
            })
            .collect_view()
    }
}

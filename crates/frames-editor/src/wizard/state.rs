//! Everything the person has chosen so far, shared by the steps and the live preview.

use super::presets::{DEFAULT_PRESET, PRESETS};
use crate::api::{self, BrandItem, TemplateItem, ThemeItem};
use frames_core::{Extras, FrameKind, Interaction, MainType, ShowKind, Theme};
use leptos::{prelude::*, task::spawn_local};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Screen,
    Type,
    Brand,
    MainType,
    Template,
    Extras,
    Name,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Screen => "Screen",
            Step::Type => "Type",
            Step::Brand => "Brand",
            Step::MainType => "Layout",
            Step::Template => "Template",
            Step::Extras => "Extras",
            Step::Name => "Name",
        }
    }
}

/// Design frames skip the interactive-only steps. The type step shows only when there is a choice.
pub fn steps_for(kind: Option<FrameKind>, blank: bool) -> Vec<Step> {
    let mut steps = match kind {
        Some(FrameKind::Design) => vec![Step::Screen, Step::Type, Step::Brand, Step::Name],
        _ => vec![
            Step::Screen,
            Step::Type,
            Step::Brand,
            Step::MainType,
            Step::Template,
            Step::Extras,
            Step::Name,
        ],
    };
    steps.retain(|s| crate::pickers::SHOW_DIY || *s != Step::Type);
    // Designed from scratch: no template to pick, nothing to add.
    if blank && kind != Some(FrameKind::Design) {
        steps.retain(|s| !matches!(s, Step::Template | Step::Extras));
    }
    steps
}

#[derive(Clone)]
pub enum UploadState {
    Sending,
    Done(Uuid, String),
    Failed(String),
}

#[derive(Clone)]
pub struct Upload {
    pub key: u32,
    pub name: String,
    pub state: UploadState,
}

#[derive(Clone, Copy)]
pub struct Wizard {
    /// Screen size in pixels.
    pub size: RwSignal<(u32, u32)>,
    /// The chosen preset, or `None` for a custom size.
    pub preset: RwSignal<Option<usize>>,
    /// True while the custom size boxes hold something that isn't a valid size.
    pub custom_invalid: RwSignal<bool>,
    pub kind: RwSignal<Option<FrameKind>>,
    /// The chosen brand (the company's default unless changed).
    pub brand: RwSignal<Option<Uuid>>,
    /// The chosen theme of that brand (its default unless changed).
    pub theme_id: RwSignal<Option<Uuid>>,
    pub themes: RwSignal<Vec<ThemeItem>>,
    pub brands: RwSignal<Vec<BrandItem>>,
    /// The same brands, grouped under their companies.
    pub groups: RwSignal<Vec<api::BrandGroup>>,
    pub brands_error: RwSignal<Option<String>>,
    pub main_type: RwSignal<Option<MainType>>,
    /// Which kind of showcase, where the main type is one.
    pub show: RwSignal<ShowKind>,
    pub template: RwSignal<Option<Uuid>>,
    /// "Design it yourself": one empty slide instead of a layout.
    pub blank: RwSignal<bool>,
    /// `None` while loading.
    pub templates: RwSignal<Option<Result<Vec<TemplateItem>, String>>>,
    pub extras: RwSignal<Extras>,
    pub uploads: RwSignal<Vec<Upload>>,
    pub next_upload: RwSignal<u32>,
    pub name: RwSignal<String>,
    pub interaction: RwSignal<Interaction>,
}

impl Wizard {
    pub fn new(kind: Option<FrameKind>) -> Self {
        let preset = &PRESETS[DEFAULT_PRESET];
        Self {
            size: RwSignal::new((preset.width, preset.height)),
            preset: RwSignal::new(Some(DEFAULT_PRESET)),
            custom_invalid: RwSignal::new(false),
            kind: RwSignal::new(kind),
            brand: RwSignal::new(None),
            theme_id: RwSignal::new(None),
            themes: RwSignal::new(Vec::new()),
            brands: RwSignal::new(Vec::new()),
            groups: RwSignal::new(Vec::new()),
            brands_error: RwSignal::new(None),
            main_type: RwSignal::new(None),
            show: RwSignal::new(ShowKind::Products),
            template: RwSignal::new(None),
            blank: RwSignal::new(false),
            templates: RwSignal::new(None),
            extras: RwSignal::new(Extras::default()),
            uploads: RwSignal::new(Vec::new()),
            next_upload: RwSignal::new(0),
            name: RwSignal::new(String::new()),
            interaction: RwSignal::new(Interaction::Touch),
        }
    }

    pub fn brand_item(&self) -> Option<BrandItem> {
        let id = self.brand.get()?;
        self.brands
            .with(|list| list.iter().find(|b| b.id == id).cloned())
    }

    /// The colours and fonts the preview shows: the chosen theme, else the brand's palette look.
    pub fn theme(&self) -> Theme {
        let chosen = self.theme_id.get().and_then(|id| {
            self.themes
                .with(|l| l.iter().find(|t| t.id == id).map(|t| t.resolved.clone()))
        });
        chosen
            .or_else(|| self.brand_item().map(|b| b.theme()))
            .unwrap_or_default()
    }

    /// "No brand": the plain default look.
    pub fn choose_no_brand(&self) {
        self.brand.set(None);
        self.theme_id.set(None);
        self.themes.set(Vec::new());
    }

    /// Picks a brand and loads its themes, preselecting the default one.
    pub fn choose_brand(&self, id: Uuid) {
        self.brand.set(Some(id));
        self.theme_id.set(None);
        self.themes.set(Vec::new());
        let (themes, theme_id, brand) = (self.themes, self.theme_id, self.brand);
        spawn_local(async move {
            if let Ok(list) = api::themes(id).await {
                if brand.get_untracked() == Some(id) {
                    theme_id.set(
                        list.iter()
                            .find(|t| t.is_default)
                            .or(list.first())
                            .map(|t| t.id),
                    );
                    themes.set(list);
                }
            }
        });
    }
}

const LAST_BRAND_KEY: &str = "frames.last-brand";

/// The brand used for the last frame made: a brand id, or "none".
pub fn last_brand() -> Option<String> {
    leptos::web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(LAST_BRAND_KEY)
        .ok()?
}

pub fn remember_brand(brand: Option<Uuid>) {
    if let Some(Ok(Some(storage))) = leptos::web_sys::window().map(|w| w.local_storage()) {
        let _ = storage.set_item(
            LAST_BRAND_KEY,
            &brand.map_or("none".to_string(), |b| b.to_string()),
        );
    }
}

/// Keeps `templates` in step with the brand and layout chosen, and preselects a default.
pub fn watch_templates(w: Wizard) {
    let latest = StoredValue::new(0u32);
    Effect::new(move |_| {
        let (kind, main, brand) = (w.kind.get(), w.main_type.get(), w.brand.get());
        let show = w.show.get();
        if w.blank.get() {
            w.templates.set(None);
            return;
        }
        let Some(main) = main.filter(|_| kind == Some(FrameKind::Interactive)) else {
            w.templates.set(None);
            return;
        };
        w.templates.set(None);
        latest.update_value(|n| *n += 1);
        let mine = latest.get_value();
        spawn_local(async move {
            let result = api::templates(brand, main).await;
            if latest.get_value() != mine {
                return;
            }
            if let Ok(list) = &result {
                // Only templates of the chosen kind: Case studies, Feedback and Welcome screens
                // are showcases too.
                let fits =
                    |t: &&api::TemplateItem| main != MainType::Showcase || t.show_kind() == show;
                // Keep the pick if it is still on offer; otherwise the plain starting point.
                let keep = w
                    .template
                    .get_untracked()
                    .filter(|id| list.iter().filter(fits).any(|t| t.id == *id));
                let fallback = list
                    .iter()
                    .filter(fits)
                    .find(|t| t.plain)
                    .or_else(|| list.iter().filter(fits).find(|t| t.builtin))
                    .or_else(|| list.iter().find(fits))
                    .map(|t| t.id);
                w.template.set(keep.or(fallback));
            }
            w.templates.set(Some(result));
        });
    });
}

pub fn valid_side(n: u32) -> bool {
    (frames_core::MIN_SIDE..=frames_core::MAX_SIDE).contains(&n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn design_frames_skip_interactive_steps() {
        let type_step = usize::from(crate::pickers::SHOW_DIY);
        assert_eq!(
            steps_for(Some(FrameKind::Design), false).len(),
            3 + type_step
        );
        assert_eq!(
            steps_for(Some(FrameKind::Interactive), false).len(),
            6 + type_step
        );
        assert!(!steps_for(Some(FrameKind::Design), false).contains(&Step::Template));
        // Before a type is chosen the full list shows, so the progress bar doesn't jump back.
        assert_eq!(steps_for(None, false).len(), 6 + type_step);
        assert!(!steps_for(Some(FrameKind::Interactive), true).contains(&Step::Template));
    }

    #[test]
    fn side_limits() {
        assert!(!valid_side(199) && valid_side(200) && valid_side(7680) && !valid_side(7681));
    }
}

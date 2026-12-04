//! Company → Brand → Theme.
//!
//! A brand is the shared identity (palette, logos, fonts). A theme is one complete look built from
//! it: colour roles that point at palette colours (or hold a custom hex), fonts, type scale and
//! shape tokens. `ThemeDef::resolve` fills in every hex and gives the flat [`ResolvedTheme`]
//! (today's `Theme`), which is all the renderer and the frames ever see.

use crate::{MediaId, Theme};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type ColorId = Uuid;

/// The theme the renderer and frames use: every colour a plain hex.
pub type ResolvedTheme = Theme;

/// The fonts bundled with the app (served from `/fonts`). Nothing else can be chosen.
pub const BUNDLED_FONTS: [&str; 11] = [
    "Archivo",
    "Archivo Expanded",
    "Arimo",
    "Inter",
    "Roboto",
    "Open Sans",
    "Montserrat",
    "Poppins",
    "Lato",
    "DM Sans",
    "Playfair Display",
];

/// The bundled font to draw with for a name saved in content. A name that is not bundled gets the
/// nearest one: Arial-like sans-serifs get Arimo, serifs Playfair Display, anything else Inter.
pub fn nearest_font(name: &str) -> &'static str {
    let name = name.trim();
    if let Some(f) = BUNDLED_FONTS.iter().find(|f| f.eq_ignore_ascii_case(name)) {
        return f;
    }
    match name.to_ascii_lowercase().as_str() {
        "sans-serif" | "system-ui" | "arial" | "helvetica" => "Arimo",
        "serif" | "georgia" | "times" | "times new roman" => "Playfair Display",
        _ => "Inter",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PaletteColor {
    pub id: ColorId,
    pub name: String,
    pub hex: String,
}

/// A named logo version such as "Light", "Dark" or "Icon".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Logo {
    pub name: String,
    pub media: MediaId,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BrandFonts {
    pub heading: String,
    pub body: String,
}

impl Default for BrandFonts {
    fn default() -> Self {
        Self {
            heading: "Archivo".into(),
            body: "Inter".into(),
        }
    }
}

/// What a theme needs from its brand.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Brand {
    pub name: String,
    pub tagline: String,
    pub palette: Vec<PaletteColor>,
    pub logos: Vec<Logo>,
    pub fonts: BrandFonts,
}

impl Brand {
    /// A new brand's palette: the six role colours of the default look, named for their job.
    pub fn starter_palette() -> Vec<PaletteColor> {
        let t = Theme::default();
        [
            ("Background", t.background),
            ("Surface", t.surface),
            ("Text", t.text),
            ("Muted", t.muted),
            ("Accent", t.accent),
            ("Accent text", t.accent_text),
        ]
        .into_iter()
        .map(|(name, hex)| PaletteColor {
            id: Uuid::new_v4(),
            name: name.into(),
            hex,
        })
        .collect()
    }

    pub fn color(&self, id: ColorId) -> Option<&PaletteColor> {
        self.palette.iter().find(|c| c.id == id)
    }
}

/// A colour in a theme: a palette colour (follows edits to it) or a fixed hex.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ColorRef {
    Palette(ColorId),
    Custom(String),
}

impl ColorRef {
    pub fn palette_id(&self) -> Option<ColorId> {
        match self {
            ColorRef::Palette(id) => Some(*id),
            ColorRef::Custom(_) => None,
        }
    }

    /// The hex it stands for; a palette colour that no longer exists falls back to `fallback`.
    pub fn resolve(&self, brand: &Brand, fallback: &str) -> String {
        match self {
            ColorRef::Palette(id) => brand
                .color(*id)
                .map_or_else(|| fallback.to_string(), |c| c.hex.clone()),
            ColorRef::Custom(hex) => hex.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TypePreset {
    Compact,
    #[default]
    Standard,
    Large,
    /// Fine-tuned under "Advanced".
    Custom,
}

/// One text size (px at a 1080 px tall frame) and its line height (a multiple of the size).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct TypeStep {
    pub size: f64,
    pub line: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TypeScale {
    pub preset: TypePreset,
    pub display: TypeStep,
    pub heading: TypeStep,
    pub subheading: TypeStep,
    pub body: TypeStep,
    pub caption: TypeStep,
}

impl TypeScale {
    pub fn preset(preset: TypePreset) -> Self {
        let k = match preset {
            TypePreset::Compact => 0.85,
            TypePreset::Standard | TypePreset::Custom => 1.0,
            TypePreset::Large => 1.2,
        };
        let step = |size: f64, line: f64| TypeStep {
            size: (size * k).round(),
            line,
        };
        Self {
            preset,
            display: step(96.0, 1.05),
            heading: step(56.0, 1.1),
            subheading: step(34.0, 1.2),
            body: step(26.0, 1.4),
            caption: step(20.0, 1.3),
        }
    }

    /// The size in px for a frame `frame_height` px tall.
    pub fn px(step: TypeStep, frame_height: u32) -> f64 {
        step.size * f64::from(frame_height) / 1080.0
    }
}

impl Default for TypeScale {
    fn default() -> Self {
        Self::preset(TypePreset::Standard)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ThemeDef {
    pub background: ColorRef,
    pub surface: ColorRef,
    pub text: ColorRef,
    pub muted: ColorRef,
    pub accent: ColorRef,
    pub accent_text: ColorRef,
    /// Colours for consecutive timeline items and chart series; empty means "derive from accent".
    pub sequence: Vec<ColorRef>,
    /// Empty means the brand's font.
    pub heading_font: String,
    pub body_font: String,
    pub heading_weight: u16,
    pub body_weight: u16,
    pub type_scale: TypeScale,
    pub radius: u32,
    /// The base spacing unit, in px at a 1080 px tall frame.
    pub spacing: u32,
    pub border_width: u32,
    /// The name of the brand logo this theme uses; empty for none.
    pub logo: String,
}

impl Default for ThemeDef {
    fn default() -> Self {
        let t = Theme::default();
        Self {
            background: ColorRef::Custom(t.background),
            surface: ColorRef::Custom(t.surface),
            text: ColorRef::Custom(t.text),
            muted: ColorRef::Custom(t.muted),
            accent: ColorRef::Custom(t.accent),
            accent_text: ColorRef::Custom(t.accent_text),
            sequence: Vec::new(),
            heading_font: String::new(),
            body_font: String::new(),
            heading_weight: 700,
            body_weight: 400,
            type_scale: TypeScale::default(),
            radius: t.radius,
            spacing: 8,
            border_width: 0,
            logo: String::new(),
        }
    }
}

impl ThemeDef {
    /// A theme that points at the brand's palette by role, matching names such as "Accent".
    /// Roles with no matching colour stay on the default hex.
    pub fn from_palette(brand: &Brand) -> Self {
        let find = |name: &str, base: ColorRef| {
            brand
                .palette
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map_or(base, |c| ColorRef::Palette(c.id))
        };
        let d = Self::default();
        Self {
            background: find("Background", d.background),
            surface: find("Surface", d.surface),
            text: find("Text", d.text),
            muted: find("Muted", d.muted),
            accent: find("Accent", d.accent),
            accent_text: find("Accent text", d.accent_text),
            ..Self::default()
        }
    }

    /// Every palette colour this theme uses.
    pub fn palette_ids(&self) -> Vec<ColorId> {
        [
            &self.background,
            &self.surface,
            &self.text,
            &self.muted,
            &self.accent,
        ]
        .into_iter()
        .chain(&self.sequence)
        .filter_map(ColorRef::palette_id)
        .collect()
    }

    pub fn resolve(&self, brand: &Brand) -> ResolvedTheme {
        let d = Theme::default();
        let font = |own: &str, brands: &str| if own.is_empty() { brands } else { own }.to_string();
        ResolvedTheme {
            // The server fills in the name: a core brand has none.
            brand_name: String::new(),
            background: self.background.resolve(brand, &d.background),
            surface: self.surface.resolve(brand, &d.surface),
            text: self.text.resolve(brand, &d.text),
            muted: self.muted.resolve(brand, &d.muted),
            accent: self.accent.resolve(brand, &d.accent),
            // Never a chosen colour: text on the accent is whatever can be read on it.
            accent_text: crate::contrast_text(&self.accent.resolve(brand, &d.accent)),
            sequence: self
                .sequence
                .iter()
                .map(|c| c.resolve(brand, &d.accent))
                .collect(),
            heading_font: font(&self.heading_font, &brand.fonts.heading),
            body_font: font(&self.body_font, &brand.fonts.body),
            heading_weight: self.heading_weight,
            body_weight: self.body_weight,
            type_scale: self.type_scale.clone(),
            radius: self.radius,
            spacing: self.spacing,
            border_width: self.border_width,
            logo: brand
                .logos
                .iter()
                .find(|l| l.name == self.logo)
                .map(|l| l.media),
            palette: brand.palette.iter().map(|c| c.hex.clone()).collect(),
            plain_items: false,
        }
    }
}

/// WCAG contrast ratio between two hex colours (1 to 21); `None` if either is not a hex colour.
pub fn contrast_ratio(a: &str, b: &str) -> Option<f64> {
    let (la, lb) = (
        crate::timeline::luminance(a)?,
        crate::timeline::luminance(b)?,
    );
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    Some((hi + 0.05) / (lo + 0.05))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brand() -> Brand {
        Brand {
            name: "Drava".into(),
            palette: Brand::starter_palette(),
            ..Brand::default()
        }
    }

    #[test]
    fn palette_colours_resolve_and_follow_edits() {
        let mut brand = brand();
        let theme = ThemeDef::from_palette(&brand);
        assert_eq!(theme.resolve(&brand).accent, Theme::default().accent);
        let accent = brand
            .palette
            .iter_mut()
            .find(|c| c.name == "Accent")
            .unwrap();
        accent.hex = "#92ff5f".into();
        assert_eq!(theme.resolve(&brand).accent, "#92ff5f");
    }

    #[test]
    fn a_missing_palette_colour_falls_back_instead_of_failing() {
        let theme = ThemeDef {
            accent: ColorRef::Palette(Uuid::new_v4()),
            ..ThemeDef::default()
        };
        assert_eq!(theme.resolve(&brand()).accent, Theme::default().accent);
    }

    #[test]
    fn themes_use_the_brand_fonts_unless_they_set_their_own() {
        let mut theme = ThemeDef::default();
        assert_eq!(theme.resolve(&brand()).heading_font, "Archivo");
        theme.heading_font = "Inter".into();
        assert_eq!(theme.resolve(&brand()).heading_font, "Inter");
    }

    #[test]
    fn colour_refs_and_old_tokens_round_trip() {
        let json = r##"{"accent":{"palette":"00000000-0000-0000-0000-000000000001"},"radius":12}"##;
        let theme: ThemeDef = serde_json::from_str(json).unwrap();
        assert_eq!(theme.radius, 12);
        assert_eq!(theme.body_weight, 400);
        let again: ThemeDef =
            serde_json::from_str(&serde_json::to_string(&theme).unwrap()).unwrap();
        assert_eq!(again, theme);
        assert_eq!(
            serde_json::to_value(ColorRef::Custom("#fff".into())).unwrap(),
            serde_json::json!({ "custom": "#fff" })
        );
    }

    #[test]
    fn type_scale_presets_and_scaling() {
        assert!(
            TypeScale::preset(TypePreset::Large).body.size
                > TypeScale::preset(TypePreset::Compact).body.size
        );
        let body = TypeScale::default().body;
        assert_eq!(TypeScale::px(body, 2160), body.size * 2.0);
    }

    #[test]
    fn contrast_ratio_matches_wcag() {
        assert!((contrast_ratio("#000000", "#ffffff").unwrap() - 21.0).abs() < 0.01);
        assert!(contrast_ratio("#777777", "#808080").unwrap() < 1.5);
    }

    #[test]
    fn old_frames_without_the_new_theme_fields_still_load() {
        let theme: Theme = serde_json::from_str(r##"{"accent":"#ff0000"}"##).unwrap();
        assert_eq!(theme.accent, "#ff0000");
        assert_eq!(theme.body_weight, 400);
        assert!(theme.sequence.is_empty());
    }
}

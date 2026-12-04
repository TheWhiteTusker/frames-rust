//! Timeline styles: which layout a timeline uses, how an item's marker looks, the colours items
//! take from the theme, and the placeholder content each style starts with.

use crate::{Detail, MediaId, Theme, TimelineEvent};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// How a timeline is drawn. Every style shows the same content.
///
/// To add a style: add a variant here (with its label, capacity and placeholder marker), then one
/// layout function in `frames-render/src/layouts.rs` and one arm in its `plan()` match.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TimelineLayout {
    /// Cards alternating above and below a straight line.
    #[default]
    Cards,
    Chain,
    TabCards,
    Road,
    Pins,
    Journey,
    Honeycomb,
    Branches,
    Wave,
}

impl TimelineLayout {
    pub const ALL: [TimelineLayout; 9] = [
        TimelineLayout::Cards,
        TimelineLayout::Chain,
        TimelineLayout::TabCards,
        TimelineLayout::Road,
        TimelineLayout::Pins,
        TimelineLayout::Journey,
        TimelineLayout::Honeycomb,
        TimelineLayout::Branches,
        TimelineLayout::Wave,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TimelineLayout::Cards => "Cards",
            TimelineLayout::Chain => "Chain",
            TimelineLayout::TabCards => "Tab cards",
            TimelineLayout::Road => "Road",
            TimelineLayout::Pins => "Pins",
            TimelineLayout::Journey => "Journey",
            TimelineLayout::Honeycomb => "Honeycomb",
            TimelineLayout::Branches => "Branches",
            TimelineLayout::Wave => "Wave",
        }
    }

    /// How many items fit in one view of a 16:9 frame; more are paged.
    fn base_capacity(self) -> usize {
        match self {
            TimelineLayout::Cards => 4,
            TimelineLayout::Chain | TimelineLayout::Journey => 6,
            TimelineLayout::TabCards | TimelineLayout::Road | TimelineLayout::Pins => 5,
            TimelineLayout::Honeycomb | TimelineLayout::Branches | TimelineLayout::Wave => 7,
        }
    }

    /// Items per view for a frame of this size. Wide frames (video walls) take more, square-ish
    /// frames take fewer; portrait frames keep the count and turn the line vertical or add rows.
    pub fn max_per_view(self, width: u32, height: u32) -> usize {
        let base = self.base_capacity();
        let ratio = f64::from(width) / f64::from(height.max(1));
        if (0.8..1.2).contains(&ratio) {
            return ((base as f64) * 0.7).round() as usize;
        }
        if ratio < 1.5 {
            return base;
        }
        let factor = (ratio / (16.0 / 9.0)).clamp(1.0, 1.8);
        ((base as f64) * factor).round() as usize
    }

    /// The marker that suits the style, used by its placeholder content.
    fn placeholder_marker(self, i: usize) -> Marker {
        match self {
            TimelineLayout::Chain
            | TimelineLayout::Pins
            | TimelineLayout::Honeycomb
            | TimelineLayout::Branches => {
                Marker::Icon(ICON_IDS[(i * 7) % ICON_IDS.len()].to_string())
            }
            _ => Marker::Year,
        }
    }
}

/// What an item shows inside its shape on the timeline.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Marker {
    /// The year (or date label).
    #[default]
    Year,
    /// One of the bundled outline icons, by name (see `ICON_IDS`).
    Icon(String),
    /// A picture, cropped to the shape.
    Image(MediaId),
}

/// The bundled icon set. The renderer draws each of these itself (`frames-render/src/icons.rs`).
pub const ICON_IDS: [&str; 43] = [
    "star",
    "flag",
    "heart",
    "bulb",
    "chart",
    "rocket",
    "trophy",
    "target",
    "key",
    "gear",
    "globe",
    "pin",
    "home",
    "building",
    "factory",
    "cart",
    "tag",
    "gift",
    "mail",
    "phone",
    "chat",
    "user",
    "people",
    "handshake",
    "book",
    "pencil",
    "camera",
    "video",
    "music",
    "leaf",
    "sun",
    "cloud",
    "bolt",
    "shield",
    "lock",
    "clock",
    "calendar",
    "coin",
    "truck",
    "puzzle",
    "search",
    "cpu",
    "film",
];

/// `share` (0 to 1) of `top` over the rest of `under`, as CSS `color-mix` blends them. A colour
/// that is not a hex colour leaves `under` as it is.
pub fn mix(top: &str, under: &str, share: f64) -> String {
    let (Some(a), Some(b)) = (hex_rgb(top), hex_rgb(under)) else {
        return under.to_string();
    };
    let at = |a: f64, b: f64| ((a * share + b * (1.0 - share)) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        at(a.0, b.0),
        at(a.1, b.1),
        at(a.2, b.2)
    )
}

fn hex_rgb(hex: &str) -> Option<(f64, f64, f64)> {
    let h = hex.trim().trim_start_matches('#');
    let (r, g, b) = match h.len() {
        6 => (
            u8::from_str_radix(&h[0..2], 16).ok()?,
            u8::from_str_radix(&h[2..4], 16).ok()?,
            u8::from_str_radix(&h[4..6], 16).ok()?,
        ),
        3 => {
            let d = |i: usize| u8::from_str_radix(&h[i..=i], 16).ok().map(|v| v * 17);
            (d(0)?, d(1)?, d(2)?)
        }
        _ => return None,
    };
    Some((
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    ))
}

fn rgb_hsl((r, g, b): (f64, f64, f64)) -> (f64, f64, f64) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < f64::EPSILON {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < f64::EPSILON {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_hex(h: f64, s: f64, l: f64) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let byte = |v: f64| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r1), byte(g1), byte(b1))
}

/// Relative luminance (0 to 1) of a hex colour.
pub(crate) fn luminance(hex: &str) -> Option<f64> {
    let (r, g, b) = hex_rgb(hex)?;
    let lin = |v: f64| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b))
}

/// The text colour for a fill: white or near-black, whichever reads better on it, and at least
/// 4.5:1. The few mid colours neither can manage get pure black.
pub fn contrast_text(hex: &str) -> String {
    let on = |c: &str| crate::brand::contrast_ratio(c, hex).unwrap_or(0.0);
    if luminance(hex).is_none() {
        return "#ffffff".into();
    }
    let best = if on("#ffffff") >= on("#101418") {
        "#ffffff"
    } else {
        "#101418"
    };
    if on(best) >= 4.5 { best } else { "#000000" }.into()
}

impl Theme {
    /// `n` colours for consecutive items, cycling through the theme's item colours.
    pub fn sequence(&self, n: usize) -> Vec<String> {
        let colours = self.item_palette();
        (0..n).map(|i| colours[i % colours.len()].clone()).collect()
    }

    /// The colours items take: the theme's own list when it has one, otherwise the accent and
    /// then the other brand colours that show up against the background. No colour is made up.
    pub fn item_palette(&self) -> Vec<String> {
        if !self.sequence.is_empty() {
            return self.sequence.clone();
        }
        // A frame saved before the palette was kept uses the theme's own roles.
        let fallback = [&self.muted, &self.surface, &self.accent_text];
        let others: Vec<&String> = if self.palette.is_empty() {
            fallback.to_vec()
        } else {
            self.palette.iter().collect()
        };
        let mut out = vec![self.accent.clone()];
        for c in others {
            let same = |a: &str| a.eq_ignore_ascii_case(c);
            let visible =
                crate::brand::contrast_ratio(c, &self.background).is_some_and(|r| r >= 1.5);
            if visible
                && !same(&self.background)
                && !same(&self.text)
                && !out.iter().any(|o| same(o))
            {
                out.push(c.clone());
            }
        }
        out
    }

    /// The accent and darker and lighter shades of it.
    pub fn accent_tints(&self) -> Vec<String> {
        let Some(rgb) = hex_rgb(&self.accent) else {
            return vec![self.accent.clone()];
        };
        let (h, s, l) = rgb_hsl(rgb);
        [0.0, -0.14, 0.14, -0.24]
            .iter()
            .map(|step| {
                if *step == 0.0 {
                    self.accent.clone()
                } else {
                    hsl_hex(h, s, (l + step).clamp(0.12, 0.82))
                }
            })
            .collect()
    }
}

/// The sample items a style starts with: neutral text, years spaced sensibly, and markers that
/// suit the style. Media slots are empty.
pub fn placeholder_timeline(layout: TimelineLayout, n: usize) -> Vec<TimelineEvent> {
    (0..n)
        .map(|i| TimelineEvent {
            id: Uuid::new_v4(),
            year: 1995 + 5 * i as i32,
            date_label: String::new(),
            custom_label: false,
            filter: None,
            marker: layout.placeholder_marker(i),
            text: "A short line about what happened.".into(),
            colour: Some(i as u32),
            detail: Detail {
                title: "Milestone title".into(),
                ..Detail::default()
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_colours_come_from_the_brand_palette_only() {
        let theme = Theme {
            background: "#FFFFFF".into(),
            text: "#000000".into(),
            accent: "#E31D3E".into(),
            palette: [
                "#FFFFFF", "#4A5565", "#000000", "#6A7282", "#E31D3E", "#A4A2A5",
            ]
            .map(String::from)
            .to_vec(),
            ..Theme::default()
        };
        assert_eq!(
            theme.sequence(5),
            ["#E31D3E", "#4A5565", "#6A7282", "#A4A2A5", "#E31D3E"]
        );
    }

    #[test]
    fn a_new_item_does_not_change_the_other_colours() {
        let mut f =
            crate::InteractiveFrame::new(crate::MainType::Timeline, 1920, 1080, Theme::default());
        let crate::MainView::Timeline { events, .. } = &mut f.main else {
            panic!()
        };
        *events = placeholder_timeline(TimelineLayout::Wave, 3);
        let mut added = events[0].clone();
        added.id = Uuid::new_v4();
        added.colour = None;
        events.insert(1, added);
        f.assign_colours();
        let crate::MainView::Timeline { events, .. } = &f.main else {
            panic!()
        };
        let colours: Vec<_> = events.iter().map(|e| e.colour.unwrap()).collect();
        assert_eq!(colours, [0, 3, 1, 2]);
    }

    #[test]
    fn contrast_text_is_readable() {
        assert_eq!(contrast_text("#ffffff"), "#101418");
        assert_eq!(contrast_text("#101418"), "#ffffff");
        assert_eq!(contrast_text("#E31D3E"), "#ffffff");
        // Every grey and a spread of colours: always readable.
        for v in 0..=255u8 {
            for fill in [
                format!("#{v:02x}{v:02x}{v:02x}"),
                format!("#{v:02x}1d3e"),
                format!("#20{v:02x}60"),
                format!("#4030{v:02x}"),
            ] {
                let ratio = crate::brand::contrast_ratio(&contrast_text(&fill), &fill);
                assert!(ratio.is_some_and(|r| r >= 4.5), "{fill}");
            }
        }
    }

    #[test]
    fn capacity_grows_on_wide_frames_only() {
        let l = TimelineLayout::Wave;
        assert_eq!(l.max_per_view(1920, 1080), 7);
        assert_eq!(l.max_per_view(1080, 1920), 7);
        assert_eq!(l.max_per_view(1080, 1080), 5);
        assert!(l.max_per_view(3840, 1080) > 7);
    }

    #[test]
    fn every_style_has_placeholders() {
        for layout in TimelineLayout::ALL {
            let items = placeholder_timeline(layout, 6);
            assert_eq!(items.len(), 6);
            assert!(items.windows(2).all(|w| w[0].year < w[1].year));
        }
    }
}

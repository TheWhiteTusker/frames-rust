//! Common display sizes, offered in the Screen step until Nex supplies the real screens.
//! TODO: when the screen provider is wired to Nex, list its screens (with their sizes) here too.

pub struct Preset {
    pub group: &'static str,
    pub width: u32,
    pub height: u32,
    pub name: &'static str,
    pub note: &'static str,
}

pub const GROUPS: &[&str] = &[
    "Landscape",
    "Portrait",
    "Video walls",
    "Wide and stretch",
    "Square",
    "Tablet kiosk",
];

const fn preset(
    group: &'static str,
    width: u32,
    height: u32,
    name: &'static str,
    note: &'static str,
) -> Preset {
    Preset {
        group,
        width,
        height,
        name,
        note,
    }
}

pub const PRESETS: &[Preset] = &[
    preset(
        "Landscape",
        1920,
        1080,
        "Full HD",
        "Most signage displays and TVs",
    ),
    preset(
        "Landscape",
        3840,
        2160,
        "4K UHD",
        "Large TVs and premium displays",
    ),
    preset("Landscape", 1280, 720, "HD", "Smaller or older displays"),
    preset(
        "Landscape",
        1366,
        768,
        "1366 × 768",
        "Budget panels and older kiosks",
    ),
    preset("Landscape", 7680, 4320, "8K", "Very large displays"),
    preset("Portrait", 1080, 1920, "Full HD", "Touch kiosks and totems"),
    preset("Portrait", 2160, 3840, "4K", "Large portrait displays"),
    preset(
        "Video walls",
        3840,
        2160,
        "2 × 2 Full HD",
        "Four screens in a square",
    ),
    preset(
        "Video walls",
        5760,
        1080,
        "3 × 1 Full HD",
        "Three screens in a row",
    ),
    preset("Video walls", 5760, 3240, "3 × 3 Full HD", "Nine screens"),
    preset(
        "Wide and stretch",
        3840,
        1080,
        "32:9",
        "Ultra-wide displays",
    ),
    preset(
        "Wide and stretch",
        1920,
        540,
        "Bar display",
        "Shelf-edge and stretched bars",
    ),
    preset("Square", 1080, 1080, "Square", "Square displays"),
    preset("Tablet kiosk", 1280, 800, "16:10", "Tablet-style kiosks"),
];

/// The preselected size: Full HD landscape.
pub const DEFAULT_PRESET: usize = 0;

pub fn shape_name(width: u32, height: u32) -> &'static str {
    match width.cmp(&height) {
        std::cmp::Ordering::Greater => "Landscape",
        std::cmp::Ordering::Less => "Portrait",
        std::cmp::Ordering::Equal => "Square",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::{MAX_SIDE, MIN_SIDE};

    #[test]
    fn every_preset_is_a_valid_size_in_a_known_group() {
        for p in PRESETS {
            assert!(
                (MIN_SIDE..=MAX_SIDE).contains(&p.width),
                "{} x {}",
                p.width,
                p.height
            );
            assert!(
                (MIN_SIDE..=MAX_SIDE).contains(&p.height),
                "{} x {}",
                p.width,
                p.height
            );
            assert!(GROUPS.contains(&p.group));
        }
        assert_eq!(
            (
                PRESETS[DEFAULT_PRESET].width,
                PRESETS[DEFAULT_PRESET].height
            ),
            (1920, 1080)
        );
    }
}

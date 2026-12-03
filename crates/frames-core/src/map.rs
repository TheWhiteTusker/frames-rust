//! A real-world map in an item's media: a picture taken of the view when it was saved, plus what is
//! needed to put the pin on it and to open the same view again. Screens only draw the picture, so no
//! map tiles are ever loaded there.

use crate::MediaId;
use serde::{Deserialize, Serialize};

/// Width of the whole world, in map pixels, at zoom 0 (MapLibre's convention).
const WORLD: f64 = 512.0;

/// Stored on the media entry whose id is the saved picture of the map.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MapView {
    pub center_lat: f64,
    pub center_lon: f64,
    pub zoom: f64,
    pub pin_lat: f64,
    pub pin_lon: f64,
    /// Size of the view the picture was taken of, in map pixels at `zoom`.
    pub width: u32,
    pub height: u32,
    pub heading: String,
    pub subheading: String,
    /// The name beside the pin and at the top of its card.
    pub pin_label: String,
    pub address: String,
    /// One line of text on the pin's card.
    pub line: String,
    /// A picture on the pin's card.
    pub photo: Option<MediaId>,
}

/// Web Mercator: 0..1 across the world, west to east and north to south.
fn mercator(lat: f64, lon: f64) -> (f64, f64) {
    let lat = lat.clamp(-85.051_129, 85.051_129).to_radians();
    let y = (std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln();
    ((lon + 180.0) / 360.0, 0.5 - y / std::f64::consts::TAU)
}

impl MapView {
    /// Where the pin is on the picture, in the view's pixels from its top left corner. It can lie
    /// outside the picture when the map was moved away after placing it.
    pub fn pin_position(&self) -> (f64, f64) {
        let world = WORLD * 2f64.powf(self.zoom);
        let (cx, cy) = mercator(self.center_lat, self.center_lon);
        let (px, py) = mercator(self.pin_lat, self.pin_lon);
        // The short way round, for views that cross the date line.
        let mut dx = px - cx;
        dx -= dx.round();
        (
            f64::from(self.width) / 2.0 + dx * world,
            f64::from(self.height) / 2.0 + (py - cy) * world,
        )
    }

    pub(crate) fn clamp(&mut self) {
        self.zoom = self.zoom.clamp(0.0, 22.0);
        for lat in [&mut self.center_lat, &mut self.pin_lat] {
            *lat = lat.clamp(-90.0, 90.0);
        }
        for lon in [&mut self.center_lon, &mut self.pin_lon] {
            *lon = lon.clamp(-180.0, 180.0);
        }
        self.width = self.width.max(1);
        self.height = self.height.max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> MapView {
        MapView {
            center_lat: 13.1,
            center_lon: 77.6,
            zoom: 12.0,
            pin_lat: 13.1,
            pin_lon: 77.6,
            width: 960,
            height: 540,
            ..MapView::default()
        }
    }

    #[test]
    fn a_pin_at_the_centre_is_in_the_middle_of_the_picture() {
        let (x, y) = view().pin_position();
        assert!((x - 480.0).abs() < 1e-6 && (y - 270.0).abs() < 1e-6);
    }

    #[test]
    fn east_is_right_and_north_is_up() {
        let mut v = view();
        v.pin_lon += 0.01;
        v.pin_lat += 0.01;
        let (x, y) = v.pin_position();
        // 0.01 degrees of longitude at zoom 12.
        let expected = 0.01 / 360.0 * 512.0 * 4096.0;
        assert!((x - 480.0 - expected).abs() < 1e-6, "{x}");
        assert!(y < 270.0);
    }

    #[test]
    fn crosses_the_date_line_the_short_way() {
        let mut v = view();
        (v.center_lon, v.pin_lon, v.zoom) = (179.9, -179.9, 6.0);
        assert!(v.pin_position().0 > 480.0 && v.pin_position().0 < 520.0);
    }
}

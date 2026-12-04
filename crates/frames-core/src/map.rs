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
    /// Further pins, numbered after the first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<MapPin>,
}

/// One pin and what its card says.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MapPin {
    pub lat: f64,
    pub lon: f64,
    pub label: String,
    pub address: String,
    pub line: String,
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
        self.position_of(self.pin_lat, self.pin_lon)
    }

    /// Every pin, the first one first.
    pub fn pins(&self) -> Vec<MapPin> {
        let first = MapPin {
            lat: self.pin_lat,
            lon: self.pin_lon,
            label: self.pin_label.clone(),
            address: self.address.clone(),
            line: self.line.clone(),
            photo: self.photo,
        };
        std::iter::once(first)
            .chain(self.more.iter().cloned())
            .collect()
    }

    /// Where a place is on the picture, as `pin_position`.
    pub fn position_of(&self, lat: f64, lon: f64) -> (f64, f64) {
        let world = WORLD * 2f64.powf(self.zoom);
        let (cx, cy) = mercator(self.center_lat, self.center_lon);
        let (px, py) = mercator(lat, lon);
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
        for pin in &mut self.more {
            pin.lat = pin.lat.clamp(-90.0, 90.0);
            pin.lon = pin.lon.clamp(-180.0, 180.0);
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
    fn a_map_saved_with_one_pin_still_has_it_and_more_follow_it() {
        let old: MapView = serde_json::from_value(serde_json::json!({
            "pin_lat": 13.1, "pin_lon": 77.6, "pin_label": "Here"
        }))
        .unwrap();
        assert_eq!(old.pins().len(), 1);
        assert_eq!(old.pins()[0].label, "Here");
        let mut two = view();
        two.more.push(MapPin {
            lat: 13.2,
            lon: 77.7,
            label: "There".into(),
            ..MapPin::default()
        });
        let pins = two.pins();
        assert_eq!(pins.len(), 2);
        assert!(two.position_of(pins[1].lat, pins[1].lon).0 > two.pin_position().0);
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

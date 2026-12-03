//! Maps: where the editor gets map data from, and address search.

use crate::error::{AppError, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::Path,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

/// The editor's map data: map files kept on this machine, or a hosted provider when one is
/// configured. Screens never use it: they show a saved picture.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TileSource {
    /// A hosted provider's TileJSON address, with the API key already in it.
    pub tiles: Option<String>,
    /// The installed `.pmtiles` files, when there is no hosted provider.
    pub files: Vec<MapFile>,
    /// Which layer names the tiles use: `openmaptiles` or `protomaps`.
    pub schema: String,
    /// Where the label letter shapes come from.
    pub glyphs: String,
    pub font: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MapFile {
    pub url: String,
    /// West, south, east, north.
    pub bounds: [f64; 4],
    pub max_zoom: u8,
}

/// A file that stops short of street detail is only a backdrop: it does not make a place "installed".
const STREET_ZOOM: u8 = 10;

/// What the settings in the environment say.
#[derive(Default)]
pub struct MapSettings {
    pub url: Option<String>,
    pub key: Option<String>,
    pub schema: Option<String>,
    pub glyphs: Option<String>,
    pub font: Option<String>,
}

impl TileSource {
    pub fn new(settings: MapSettings, files: Vec<MapFile>) -> std::result::Result<Self, String> {
        let set = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
        let key = settings.key.unwrap_or_default();
        let tiles = set(settings.url).map(|u| u.replace("{key}", key.trim()));
        // Their usage policy does not allow an application to be built on them.
        if tiles
            .as_ref()
            .is_some_and(|t| t.contains("tile.openstreetmap.org"))
        {
            return Err("MAP_TILES_URL must not be tile.openstreetmap.org".into());
        }
        Ok(Self {
            files: if tiles.is_some() { Vec::new() } else { files },
            tiles,
            schema: set(settings.schema).unwrap_or_else(|| "protomaps".into()),
            glyphs: set(settings.glyphs)
                .unwrap_or_else(|| "/maps/data/fonts/{fontstack}/{range}.pbf".into()),
            font: set(settings.font).unwrap_or_else(|| "Noto Sans Regular".into()),
        })
    }

    pub fn from_env(dir: &Path) -> std::result::Result<Self, String> {
        let var = |name: &str| std::env::var(name).ok();
        Self::new(
            MapSettings {
                url: var("MAP_TILES_URL"),
                key: var("MAP_TILES_KEY"),
                schema: var("MAP_TILES_SCHEMA"),
                glyphs: var("MAP_GLYPHS_URL"),
                font: var("MAP_FONT"),
            },
            installed(dir),
        )
    }

    /// Whether there is street-level map data for a place.
    pub fn covers(&self, lat: f64, lon: f64) -> bool {
        self.tiles.is_some()
            || self.files.iter().any(|f| {
                let [west, south, east, north] = f.bounds;
                f.max_zoom >= STREET_ZOOM
                    && (west..=east).contains(&lon)
                    && (south..=north).contains(&lat)
            })
    }
}

/// The map files in a folder, widest and least detailed first, so detail is drawn on top.
fn installed(dir: &Path) -> Vec<MapFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<MapFile> = entries
        .filter_map(|e| {
            let path = e.ok()?.path();
            let name = path.file_name()?.to_str()?.to_string();
            if !name.ends_with(".pmtiles") {
                return None;
            }
            let mut header = [0u8; 127];
            std::fs::File::open(&path)
                .and_then(|mut f| f.read_exact(&mut header))
                .ok()?;
            let (bounds, max_zoom) = pmtiles_header(&header)?;
            Some(MapFile {
                url: format!("/maps/data/{name}"),
                bounds,
                max_zoom,
            })
        })
        .collect();
    found.sort_by(|a, b| (a.max_zoom, &a.url).cmp(&(b.max_zoom, &b.url)));
    found
}

/// The area and detail a PMTiles (version 3) file says it holds.
fn pmtiles_header(h: &[u8; 127]) -> Option<([f64; 4], u8)> {
    if &h[..7] != b"PMTiles" || h[7] != 3 {
        return None;
    }
    let degrees =
        |at: usize| f64::from(i32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]])) / 1e7;
    Some((
        [degrees(102), degrees(106), degrees(110), degrees(114)],
        h[101],
    ))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub address: String,
    pub lat: f64,
    pub lon: f64,
    /// South, north, west, east: how much of the map the place covers.
    #[serde(default)]
    pub bounds: Option<[f64; 4]>,
    /// Whether the installed map data reaches this place. Worked out on every search.
    #[serde(default)]
    pub installed: bool,
}

#[async_trait]
pub trait Geocoder: Send + Sync {
    async fn search(&self, query: &str) -> Result<Vec<Place>>;
}

/// OpenStreetMap's public search. Its policy allows at most one request a second, from an
/// application that names itself.
pub struct Nominatim {
    client: reqwest::Client,
    last: Mutex<Option<Instant>>,
}

const BETWEEN_REQUESTS: Duration = Duration::from_millis(1100);

impl Nominatim {
    pub fn new() -> std::result::Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::Client::builder()
                // Their policy asks for a name and a way to reach us. Plain hyphen: headers are ASCII.
                .user_agent("Frames (White Tusker) - hello@thewhitetusker.com")
                .timeout(Duration::from_secs(15))
                .build()?,
            last: Mutex::new(None),
        })
    }
}

#[async_trait]
impl Geocoder for Nominatim {
    async fn search(&self, query: &str) -> Result<Vec<Place>> {
        let failed = || AppError::bad_request("Address search is not available. Try again.");
        // Holding the lock over the request keeps the whole app to one at a time.
        let mut last = self.last.lock().await;
        if let Some(at) = *last {
            tokio::time::sleep(BETWEEN_REQUESTS.saturating_sub(at.elapsed())).await;
        }
        let sent = self
            .client
            .get("https://nominatim.openstreetmap.org/search")
            .query(&[("q", query), ("format", "jsonv2"), ("limit", "6")])
            .send()
            .await;
        *last = Some(Instant::now());
        let body = sent
            .and_then(reqwest::Response::error_for_status)
            .map_err(|_| failed())?
            .text()
            .await
            .map_err(|_| failed())?;
        places(&body).ok_or_else(failed)
    }
}

fn places(body: &str) -> Option<Vec<Place>> {
    #[derive(Deserialize)]
    struct Found {
        lat: String,
        lon: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        display_name: String,
        #[serde(default)]
        boundingbox: Vec<String>,
    }
    let found: Vec<Found> = serde_json::from_str(body).ok()?;
    Some(
        found
            .into_iter()
            .filter_map(|f| {
                let name = if f.name.trim().is_empty() {
                    f.display_name
                        .split(',')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                } else {
                    f.name
                };
                let sides: Vec<f64> = f
                    .boundingbox
                    .iter()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                Some(Place {
                    name,
                    address: f.display_name,
                    lat: f.lat.parse().ok()?,
                    lon: f.lon.parse().ok()?,
                    bounds: sides.try_into().ok(),
                    installed: false,
                })
            })
            .collect(),
    )
}

/// The same words in any case and spacing are one search.
pub fn normalise(query: &str) -> String {
    query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_search_results() {
        let body = r#"[{"lat":"13.1","lon":"77.6","name":"","display_name":"Yelahanka, Bengaluru, India",
            "boundingbox":["13.0","13.2","77.5","77.7"]}]"#;
        let found = places(body).unwrap();
        assert_eq!(found[0].name, "Yelahanka");
        assert_eq!(found[0].bounds, Some([13.0, 13.2, 77.5, 77.7]));
    }

    #[test]
    fn puts_the_key_in_the_address_and_refuses_the_osm_tile_server() {
        let hosted = |url: &str| {
            TileSource::new(
                MapSettings {
                    url: Some(url.into()),
                    key: Some("abc".into()),
                    ..Default::default()
                },
                Vec::new(),
            )
        };
        let ok = hosted("https://example.test/t.json?key={key}").unwrap();
        assert_eq!(
            ok.tiles.as_deref(),
            Some("https://example.test/t.json?key=abc")
        );
        assert!(ok.covers(51.5, 0.0));
        assert!(hosted("https://tile.openstreetmap.org/{z}/{x}/{y}.png").is_err());
    }

    #[test]
    fn knows_which_places_the_installed_files_reach() {
        let mut header = [0u8; 127];
        header[..7].copy_from_slice(b"PMTiles");
        header[7] = 3;
        header[101] = 15;
        for (at, degrees) in [(102, 68.0), (106, 6.5), (110, 97.5), (114, 35.7)] {
            header[at..at + 4].copy_from_slice(&((degrees * 1e7) as i32).to_le_bytes());
        }
        let (bounds, max_zoom) = pmtiles_header(&header).unwrap();
        let india = MapFile {
            url: "/maps/data/india.pmtiles".into(),
            bounds,
            max_zoom,
        };
        let world = MapFile {
            url: "/maps/data/world.pmtiles".into(),
            bounds: [-180.0, -85.0, 180.0, 85.0],
            max_zoom: 6,
        };
        let source = TileSource::new(MapSettings::default(), vec![world, india]).unwrap();
        assert!(source.covers(13.1, 77.6), "Bengaluru");
        assert!(
            !source.covers(51.5, 0.0),
            "London is only on the backdrop world map"
        );
    }
}

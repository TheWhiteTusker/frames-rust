//! `cargo run -p frames-api -- seed-media`: downloads the pictures the built-in templates name,
//! stores them in the media library and gives the template brand its logo. Run by hand, never on
//! start-up; running it again only fetches what is missing.
//!
//! AVIF becomes JPEG, because many TV and BrightSign browsers cannot show AVIF (a see-through
//! picture becomes PNG instead, as JPEG has no transparency). An SVG logo is kept and also drawn as
//! a transparent PNG, which is what the templates use. A picture that fails is logged and skipped.

use frames_core::{template_logo_url, template_media_urls, Logo};
use image::{
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
    imageops::FilterType,
    ImageEncoder, RgbaImage,
};
use re_rav1d::dav1d::{
    pixel::{MatrixCoefficients, YUVRange},
    Decoder, Error as Dav1dError, Picture, PixelLayout, PlanarImageComponent,
};
use resvg::{tiny_skia, usvg};
use sha2::{Digest, Sha256};
use sqlx::{types::Json, PgPool};
use std::{collections::HashMap, error::Error, time::Duration};
use uuid::Uuid;

const MAX_WIDTH: u32 = 1920;
const LOGO_WIDTH: u32 = 800;
const JPEG_QUALITY: u8 = 85;
const SVG: &str = "image/svg+xml";

/// A tiny grey PNG that stands in for every picture where nothing may be downloaded (tests and
/// browser checks).
const FIXTURE: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 104, 232, 152, 242, 31, 0,
    5, 196, 2, 156, 214, 206, 254, 121, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

type Failure = Box<dyn Error + Send + Sync>;

/// A file ready to be stored.
struct Prepared {
    extension: &'static str,
    mime: &'static str,
    bytes: Vec<u8>,
    width: u32,
    height: u32,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub fetched: usize,
    pub already_there: usize,
    pub failed: usize,
}

/// Which media each source URL was imported as; the drawn PNG rather than the SVG it came from.
pub async fn imported(pool: &PgPool) -> sqlx::Result<HashMap<String, Uuid>> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT u, id FROM media, unnest(source_urls) u WHERE mime <> $1 ORDER BY created_at, id",
    )
    .bind(SVG)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Imports every picture the templates name. With `fixture`, nothing is downloaded and each one is
/// the same tiny local image.
pub async fn run(pool: &PgPool, fixture: bool) -> Result<Report, Failure> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .user_agent("frames-seed-media")
        .build()?;
    let have = imported(pool).await?;
    let urls = template_media_urls();
    let mut report = Report::default();
    for (n, url) in urls.iter().enumerate() {
        if have.contains_key(url) {
            report.already_there += 1;
            continue;
        }
        let result = if fixture {
            Ok(vec![Prepared {
                extension: "png",
                mime: "image/png",
                bytes: FIXTURE.to_vec(),
                width: 1,
                height: 1,
            }])
        } else {
            tracing::info!("{}/{} {}", n + 1, urls.len(), file_stem(url));
            fetch(&client, url).await.and_then(|bytes| prepare(&bytes))
        };
        match result {
            Ok(files) => {
                let stem = if fixture {
                    "fixture".to_string()
                } else {
                    file_stem(url)
                };
                for file in files {
                    store(pool, url, &stem, file).await?;
                }
                report.fetched += 1;
            }
            Err(e) => {
                tracing::warn!("not imported: {url}: {e}");
                report.failed += 1;
            }
        }
    }
    set_brand_logo(pool).await?;
    Ok(report)
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, Failure> {
    let response = client
        .get(url.replace(' ', "%20"))
        .send()
        .await?
        .error_for_status()?;
    Ok(response.bytes().await?.to_vec())
}

async fn store(pool: &PgPool, url: &str, stem: &str, file: Prepared) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO media (filename, mime, size_bytes, width, height, sha256, data, source_urls) \
         VALUES ($1,$2,$3,$4,$5,$6,$7, ARRAY[$8]) \
         ON CONFLICT (sha256) DO UPDATE SET source_urls = \
             ARRAY(SELECT DISTINCT u FROM unnest(media.source_urls || EXCLUDED.source_urls) u)",
    )
    .bind(format!("{stem}.{}", file.extension))
    .bind(file.mime)
    .bind(file.bytes.len() as i64)
    .bind(file.width as i32)
    .bind(file.height as i32)
    .bind(hex::encode(Sha256::digest(&file.bytes)))
    .bind(&file.bytes)
    .bind(url)
    .execute(pool)
    .await?;
    Ok(())
}

/// Gives the template brand the imported logo, as its default theme's logo, if it has none.
async fn set_brand_logo(pool: &PgPool) -> Result<(), Failure> {
    let Some(&media) = imported(pool).await?.get(&template_logo_url()) else {
        tracing::warn!("the logo was not imported; no brand logo was set");
        return Ok(());
    };
    let Some(brand) = crate::routes::templates::template_brand(pool).await? else {
        tracing::warn!("there is no template brand; no brand logo was set");
        return Ok(());
    };
    let name = "Default";
    let mut tx = pool.begin().await?;
    let added = sqlx::query(
        "UPDATE brands SET logos = $2, updated_at = now() \
         WHERE id = $1 AND jsonb_array_length(logos) = 0",
    )
    .bind(brand)
    .bind(Json(vec![Logo {
        name: name.into(),
        media,
    }]))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if added > 0 {
        sqlx::query(
            "UPDATE brand_themes SET tokens = jsonb_set(tokens, '{logo}', to_jsonb($2::text)) \
             WHERE id = (SELECT default_theme_id FROM brands WHERE id = $1)",
        )
        .bind(brand)
        .bind(name)
        .execute(&mut *tx)
        .await?;
        // As when a logo is added on the brand page: frames made from these themes are flagged.
        sqlx::query(
            "UPDATE brand_themes SET version = version + 1, updated_at = now() WHERE brand_id = $1",
        )
        .bind(brand)
        .execute(&mut *tx)
        .await?;
        tracing::info!("set the template brand's logo");
    }
    tx.commit().await?;
    Ok(())
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A readable name for the library, from the picture's folder and file name.
fn file_stem(url: &str) -> String {
    let path = match url.split_once("?url=") {
        Some((_, query)) => percent_decode(query.split('&').next().unwrap_or(query)),
        None => url.to_string(),
    };
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or_default();
    let file = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    // A numbered file ("3.avif") needs its folder to mean anything.
    match parts.next() {
        Some(folder) if file.chars().all(|c| c.is_ascii_digit()) && !folder.is_empty() => {
            format!("{folder} {file}")
        }
        _ => file.to_string(),
    }
}

/// The files to store for one download, by what the bytes are.
fn prepare(bytes: &[u8]) -> Result<Vec<Prepared>, Failure> {
    if bytes.get(4..12) == Some(b"ftypavif") || bytes.get(4..12) == Some(b"ftypavis") {
        return Ok(vec![photo(decode_avif(bytes)?)?]);
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    if head.contains("<svg") || head.trim_start().starts_with("<?xml") {
        return svg(bytes);
    }
    let format = image::guess_format(bytes)?;
    let (extension, mime) = match format {
        image::ImageFormat::Jpeg => ("jpg", "image/jpeg"),
        image::ImageFormat::Png => ("png", "image/png"),
        _ => return Err("not an AVIF, SVG, JPEG or PNG picture".into()),
    };
    let picture = image::load_from_memory(bytes)?;
    if picture.width() > MAX_WIDTH {
        return Ok(vec![photo(picture.to_rgba8())?]);
    }
    Ok(vec![Prepared {
        extension,
        mime,
        bytes: bytes.to_vec(),
        width: picture.width(),
        height: picture.height(),
    }])
}

/// At most 1920 wide, as JPEG; as PNG if any of it is see-through.
fn photo(mut picture: RgbaImage) -> Result<Prepared, Failure> {
    if picture.width() > MAX_WIDTH {
        let height = (u64::from(picture.height()) * u64::from(MAX_WIDTH))
            .div_ceil(u64::from(picture.width())) as u32;
        picture = image::imageops::resize(&picture, MAX_WIDTH, height, FilterType::Lanczos3);
    }
    let (width, height) = picture.dimensions();
    let mut bytes = Vec::new();
    let see_through = picture.pixels().any(|p| p.0[3] < 250);
    let (extension, mime) = if see_through {
        PngEncoder::new(&mut bytes).write_image(
            picture.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?;
        ("png", "image/png")
    } else {
        let rgb: Vec<u8> = picture.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).write_image(
            &rgb,
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )?;
        ("jpg", "image/jpeg")
    };
    Ok(Prepared {
        extension,
        mime,
        bytes,
        width,
        height,
    })
}

/// The SVG itself, and a transparent PNG of it 800 px wide.
fn svg(bytes: &[u8]) -> Result<Vec<Prepared>, Failure> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default())?;
    let size = tree.size();
    let scale = LOGO_WIDTH as f32 / size.width();
    let height = (size.height() * scale).round().max(1.0) as u32;
    let mut canvas = tiny_skia::Pixmap::new(LOGO_WIDTH, height).ok_or("the logo has no size")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    Ok(vec![
        Prepared {
            extension: "png",
            mime: "image/png",
            bytes: canvas.encode_png()?,
            width: LOGO_WIDTH,
            height,
        },
        Prepared {
            extension: "svg",
            mime: SVG,
            bytes: bytes.to_vec(),
            width: size.width().round() as u32,
            height: size.height().round() as u32,
        },
    ])
}

fn decode_frame(data: Vec<u8>) -> Result<Picture, Failure> {
    let mut decoder = Decoder::new()?;
    decoder.send_data(data, None, None, None)?;
    // "Again" means the frame is not ready yet; a still picture has exactly one.
    for _ in 0..10_000 {
        match decoder.get_picture() {
            Ok(picture) => return Ok(picture),
            Err(Dav1dError::Again) => std::thread::sleep(Duration::from_millis(1)),
            Err(e) => return Err(e.into()),
        }
    }
    Err("the picture could not be decoded".into())
}

/// One plane's samples, whatever their bit depth.
struct Samples {
    data: Vec<u16>,
    width: usize,
    height: usize,
}

impl Samples {
    fn of(picture: &Picture, component: PlanarImageComponent) -> Self {
        let luma = component == PlanarImageComponent::Y;
        let half_wide = !luma
            && matches!(
                picture.pixel_layout(),
                PixelLayout::I420 | PixelLayout::I422
            );
        let half_high = !luma && picture.pixel_layout() == PixelLayout::I420;
        let width = (picture.width() as usize).div_ceil(if half_wide { 2 } else { 1 });
        let height = (picture.height() as usize).div_ceil(if half_high { 2 } else { 1 });
        let stride = picture.stride(component) as usize;
        let plane = picture.plane(component);
        let wide = picture.bit_depth() > 8;
        let mut data = Vec::with_capacity(width * height);
        for y in 0..height {
            let row = &plane[y * stride..];
            for x in 0..width {
                data.push(if wide {
                    u16::from_ne_bytes([row[2 * x], row[2 * x + 1]])
                } else {
                    u16::from(row[x])
                });
            }
        }
        Self {
            data,
            width,
            height,
        }
    }

    /// The sample under a full-size pixel, for a plane at full or half size.
    fn at(&self, x: usize, y: usize, picture: &Picture) -> f32 {
        let col = if self.width < picture.width() as usize {
            x / 2
        } else {
            x
        };
        let row = if self.height < picture.height() as usize {
            y / 2
        } else {
            y
        };
        f32::from(self.data[row * self.width + col])
    }
}

/// How a sample maps to 0..1 (brightness) or -0.5..0.5 (colour).
fn scales(picture: &Picture) -> (f32, f32, f32, f32) {
    let shift = picture.bit_depth() as u32 - 8;
    let max = ((1u32 << picture.bit_depth()) - 1) as f32;
    let step = (1u32 << shift) as f32;
    let middle = (128u32 << shift) as f32;
    match picture.color_range() {
        YUVRange::Limited => (16.0 * step, 219.0 * step, middle, 224.0 * step),
        YUVRange::Full => (0.0, max, middle, max),
    }
}

fn decode_avif(bytes: &[u8]) -> Result<RgbaImage, Failure> {
    let avif = avif_parse::read_avif(&mut &bytes[..])?;
    let picture = decode_frame(avif.primary_item.to_vec())?;
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let alpha = match &avif.alpha_item {
        Some(data) => {
            let a = decode_frame(data.to_vec())?;
            if (a.width(), a.height()) != (picture.width(), picture.height()) {
                return Err("the transparency does not match the picture".into());
            }
            let (low, range, ..) = scales(&a);
            Some((Samples::of(&a, PlanarImageComponent::Y), low, range))
        }
        None => None,
    };
    let (black, white, middle, span) = scales(&picture);
    let luma = Samples::of(&picture, PlanarImageComponent::Y);
    let colour = (picture.pixel_layout() != PixelLayout::I400).then(|| {
        (
            Samples::of(&picture, PlanarImageComponent::U),
            Samples::of(&picture, PlanarImageComponent::V),
        )
    });
    let matrix = picture.matrix_coefficients();
    // How much red and blue weigh in brightness.
    let (kr, kb) = match matrix {
        MatrixCoefficients::BT709 => (0.2126, 0.0722),
        MatrixCoefficients::BT2020NonConstantLuminance => (0.2627, 0.0593),
        _ => (0.299, 0.114),
    };
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let mut out = RgbaImage::new(picture.width(), picture.height());
    for y in 0..height {
        for x in 0..width {
            let l = (luma.at(x, y, &picture) - black) / white;
            let (r, g, b) = match &colour {
                // Not a colour difference at all: the planes are green, blue and red.
                Some((u, v)) if matrix == MatrixCoefficients::Identity => (
                    (v.at(x, y, &picture) - black) / white,
                    l,
                    (u.at(x, y, &picture) - black) / white,
                ),
                Some((u, v)) => {
                    let cb = (u.at(x, y, &picture) - middle) / span;
                    let cr = (v.at(x, y, &picture) - middle) / span;
                    let r = l + 2.0 * (1.0 - kr) * cr;
                    let b = l + 2.0 * (1.0 - kb) * cb;
                    (r, (l - kr * r - kb * b) / (1.0 - kr - kb), b)
                }
                None => (l, l, l),
            };
            let a = alpha.as_ref().map_or(1.0, |(s, low, range)| {
                (f32::from(s.data[y * width + x]) - low) / range
            });
            // Premultiplied colours are stored already darkened by their transparency.
            let undo = if avif.premultiplied_alpha && a > 0.0 {
                1.0 / a
            } else {
                1.0
            };
            out.put_pixel(
                x as u32,
                y as u32,
                image::Rgba([byte(r * undo), byte(g * undo), byte(b * undo), byte(a)]),
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_avif_photo_becomes_jpeg() {
        let files = prepare(include_bytes!("../testdata/tiny.avif")).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].mime, "image/jpeg");
        let decoded = image::load_from_memory(&files[0].bytes).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), (files[0].width, files[0].height));
        // A decode that went wrong comes out as one flat colour.
        let first = decoded.get_pixel(0, 0);
        assert!(decoded.pixels().any(|p| p != first));
    }

    #[test]
    fn an_svg_logo_is_kept_and_drawn_800_wide() {
        let source = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="10">
            <rect width="20" height="10" fill="red"/></svg>"#;
        let files = prepare(source).unwrap();
        assert_eq!(files[0].mime, "image/png");
        assert_eq!((files[0].width, files[0].height), (800, 200));
        let png = image::load_from_memory(&files[0].bytes).unwrap().to_rgba8();
        assert_eq!(png.get_pixel(10, 10).0, [255, 0, 0, 255]);
        assert_eq!(png.get_pixel(700, 10).0[3], 0);
        assert_eq!(
            (files[1].mime, files[1].bytes.as_slice()),
            (SVG, &source[..])
        );
    }

    #[test]
    fn wide_pictures_shrink_and_see_through_ones_stay_png() {
        let mut picture = RgbaImage::from_pixel(3840, 100, image::Rgba([1, 2, 3, 255]));
        let opaque = photo(picture.clone()).unwrap();
        assert_eq!(
            (opaque.mime, opaque.width, opaque.height),
            ("image/jpeg", 1920, 50)
        );
        picture.pixels_mut().take(2000).for_each(|p| p.0[3] = 0);
        assert_eq!(photo(picture).unwrap().mime, "image/png");
        assert!(image::load_from_memory(FIXTURE).is_ok());
    }

    #[test]
    fn file_names_come_from_the_source() {
        let url = "https://x.example/_next/image?url=%2Fa%2Fnorth_gate%2F3.avif&w=1920&q=90";
        assert_eq!(file_stem(url), "north_gate 3");
        assert_eq!(
            file_stem("https://x.example/clints/Zebra Robotics.svg"),
            "Zebra Robotics"
        );
    }
}

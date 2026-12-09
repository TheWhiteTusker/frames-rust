//! `cargo run -p frames-api -- import-design <folder> --brand <name> --name <template name>`: saves
//! a slide deck, already taken apart into `content.json`, as a Design template. Run by hand, once;
//! a template of the same name and brand is never made twice.
//!
//! Design elements have no text runs, so a line of mixed styles takes that of its longest run. Gradients and transparency are written as CSS in
//! the fill. Two formats are read: plain colours (the first deck) and fill objects (later ones).

use crate::routes::brands::choose_look;
use frames_core::{
    Align, DesignFrame, Element, ElementKind, Motion, Page, ShapeKind, Table, Theme,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::{collections::HashMap, error::Error, path::Path};
use uuid::Uuid;

const FONT: &str = "Arimo";
const GRID: &str = "#6E7074";
const RADIUS: f32 = 10.0;

type Failure = Box<dyn Error + Send + Sync>;

#[derive(Deserialize)]
struct Deck {
    width: f32,
    height: f32,
    slides: Vec<Slide>,
}

#[derive(Deserialize)]
struct Slide {
    background: Fill,
    elements: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    #[serde(default)]
    rotation: f32,
    shape: Option<String>,
    fill: Option<Fill>,
    line: Option<Line>,
    corner_radius: Option<f32>,
    /// Left, top, right, bottom; only in the later format.
    padding: Option<[f32; 4]>,
    text_anchor: Option<String>,
    #[serde(default, rename = "flipH")]
    flip_h: Option<bool>,
    #[serde(default, rename = "flipV")]
    flip_v: Option<bool>,
    arrow_start: Option<bool>,
    arrow_end: Option<bool>,
    #[serde(default)]
    paragraphs: Vec<Paragraph>,
    src: Option<String>,
    #[serde(default)]
    col_widths: Vec<f32>,
    #[serde(default)]
    row_heights: Vec<f32>,
    #[serde(default)]
    cells: Vec<Cell>,
}

#[derive(Deserialize)]
struct Line {
    color: String,
    width: f32,
    alpha: Option<f32>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Fill {
    Plain(String),
    Rich(Rich),
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Rich {
    Solid { color: String, alpha: Option<f32> },
    Gradient { angle: f32, stops: Vec<Stop> },
    Image { src: String },
}

#[derive(Deserialize)]
struct Stop {
    pos: f32,
    color: String,
    alpha: Option<f32>,
}

/// `#rrggbb`, with two more digits when it is see-through.
fn hex(color: &str, alpha: Option<f32>) -> String {
    match alpha {
        Some(a) if a < 1.0 => format!("{color}{:02X}", (a.max(0.0) * 255.0).round() as u8),
        _ => color.to_string(),
    }
}

impl Fill {
    /// The fill as CSS; `None` for a picture.
    fn css(&self) -> Option<String> {
        match self {
            Fill::Plain(c) => Some(c.clone()),
            Fill::Rich(Rich::Solid { color, alpha }) => Some(hex(color, *alpha)),
            Fill::Rich(Rich::Gradient { angle, stops }) => {
                let stops: Vec<String> = stops
                    .iter()
                    .map(|s| format!("{} {}%", hex(&s.color, s.alpha), s.pos * 100.0))
                    .collect();
                // The deck counts from "left to right"; CSS from "bottom to top".
                let angle = angle + 90.0;
                Some(format!("linear-gradient({angle}deg, {})", stops.join(", ")))
            }
            Fill::Rich(Rich::Image { .. }) => None,
        }
    }

    fn picture(&self) -> Option<&String> {
        match self {
            Fill::Rich(Rich::Image { src }) => Some(src),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Cell {
    row: usize,
    col: usize,
    fill: Option<Fill>,
    paragraphs: Vec<Paragraph>,
}

#[derive(Deserialize)]
struct Paragraph {
    align: Option<String>,
    line_height_px: Option<f32>,
    line_height: Option<f32>,
    bullet: Option<serde_json::Value>,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    text: String,
    size: f32,
    bold: Option<bool>,
    italic: Option<bool>,
    color: String,
    font: Option<String>,
    alpha: Option<f32>,
    letter_spacing: Option<f32>,
}

/// Paragraphs that look alike, drawn as one text element.
#[derive(PartialEq)]
struct Style {
    size: u32,
    bold: bool,
    italic: bool,
    color: String,
    align: Align,
    font: String,
    letter_spacing: f32,
    /// Line height as a multiple of the size, when the deck says.
    spacing: Option<f32>,
}

struct Block {
    style: Style,
    lines: Vec<String>,
}

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn blocks(paragraphs: &[Paragraph], mixed: &mut Vec<String>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for p in paragraphs {
        let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
        let Some(main) = p.runs.iter().max_by_key(|r| r.text.chars().count()) else {
            continue;
        };
        let differs = |r: &Run| (&r.color, r.size, r.bold) != (&main.color, main.size, main.bold);
        if p.runs.iter().any(differs) {
            mixed.push(text.clone());
        }
        let style = Style {
            size: main.size.round() as u32,
            bold: main.bold == Some(true),
            italic: main.italic == Some(true),
            color: hex(&main.color, main.alpha),
            align: match p.align.as_deref().map(str::to_lowercase).as_deref() {
                Some("center") => Align::Center,
                Some("right") => Align::Right,
                _ => Align::Left,
            },
            font: main.font.clone().unwrap_or_else(|| FONT.to_string()),
            letter_spacing: main.letter_spacing.unwrap_or(0.0),
            spacing: p.line_height_px.map(|h| h / main.size).or(p.line_height),
        };
        let bulleted = p
            .bullet
            .as_ref()
            .is_some_and(|b| !b.is_null() && b != &serde_json::Value::Bool(false));
        let text = match bulleted {
            true => format!("\u{2022}  {text}"),
            false => text,
        };
        match out.last_mut() {
            Some(b) if b.style == style => b.lines.push(text),
            _ => out.push(Block {
                style,
                lines: vec![text],
            }),
        }
    }
    out
}

struct Builder {
    width: f32,
    height: f32,
    elements: Vec<Element>,
}

impl Builder {
    fn push(&mut self, at: Rect, kind: ElementKind, rotation: f32, group: Option<Uuid>) {
        self.elements.push(Element {
            id: Uuid::new_v4(),
            x: at.x / self.width * 100.0,
            y: at.y / self.height * 100.0,
            w: at.w / self.width * 100.0,
            h: at.h / self.height * 100.0,
            kind,
            rotation,
            opacity: 1.0,
            locked: false,
            hidden: false,
            group,
            enter: Motion::None,
        });
    }

    fn boxed(
        &mut self,
        at: Rect,
        shape: ShapeKind,
        fill: &str,
        radius: f32,
        line: Option<&Line>,
        group: Option<Uuid>,
    ) {
        let kind = ElementKind::Shape {
            shape,
            fill: fill.to_string(),
            ink: None,
            hollow: fill.is_empty(),
            radius: radius.round() as u32,
            weight: line.map_or(0, |l| l.width.round().max(1.0) as u32),
            border_ink: None,
            border_color: line.map_or_else(String::new, |l| hex(&l.color, l.alpha)),
        };
        self.push(at, kind, 0.0, group);
    }

    fn text(&mut self, at: Rect, block: &Block, line_spacing: f32, group: Option<Uuid>) {
        let kind = ElementKind::Text {
            text: block.lines.join("\n"),
            size: block.style.size,
            bold: block.style.bold,
            align: block.style.align,
            color: Some(block.style.color.clone()),
            ink: None,
            heading: false,
            font: Some(block.style.font.clone()),
            italic: block.style.italic,
            line_spacing,
            letter_spacing: block.style.letter_spacing,
        };
        self.push(at, kind, 0.0, group);
    }

    /// Text where the later format puts it: inside the padding, at the anchor.
    fn placed_text(
        &mut self,
        at: Rect,
        padding: [f32; 4],
        anchor: Option<&str>,
        blocks: &[Block],
        group: Option<Uuid>,
    ) {
        let [left, top, right, bottom] = padding;
        let (x, w) = (at.x + left, (at.w - left - right).max(1.0));
        let room = at.h - top - bottom;
        let spacing = |b: &Block| b.style.spacing.unwrap_or(1.2);
        // How many lines each block will wrap to, guessed from an average letter width.
        let tall = |b: &Block| {
            let each = b.style.size as f32 * 0.52 + b.style.letter_spacing;
            let lines: f32 = b
                .lines
                .iter()
                .map(|l| (l.chars().count() as f32 * each / w).ceil().max(1.0))
                .sum();
            lines * b.style.size as f32 * spacing(b)
        };
        let all: f32 = blocks.iter().map(tall).sum();
        let mut y = at.y
            + top
            + match anchor {
                Some("middle") => (room - all) / 2.0,
                Some("bottom") => room - all,
                _ => 0.0,
            };
        for b in blocks {
            // A little wider, so a line that just fits in the deck does not wrap here.
            let slack = 6.0;
            let line = Rect {
                x: match b.style.align {
                    Align::Left | Align::Justify => x,
                    Align::Center => x - slack / 2.0,
                    Align::Right => x - slack,
                },
                y,
                w: w + slack,
                h: tall(b),
            };
            self.text(line, b, spacing(b), group);
            y += tall(b);
        }
    }

    /// A straight connector: a level bar, turned to its direction.
    fn connector(&mut self, item: &Item) {
        const THICK: f32 = 16.0;
        let Some(line) = &item.line else {
            return;
        };
        let upright = item.h > item.w;
        let length = item.w.max(item.h);
        let (cx, cy) = (item.x + item.w / 2.0, item.y + item.h / 2.0);
        let at = Rect {
            x: cx - length / 2.0,
            y: cy - THICK / 2.0,
            w: length,
            h: THICK,
        };
        let turn: f32 = match (upright, item.flip_h, item.flip_v) {
            (true, _, Some(true)) => 270.0,
            (true, ..) => 90.0,
            (false, Some(true), _) => 180.0,
            _ => 0.0,
        };
        let mut ends = Vec::new();
        if item.arrow_end == Some(true) {
            ends.push((ShapeKind::Arrow, turn));
        }
        if item.arrow_start == Some(true) {
            ends.push((ShapeKind::Arrow, (turn + 180.0) % 360.0));
        }
        if ends.is_empty() {
            ends.push((ShapeKind::Line, turn));
        }
        for (shape, rotation) in ends {
            let kind = ElementKind::Shape {
                shape,
                fill: hex(&line.color, line.alpha),
                ink: None,
                hollow: false,
                radius: 0,
                weight: line.width.round().max(1.0) as u32,
                border_ink: None,
                border_color: String::new(),
            };
            self.push(at, kind, rotation, None);
        }
    }

    /// Text in a box: in the middle of its height (a touch low, as the deck draws it).
    fn boxed_text(&mut self, at: Rect, blocks: &[Block], inset: f32, group: Option<Uuid>) {
        const SPACING: f32 = 1.35;
        let tall = |b: &Block| b.lines.len() as f32 * b.style.size as f32 * SPACING;
        let mut y = at.y + (at.h - blocks.iter().map(tall).sum::<f32>()) / 2.0 + 3.0;
        for b in blocks {
            let line = Rect {
                x: at.x + inset,
                y,
                w: at.w - 2.0 * inset,
                h: tall(b),
            };
            self.text(line, b, SPACING, group);
            y += tall(b);
        }
    }

    /// Text on its own. A box only just taller than its lines is a title, set close.
    fn free_text(&mut self, at: Rect, blocks: &[Block]) {
        let lines: f32 = blocks
            .iter()
            .map(|b| b.lines.len() as f32 * b.style.size as f32)
            .sum();
        let close = (at.h - 8.0) / lines < 1.15;
        let mut y = at.y;
        for b in blocks {
            let size = b.style.size as f32;
            let (spacing, down) = if close { (1.1, 0.0) } else { (1.38, 0.15) };
            let h = b.lines.len() as f32 * size * spacing;
            let place = Rect {
                y: y + down * size,
                h: h.max(at.h / blocks.len() as f32 - down * size),
                ..at
            };
            self.text(place, b, spacing, None);
            y += h;
        }
    }

    fn shape(&mut self, item: &Item, media: &HashMap<String, Uuid>, mixed: &mut Vec<String>) {
        let at = Rect {
            x: item.x,
            y: item.y,
            w: item.w,
            h: item.h,
        };
        let text = blocks(&item.paragraphs, mixed);
        let picture = item.fill.as_ref().and_then(Fill::picture);
        let fill = item.fill.as_ref().and_then(Fill::css);
        let boxed = fill.is_some() || item.line.is_some() || picture.is_some();
        let group = (boxed && !text.is_empty()).then(Uuid::new_v4);
        if let Some(&id) = picture.and_then(|src| media.get(src)) {
            let kind = ElementKind::Image {
                media: Some(id),
                radius: 0,
                round: false,
                fill_frame: false,
            };
            self.push(at, kind, item.rotation, group);
        }
        if fill.is_some() || item.line.is_some() {
            let name = item.shape.as_deref().unwrap_or_default();
            let radius = match (item.corner_radius, name, &item.line) {
                (Some(r), ..) => r,
                (None, "RECTANGLE" | "rect", _) => 0.0,
                (None, _, Some(l)) if l.width >= 4.0 => 24.0,
                _ => RADIUS,
            };
            let shape = match name {
                "ellipse" | "OVAL" => ShapeKind::Ellipse,
                _ => ShapeKind::Rect,
            };
            let fill = fill.as_deref().unwrap_or_default();
            self.boxed(at, shape, fill, radius, item.line.as_ref(), group);
        }
        match item.padding {
            _ if text.is_empty() => {}
            Some(p) => self.placed_text(at, p, item.text_anchor.as_deref(), &text, group),
            None if boxed => self.boxed_text(at, &text, 20.0, group),
            None => self.free_text(at, &text),
        }
    }

    /// A table element, cell for cell. Plain colours come with a grey grid; fill objects, which
    /// may be see-through, with a thin green one.
    fn table(&mut self, item: &Item, mixed: &mut Vec<String>) {
        let plain = item
            .cells
            .iter()
            .all(|c| matches!(c.fill, Some(Fill::Plain(_))));
        let (rows, cols) = (item.row_heights.len(), item.col_widths.len());
        let mut table = Table {
            cols: item.col_widths.clone(),
            rows: item.row_heights.clone(),
            cells: vec![frames_core::Cell::default(); rows * cols],
            size: 26,
            border_color: match plain {
                true => GRID.to_string(),
                false => hex("#92FF5F", Some(0.28)),
            },
            border_width: 1,
            ..Table::default()
        };
        for cell in &item.cells {
            let Some(into) = table.cell_mut(cell.row, cell.col) else {
                continue;
            };
            into.fill = cell.fill.as_ref().and_then(Fill::css).unwrap_or_default();
            let text = blocks(&cell.paragraphs, mixed);
            let Some(first) = text.first() else {
                continue;
            };
            into.text = text
                .iter()
                .flat_map(|b| b.lines.clone())
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_string();
            into.color = Some(first.style.color.clone());
            into.bold = first.style.bold;
            into.size = Some(first.style.size);
            into.align = first.style.align;
            into.font = Some(first.style.font.clone());
        }
        let at = Rect {
            x: item.x,
            y: item.y,
            w: item.w,
            h: item.h,
        };
        self.push(at, ElementKind::Table { table }, item.rotation, None);
    }
}

/// The deck as a Design frame. `media` is what each `src` was stored as.
fn build(
    deck: &Deck,
    theme: Theme,
    media: &HashMap<String, Uuid>,
    mixed: &mut Vec<String>,
) -> Result<DesignFrame, Failure> {
    let mut frame = DesignFrame::new(deck.width as u32, deck.height as u32, theme);
    frame.pages.clear();
    for (n, slide) in deck.slides.iter().enumerate() {
        let mut b = Builder {
            width: deck.width,
            height: deck.height,
            elements: Vec::new(),
        };
        for item in &slide.elements {
            match item.kind.as_str() {
                "shape" => b.shape(item, media, mixed),
                "line" => b.connector(item),
                "table" => b.table(item, mixed),
                "image" => {
                    let id = item.src.as_ref().and_then(|s| media.get(s));
                    let kind = ElementKind::Image {
                        media: Some(*id.ok_or("a picture has no file")?),
                        radius: 0,
                        round: false,
                        fill_frame: false,
                    };
                    let at = Rect {
                        x: item.x,
                        y: item.y,
                        w: item.w,
                        h: item.h,
                    };
                    b.push(at, kind, item.rotation, None);
                }
                other => return Err(format!("unknown element type {other}").into()),
            }
        }
        let mut page = Page::new(&format!("Page {}", n + 1));
        match slide.background.picture() {
            Some(src) => {
                page.background = Some("#000000".to_string());
                page.background_media = Some(*media.get(src).ok_or("a background has no file")?);
            }
            None => page.background = slide.background.css(),
        }
        page.elements = b.elements;
        frame.pages.push(page);
    }
    frame.validate();
    Ok(frame)
}

/// Stores a picture file once, by its contents.
async fn store(db: &mut PgConnection, file: &Path, name: &str) -> Result<Uuid, Failure> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let size = imagesize::blob_size(&bytes)?;
    let mime = match file.extension().and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "image/png",
    };
    Ok(sqlx::query_scalar(
        "INSERT INTO media (filename, mime, size_bytes, width, height, sha256, data, template_asset) \
         VALUES ($1, $7, $2, $3, $4, $5, $6, true) \
         ON CONFLICT (sha256) DO UPDATE SET created_at = now() RETURNING id",
    )
    .bind(name)
    .bind(bytes.len() as i64)
    .bind(size.width as i32)
    .bind(size.height as i32)
    .bind(hex::encode(Sha256::digest(&bytes)))
    .bind(&bytes)
    .bind(mime)
    .fetch_one(db)
    .await?)
}

pub async fn run(pool: &PgPool, folder: &Path, brand: &str, name: &str) -> Result<(), Failure> {
    let deck: Deck = serde_json::from_slice(&std::fs::read(folder.join("content.json"))?)?;
    let brand_id: Uuid = sqlx::query_scalar("SELECT id FROM brands WHERE name = $1")
        .bind(brand)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| format!("there is no brand called {brand}"))?;
    let there: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM templates WHERE brand_id = $1 AND name = $2)",
    )
    .bind(brand_id)
    .bind(name)
    .fetch_one(pool)
    .await?;
    if there {
        tracing::info!("{brand} already has a template called {name}; nothing to do");
        return Ok(());
    }
    let look = choose_look(pool, Some(brand_id), None)
        .await
        .map_err(|e| e.message)?;

    let mut tx = pool.begin().await?;
    let mut media = HashMap::new();
    let pictures = deck.slides.iter().flat_map(|s| {
        let items = s.elements.iter().flat_map(|e| {
            let own = e.src.as_ref().into_iter();
            own.chain(e.fill.as_ref().and_then(Fill::picture))
        });
        s.background.picture().into_iter().chain(items)
    });
    for src in pictures {
        if !media.contains_key(src) {
            let file_name = src.rsplit('/').next().unwrap_or(src);
            let id = store(&mut tx, &folder.join(src), file_name).await?;
            media.insert(src.clone(), id);
        }
    }
    let first = ["png", "jpg"]
        .map(|e| folder.join(format!("previews/page-01.{e}")))
        .into_iter()
        .find(|p| p.exists())
        .ok_or("there is no previews/page-01 picture")?;
    let extension = first.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let preview = store(&mut tx, &first, &format!("{name} preview.{extension}")).await?;

    let mut mixed = Vec::new();
    let frame = build(&deck, look.theme.resolved.clone(), &media, &mut mixed)?;
    for line in &mixed {
        tracing::warn!("one colour only: {line}");
    }
    // Text that would not read where it is gets another colour when drawn; say which.
    for (n, page) in frame.pages.iter().enumerate() {
        for (at, e) in page.elements.iter().enumerate() {
            if let ElementKind::Text {
                text,
                color: Some(c),
                ..
            } = &e.kind
            {
                let drawn = e.text_colour(
                    &frame.theme,
                    page.colour_behind(at, &frame.theme).as_deref(),
                );
                if &drawn != c {
                    tracing::warn!("page {}: {text:?} is drawn {drawn}, not {c}", n + 1);
                }
            }
        }
    }

    sqlx::query(
        "INSERT INTO templates (brand_id, theme_id, name, kind, content, preview_media_id) \
         VALUES ($1, $2, $3, 'design', $4, $5)",
    )
    .bind(brand_id)
    .bind(look.theme.row.id)
    .bind(name)
    .bind(serde_json::to_value(&frame)?)
    .bind(preview)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!(
        "saved {name}: {} pages, {} pictures",
        frame.pages.len(),
        media.len()
    );
    Ok(())
}

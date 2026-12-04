# Frames: architecture

What is built now. How to run it is in [README.md](README.md); current work in [PROGRESS.md](PROGRESS.md).

## Parts

| Crate | Job |
| --- | --- |
| `frames-core` | Content types, brand and look rules, built-in templates |
| `frames-render` | Draws a frame; used by the player, the editor canvas and thumbnails |
| `frames-api` | axum + Postgres: frames, brands, templates, media, maps, push to screens (screens are mocked) |
| `frames-editor` | Leptos app: everything under `/frames` |
| `frames-player` | Leptos app: `/play/{slug}`, never shows edit controls |

Migrations are in `migrations/`; an applied one is never edited.

## The app

Tabs: Your frames, Templates, Brands. Media has its own page at `/frames/media`. The editor is
Canva-style: header with Edit | Preview, icon rail with panels (hover peeks, click pins), a toolbar
above the canvas that follows the selection, right panel for the selection only, and a screens bar
(welcome, main, one details screen per item) under the canvas. Edits save by themselves, and are still sent when
the screen or tab is left.

The app's own colours match Nex (dark, lime accent) and live only in `style/theme.css`, with one type
scale (24 / 18 / 15 / 14 / 12 px).

## Brands

- A company only groups brands on the Brands tab. A frame's company comes from its brand.
- Each brand has one look: colours, fonts, logo, edited on the brand page.
- Themes are hidden (`pickers::SHOW_THEMES`). The tables and code remain; each brand's one look is
  stored as its default theme.
- A frame keeps a copy of the look it was made with. After a brand change it is updated on request.
- A frame may have no brand and then gets a plain default look.

## Frames and templates

- Kinds: interactive (timeline or showcase) and design (canvas).
- Every template carries a brand. Built-in templates live in code (`frames-core`), never in the
  database.
- Timelines are continuous (they pan; no pages).
- Item colours default to "Single colour": one fill, brand accent for emphasis only.
- Pictures are never cropped. Leftover space gets the surface colour, or a blurred copy full screen.
- An item's pictures, videos and maps show one at a time (arrows, dots, swipe, remote). A video
  waits to be played and may have a voice-over.
- Each screen has a free-hand layer (`layer`: text, image, logo, shapes) in percent of the screen,
  drawn over content that scrolls. Colours are named places in the brand's look; text that would not
  reach 4.5:1 is drawn in a colour that does.
- Typed text can be S, M or L, bold or italic (`text_styles`, by field).
- Inside a frame one type scale follows the screen's short side (`frames_core::ContentScale`).
- A map can have several numbered pins; a remote's arrows move between them.
- Content fields have serde defaults, so old content always loads.

## Fonts

Ten bundled families: Archivo (and Archivo Expanded), Arimo, Inter, Roboto, Open Sans, Montserrat,
Poppins, Lato, DM Sans, Playfair Display. Latin and Latin Extended; nothing loads from the web. A
name that is not bundled is drawn in the nearest one (`nearest_font`).

## Media

- Stored in the database, reached through the API, referred to by media id.
- `media_refs.rs` is the one place that knows where media can be used. Anything that deletes media
  goes through it.
- Media used by nothing and more than a day old is removed at server start and hourly.

## Maps

The editor draws maps from self-hosted OpenStreetMap data (Protomaps files in `data/maps/`) and
searches addresses with Nominatim through the API. A map is saved into an item as a picture, so
screens never load map data.

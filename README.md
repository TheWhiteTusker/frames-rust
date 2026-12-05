# Frames (Rust)

Standalone Rust rebuild of Nex Frames: an axum API over Postgres, and Leptos (WebAssembly) apps for
the editor and the full-screen player, sharing one renderer. See [ARCHITECTURE.md](ARCHITECTURE.md).

## Run it

The database is [Neon](https://neon.tech) (hosted Postgres; no Docker). First time only: make a Neon
project, open **Connect**, and put its two addresses in `.env` (the pooled one as `DATABASE_URL`, the
direct one as `DATABASE_URL_UNPOOLED`; see `.env.example`). On Vercel, connecting Neon under
**Storage** sets both.

```powershell
copy .env.example .env             # first time only, then fill in the Neon addresses

# build the two web apps (the API serves their dist folders)
cd crates\frames-player; trunk build; cd ..\..
cd crates\frames-editor; trunk build; cd ..\..

cargo run -p frames-api            # http://127.0.0.1:3000  (applies migrations on start)
```

- Editor / gallery: <http://127.0.0.1:3000/frames>
- Player: `http://127.0.0.1:3000/play/<frame-slug>`
- API check: `.\scripts\smoke.ps1` (makes its own temporary database and removes it afterwards)

Tests and browser checks never use the dev database. The scripts ask the API which database it is
on (`/api/health`) and refuse to run against the one in `DATABASE_URL`.

### White Tusker templates and demo frames

The built-in templates are made from `crates/frames-core/templates/white-tusker.json`. Their pictures
are downloaded once, on request. Stop the API first (Windows locks the program file), then:

```powershell
cargo run -p frames-api -- seed-media   # downloads and converts the pictures (a few minutes)
cargo run -p frames-api -- seed-demo    # makes the 12 "White Tusker · …" frames
cargo run -p frames-api
```

`.\scripts\seed.ps1` runs both seed commands. Both are safe to run again: pictures already there are
kept, and the demo frames are made only once, so deleted ones stay deleted. The demo frames copy the
White Tusker theme as it is when they are made.

"Our journey" is used by the Cards, Road, Journey and Wave templates once every item in the JSON has
a numeric year. Fill the years in and restart the API (it rebuilds). Frames already made keep their
old content.

### Maps

An item's "Pictures and videos" can hold a map. "Add to item" saves a picture of the view, so screens
never load map data. The editor draws the map from files in `data/maps/` (Protomaps, no account or
key), served by the API. Address search uses Nominatim through the API: one request a second, answers
cached in the database.

`data/maps/` holds:

- `world.pmtiles`: the whole world at low detail (45 MB), the backdrop.
- `india.pmtiles`: India to street level (5.3 GB; box 68.0,6.5,97.5,35.7).
- `fonts/Noto Sans Regular/`: map lettering (6 MB).

Searching a place that no street-level file covers says "Map data for this area isn't installed yet".

Download with the [pmtiles CLI](https://github.com/protomaps/go-pmtiles/releases). Use a recent date
from <https://maps.protomaps.com/builds/> (old daily builds are removed):

```powershell
pmtiles extract https://build.protomaps.com/20261203.pmtiles data/maps/world.pmtiles --maxzoom=6
pmtiles extract https://build.protomaps.com/20261203.pmtiles data/maps/india.pmtiles --bbox=68.0,6.5,97.5,35.7
```

**Add a region:** extract it into another file in the same folder (any name ending `.pmtiles`) and
restart the API. For example, the UAE: `--bbox=51.4,22.6,56.5,26.2` into `data/maps/uae.pmtiles`.
Avoid boxes that overlap a lot, or names are drawn twice.

**The full world (about 140 GB):** download the daily build itself as
`data/maps/world-full.pmtiles`, delete the other `.pmtiles` files, restart.

**A hosted provider instead:** set these in `.env` and restart.

| Setting | Meaning |
| --- | --- |
| `MAP_TILES_URL` | TileJSON address of vector tiles; when set, the local files are not used |
| `MAP_TILES_KEY` | API key; replaces `{key}` in the address |
| `MAP_TILES_SCHEMA` | `protomaps` (default) or `openmaptiles` |
| `MAP_GLYPHS_URL` | Map lettering, with `{fontstack}` and `{range}` |
| `MAP_FONT` | A font name that address serves |
| `MAP_DATA_DIR` | Folder of local files (default `data/maps`) |

```
MAP_TILES_URL=https://api.protomaps.com/tiles/v4.json?key={key}
MAP_TILES_KEY=your-key
```

`tile.openstreetmap.org` is refused: its rules do not allow this use.

### Editing the UI with live reload

Keep the API running, then in `crates\frames-editor` run `trunk serve` and open
<http://127.0.0.1:8081/frames>. Data requests are forwarded to the API on port 3000.

### Tests and checks

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace             # API tests use a database on this machine, never Neon
```

The API tests (and `scripts/smoke.ps1`) make and drop their own databases on `TEST_DATABASE_URL`,
or on `postgres://frames:frames@localhost:5432/frames` when it is not set. `DATABASE_URL` is ignored
by the tests, and a server that is not on this machine is refused. Start a local Postgres first (for
an existing Docker container: `docker start frames-rust-db-1`).

## Editor theme

All editor colours, radii, spacing, type sizes and fonts live in
`crates/frames-editor/style/theme.css`. The colours match Nex (dark, lime accent); brands never change
them. The ten bundled fonts are in
`crates/frames-editor/fonts`.

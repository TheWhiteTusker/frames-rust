# Progress log

Read this first in a new chat. Update it at the end of every step: change "Where we are" and add a
dated entry under "History". Keep it short and factual.

## UX redesign

**Rule:** all of it on `shrutha` (the user chose this over `feature/ux-redesign`), and it must **never**
reach `master` (no merge, rebase, cherry-pick or PR). Never commit or push to `master`; check the
current branch before every commit or push. Full rule in `CLAUDE.md`.

**Done (2026-12-05):** the home page. `/frames` is one scrolling page (Templates, then Your Frames),
code in `frames-editor/src/home/`, styles in `style/home.css`; `/frames/templates` redirects there.
Five type cards (DIY shows its templates); small pictures (`/media/{id}?w=480`, JPEG and PNG only);
server address from `<meta name="frames-api-base">` (editor; empty = same server). Tests (api,
editor, render), fmt, clippy (native, wasm) pass; both web apps built. **Not seen on screen.**

**Next:** the user checks the home page; then the next part of the redesign (not yet described).

**Not done:** hosting the API on another domain needs CORS; the player's own requests do not read the
server address setting.

**Database:** `.env` points at the Neon dev branch (host `ep-noisy-moon-…`, database `frames`); the
production lines are commented out. Previous file: `backups/.env.before-dev-branch`.

**User's decisions:**

- A full user-experience redesign of Frames, not only the home page.
- Home page: five type cards, small thumbnails; Interactive/DIY, Preview in and Size on the Templates
  heading row; search and Filters (with a Type choice) on the Your Frames heading row.
- Commit each finished piece separately with a clear message; push after checks pass.
- Use the user's new Neon branch from now on, until told otherwise. Not production `neondb`.
- Vercel Preview deployments must not use production `neondb`; automatic deployments of `shrutha`
  are off in `vercel.json` until the preview database is confirmed.

## Where we are (2026-12-04)

**Done 2026-12-04: five small fixes** (page arrows, font box, Esc in Preview, text cursor, tab order).
Tests, fmt, clippy, builds, player check and one browser pass on `frames_tmp` (dropped);
`review/fixes/`. **The user must restart their server.** Product showcase phase: stopped by the user
before any of it was written; do not start it unless asked.

**Done 2026-12-04: Design editor, free-hand (both blocks).** No migration; dev data only read. 37
api, 38 core, 28 editor, 29 render tests; fmt and clippy (native and wasm) clean; both web apps
built; player has no edit controls. Browser passes on `frames_tmp` (dropped); screenshots
`review/design/`. **The user must restart their server** (the old one drops the new design fields on
save).

- Same frame as Interactive: left panels (Elements, Text, Media, Brand, Pages, Layers), toolbar above
  the canvas, mini bar, right-click menu, pages bar below; no right panel. Code in
  `frames-editor/src/editor/design/`.
- Pages have their own seconds (`Page.secs`) and transition; elements an entrance animation. New
  fields in `frames-core/src/design.rs` have serde defaults.
- Not tried in a browser: dragging from panels or from the computer, video, upload, real mouse drag
  of layers and page thumbnails (drag events were simulated), most toolbar controls one by one.
- Not done: rulers (optional).

**Done 2026-12-04: text readable everywhere.** No migration, no data change. 37 api, 36 core, 19
editor, 27 render tests; fmt and clippy (native and wasm) clean; both web apps built; player has no
edit controls (10 White Tusker frames, temporary database, dropped). **No browser check** of the new
colours.

- Text takes white, near-black or black from what is behind it (`stage.rs` `backgrounds`, the
  `--on-*` variables). Brand text and muted colours are not used for words. The accent is, on labels
  (step, year), where it reaches 4.5:1 on what is behind it (added later the same day; tested).
- Free-hand text on "Auto" follows the same rule; a picked colour is kept if it reads (4.5:1).
- `frames-render/src/contrast_tests.rs` draws 9 timeline styles and the showcase (main, welcome,
  details; four item-colour settings) for White Tusker, Drava and Lattice Lane: 4068 texts, none
  under 4.5:1 (172 before). A second test stops a style sheet naming its own text colour.
- Not covered by the test: text over photos or video, the map and attachment screens, editor
  controls, one box lying over another. Disabled buttons stay faint.
- Both on-canvas ways to add pictures stay: the one-home rule is for settings.

**Done 2026-12-04: phase A follow-ups** (8 of 8). No migration. 37 api, 36 core, 19 editor, 25
render tests; fmt and clippy (native and wasm) clean; both web apps built. **No browser check** (asked
not to), so nothing below has been seen on screen. **The user must restart their server.**

- Typing on the canvas is stored and saved on every keystroke without redrawing; Escape takes it back.
- Text on the accent and on filter colours is picked automatically (`contrast_text`); the "Text on
  accent" fields are gone. Dev: White Tusker's stored value set to white
  (`backups/before-accent-text.sql`); frames' own copies are ignored when drawing.
- "+ Media" is gone from the toolbar. The detail canvas's "+" and a card's "Add picture" remain.
- Showcase items have the floating toolbar. Chapters with a voice-over use our video controls; both
  video players have a volume slider that works the voice-over.
- Ctrl+B / Ctrl+I / Ctrl+] / Ctrl+[; shortcuts in tooltips.
- The two leftover `_sqlx_test_` databases are dropped.

**Done 2026-12-04: Editor phase A** (Interactive frames; screenshots `review/phase-a/`). No
migration, dev data not changed. 37 api, 36 core, 18 editor, 25 render tests; fmt and clippy (native
and wasm) clean; both web apps built; player has no edit controls (1 frame). **The user must restart
their server** (the old one drops free-hand items, text styles and extra pins on save).

- Toolbar above the canvas follows the selection; the item's floating bar keeps Duplicate, Delete, ⋯.
- Screens bar with thumbnails; hover peeks a rail panel; right-click menu; photos drag from Media.
- Free-hand text, image, logo and shapes on every screen (`frames-core/src/layer.rs`,
  `frames-render/src/layer.rs`), with snapping and keyboard shortcuts.
- One type scale per screen size (`frames-core/src/scale.rs`); showcase cards sized by item count.
  Timeline card sizes follow the screen only; tab cards stay one size.
- Maps: several numbered pins, draggable; remote arrows move between them.
- Fixed on the way: typed text showing twice on the canvas; showcase filter chips too small and
  "All" unreadable.
- **Not checked:** portrait screens in a browser; smoke test not run.

**Done 2026-12-04: attachment fixes.** No migration, no data change. 37 api, 30 core, 19 render,
14 editor tests; fmt and clippy (native and wasm) clean; both web apps built. No browser check.
**The user must restart their server** (the old one drops the new voice-over field on save).

- Videos on the detail screen wait to be played (own controls, full screen); voice-overs follow
  their video. New optional `voice_over` on an item's video, set under its tile in the right panel.
- Audio (mp3, m4a, wav, aac) can be uploaded and chosen as a voice-over.
- Screens leave out chapters without a video and touchpoints without an image; the editor says so.
- Remote: Back on a full-screen map closes only the map.

**Later, with Auto-play (last on the list):** a video with sound in a video attachment may not start
by itself. Under Auto-play, an item's video still starts by itself, muted, as before.

**Done 2026-12-04: Phase 1 (fixes, fonts, proportions).** No migration. Checks: 36 api, 30 core,
17 render, 14 editor tests; fmt and clippy (native and wasm) clean; both web apps built. No browser
check or smoke test (asked not to). **The user must restart their server** and check on screen.

- Edits are saved on leaving, closing, reloading and Back (`frames-editor/src/autosave.rs`).
- Themes hidden (`pickers::SHOW_THEMES`); one look per brand, edited on the brand page. Dev: 9 unused
  theme rows deleted (`backups/before-one-look.sql`); no frame used one.
- Ten bundled fonts. Dev brand fonts set (`backups/before-brand-fonts.sql`); frames keep their old
  fonts until Review, then Update, on the brand page.
- Gallery name tooltip; blank wizard preview until a style is chosen; media carousel on the detail
  screen; one type scale in `theme.css`; `ARCHITECTURE.md` (there was none before).
- Unused media older than a day is removed at start and hourly. First restart removes one file on
  dev, the NEX logo (the user said let it go; `backups/before-media-sweep.sql`).

The attachment problems found then are fixed (next entry), except Auto-play video sound.

**Done 2026-12-04: six small fixes.** No migration, no data change. Editor rebuilt; 12 editor tests,
fmt and clippy (native and wasm) clean; no browser check (asked not to).

- Gallery names: two lines, then ellipsis, with a tooltip. Wizard preview shows from step 1.
- Brands: one plus on "New theme"; the trail ends at "Brands".
- Map dialog: country names below zoom 1, read from the world file (checked in node, 28 names).
- A replaced map picture is deleted when the editor is closed (not at once: Undo needs it), if
  nothing uses it. Closing or reloading the tab leaves it in Media.
- `.gitignore`: `*.sql` ignored except `migrations/`. The user was given the commands to delete
  `old-history`; **not run by us**.

**Done 2026-12-03: maps in item media** (screenshots `review/maps/`). Migration 0015 (address search
cache; already applied to dev). **The user must start their server again.**

- "+" in "Pictures and videos" offers Photo / Video / Map; tiles drag to reorder. Screens show a saved
  3840x2160 picture with the pin on top, full screen with heading and pin card; they never load map data.
- "+ Map" attachment and the wizard's Map extra are gone; no frame or template had one.
- Map data is local: `data/maps/world.pmtiles` (45 MB) and `india.pmtiles` (5.3 GB, build 20261203),
  served with Range requests; lettering in `data/maps/fonts`. Not in git. See README "Maps".
- Address search: Nominatim, User-Agent "Frames (White Tusker) - hello@thewhitetusker.com" (the
  user's instruction).
- Collins map added to the "Selected work" frame on dev (approved). Backups:
  `backups/before-maps.sql`, `backups/before-collins-map.sql`. The pin is OpenStreetMap's "Border
  Security Force, Yelahanka" (13.12728, 77.60791); **the user should confirm the spot**.
- Checks: 35 + 30 + 15 + 11 tests (api, core, render, editor), fmt and clippy (native and wasm)
  clean; real builds of both web apps. No smoke test (asked not to).
- Left for later: dragging the pin, several pins, remote and auto-play for maps, "Map" on the canvas
  "+", removing replaced map pictures from Media.

**Done 2026-12-03: app colours match Nex** (`theme.css` only; the screenshot of Nex never arrived, so
only the given values were used).

**Done 2026-12-03: bugs and UI consistency pass.** Editable step labels with automatic numbering,
editable Details screen, header menu, Branches outline; shared controls in `frames-editor/src/ui.rs`
and `style/ui.css`; Templates filter row. Screenshots `review/ui-pass/` (old colours).

**Git:** the user made an initial commit on 2026-12-03 and pushed it (`origin/master`, without
`backups/` or map data). The local branch `old-history` still holds database dumps: do not push it.
Do not commit or push unless asked.

**Priority changed on 2026-12-03:** get the project ready to show for review: finish the editor and
UX changes. **No git for now** (the user's decision), so skip the commit steps further down.
UI polish is now in scope.

**Done 2026-12-03: Templates toolbar.** Interactive/Design toggle in the middle; "Preview in", theme
and size are behind one "Filters" button. 9 editor tests, fmt and clippy (native and wasm) clean,
editor built; not checked in a browser. Before: `backups/source-before-template-filters/`.

**Done 2026-12-03: pictures are never cropped.** No migration, no data change (it is all drawing,
so the 12 White Tusker frames have it too). **The user must restart their server.**

- Every picture and video is shown whole. Full-screen welcome slides and design page backgrounds sit
  over a blurred copy of themselves; marker pictures are fitted inside the shape.
- Fit and Focus are gone from the UI and the content (`Fit`, `image_fit`, `Focus` removed; saved
  content that still has them loads, and a test says so). The white plate behind client logos is gone,
  so logos may be hard to see on a dark card.
- Checked: 31 API, 27 core, 9 editor, 15 render tests; fmt and clippy clean; smoke 16/16; player DOM
  check on 3 frames; browser on `frames_tmp` (dropped). Screenshots `review/16-…` to `20-…`.
- Source before it: `backups/source-before-no-crop/`.

Working rules are now in `CLAUDE.md` ("How we work on Frames").

**Done 2026-12-03: two review fixes.** No migration. **The user must restart their server** (the
old one does not know "single").

- Item colours: "Single colour" (neutral fill, accent for emphasis) is the default for new frames and
  built-ins, and was set on the 12 "White Tusker · …" frames (content otherwise unchanged; the other
  5 untouched). A frame without the field still draws with the brand palette. Showcases offer
  "Single colour" or "Theme surface".
- Road circles have a ring; "Drag to explore" is white on a dark pill.
- Checked: 31 API, 26 core, 9 editor, 15 render tests; clippy and fmt clean; smoke 16/16; player DOM
  check on 3 frames; browser on `frames_tmp` (dropped). Screenshots `review/11-…` to `15-…`.
- Backups: `backups/before-single-colour.sql`, `backups/source-before-colour-fixes/`.

**Done 2026-12-03: White Tusker templates.** Built-ins come from
`frames-core/templates/white-tusker.json` (10 timeline and 4 showcase cards, counting the two Plain
ones), every template carries a brand and theme, frames have an editable heading and subtitle,
`seed-media` / `seed-demo` commands (see README). Migrations 0013 and 0014. 31 API, 24 core,
8 editor, 13 render tests pass; fmt and clippy (native and wasm) clean; smoke 16/16; both web apps
built; browser checked on a temporary copy of the dev data (since removed). The real import fetched
58 of 59 pictures (`og-image.jpg` is a 404 on the site and no template uses it).

**The user then ran the seeds** (seen 2026-12-03: dev database at migration 14, 91 media, 17 frames).

**Done 2026-12-03: app theme.** `theme.css` colours copied once from the Drava default theme (sidebar,
raised, hover and border are shades of its Background/Surface); editor rebuilt. Previous file:
`backups/theme.css.before-drava`.

**Done 2026-12-03: review prep, all 10 items** (screenshots in `review/`; source before it:
`backups/source-before-review-prep/`). No migration. **The user must restart their server**: the old
one does not know the new content fields and would drop them on save.

- Item colours come from the brand palette (`Theme.palette`), stay with the item
  (`TimelineEvent.colour`); `item_colors`: palette / single accent / tints.
- Tab cards (landscape): picture on top, one height, 4.5 visible. Tab cards, Road and Wave are centred
  with the heading. Welcome loop has no heading; `idle.off` switches it off. Detail view has
  prev/next and a logo.
- Editor: icon header with Edit | Preview, left rail (Items, Styles, Brand, Settings, Media), right
  panel for the selection only, Welcome / Timeline / Details tabs, icon toolbar, marker popover,
  automatic "Step N" numbering. The design editor is unchanged.
- Filters has "Use brand colours": frames made earlier keep their stored filter colours until used.

Last checks: 31 API, 25 core, 9 editor, 15 render tests; fmt and clippy (native and wasm) clean;
smoke 16/16; player has no edit elements (4 frames); browser checked on a temporary database
(since dropped); both web apps built.

Seen, not changed: portrait tab cards keep the old arrangement. (The unreadable text, the hint and
the leftover test databases noted here were fixed later.)

**Waiting for the user:**

- The updated `white-tusker-template-content.json` (Collins address: BSF Campus, Yelahanka) did not
  attach; the template file is unchanged. No map pin (no map image yet).
- The White Tusker theme has poor contrast (Surface `#4A5565` under black text). Their data.
- Years for four "Our journey" items.

Backups: `backups/before-white-tusker.sql`, `backups/source-before-white-tusker/`.

**Done 2026-12-03: purge and test safety.** The 110 soft-deleted frames and 31 unused pictures are
gone (NEX logo kept); backup `backups/before-purge-2026-12-03.sql`, restore tested. Left: 4 frames,
3 pictures. `scripts/smoke.ps1` makes its own temporary database (14/14) and, like
`check-player-dom.ps1`, refuses an API on the dev database (`/api/health` now names it).
`scripts/seed.ps1` had no demo data then (it has now).

**Done 2026-12-03 with that request:** Media can delete a picture used only by deleted frames and
says so; `media_refs.rs` now also finds `video`, `voice_over` and `background_media` (it missed
them; no data was affected); Move brand dialog spacing; Cards toolbar sits above the card, or below
when there is no room, and stays inside the view. 25 API, 19 core, 8 editor, 13 render tests pass.

**Done 2026-12-03: the six fixes** (summary sent).

1. Brandless frames: pickers and Look panel handle "No brand". The four "Sample Co" frames and the
   unnamed timeline 77030b68 were soft-deleted (user approved).
2. Built-in templates live only in `frames-core/src/builtin.rs` (9 timeline styles + Plain showcase).
   Migration 0012 removes the stored rows; a test fails if one is stored.
3. `autoplay_show_details` (default on, Look panel toggle). Timeline: pan, open details (8 s, video
   to its end, max 30 s), continue; no attachments. Showcase: details then attachments. Off:
   timeline pans only, showcase stays on its grid.
4. Tab cards are centred below the heading.
5. Cards positions come from the shared layout engine; same look; marker menu added.
6. Brands tab / wizard browser check: 32/32. Fixed: old `/c/…` links landed on `/frames`.

Last checks: 22 API, 19 core, 8 editor, 12 render tests pass; fmt and clippy (native and wasm)
clean; both web apps built. Backup: `backups/before-fixes-2026-12-03.sql`.

Earlier the same day: continuous (non-paged) timelines with `frames-render/src/pan.rs`, and Drava as
the template brand (`app_settings.template_preview_brand_id`, migration 0011,
`GET /api/templates/look`).

## Audit (stopped)

Stopped by the user on 2026-12-03 because the editor is being redesigned. **Nothing here is to be
fixed unless asked.** Done on a temporary database (since dropped), at 1366×768 and 1920×1080;
screenshots were temporary and are not kept. Speed (area 7) was not measured.

**Worked:** gallery search, filters, rename, duplicate, delete, push; Preview in, Use template, Save
as template; Review outdated frames; every wizard step and Back; extras upload; media delete rules;
player: all 12 layouts, drag on long timelines, tap, gallery, video, map, touchpoints, chapters, idle
timeout, auto-play on and off, remote on timeline and showcase.

**Broken or confusing:**

- Gallery: no way to remove a frame from a screen; pushing over another frame asks nothing; push rows
  do not refresh after a push; unstyled "Clear filters" in the popover; Escape does not close it;
  names cut to "White Tusker · Ca…".
- Templates: no search; cards tiny at 1920; "1366 × 768 · 1366 × 768" in the size list; Use template
  buttons crowd the Brand field.
- Brands: a bad hex stays in the box beside "Saved" and is not stored; deleting a colour or logo in
  use does nothing, silently; "Add brand" creates "New brand" at once; breadcrumb says "Brand";
  "+ + New theme"; swatches omit the accent; text size preset did not change the preview.
- Wizard: preselects the first company's brand (Lattice Lane), not White Tusker; preview blank on
  steps 1–3; summary omits the template; no brand creation inside the wizard (architecture doc asks
  for it); reload loses the choices.
- Media: no navigation link to the page (only one from an editor field); logos cropped; no search;
  SVG and PNG copies look like duplicates; refusal message sits at the top, says "0 brand(s)", button
  stays "Really delete?"; upload error repeats the file name.
- Player: in an open map, remote arrows reach the hidden buttons underneath; showcase grid does not
  mouse-drag (wheel and finger swipe work); lower showcase rows are cut with no scroll hint; Tab
  cards pictures show as slivers; auto-play waits about 17 s on the welcome screen first; videos
  start muted.
- `app.css` still has a few hard-coded colours.

## Left over (not started)

- Not tried: real touch hardware; video timing with a real video file (only browser-recorded clips).

### Review punch list (screenshot pass on 2026-12-03)

1. Preview and thumbnails show a bright scrollbar (timeline and showcase).
2. Player welcome screen with no pictures is an empty grey page with faint text.
3. Brand cards: the 4 swatches omit the accent colour and dark ones barely show.
4. Media: logos are cropped, names are `frames-seed-…`.
5. Brand page: breadcrumb says "Brand" instead of the name; "+ + New theme".
6. Showcase filter chips have tiny text.
7. Sidebar shows the placeholder "you@example.com".
8. Demo content: White Tusker frames cover interactive; there is no Design frame to show.
9. Your frames cuts names to "White Tusker · Ca...", so the demo frames differ only by thumbnail.
10. Showcase cut-out pictures crop at the top of their cards (What we do).

Not yet looked at: Design editor, item detail, most dialogs and menus.

## Decisions that still apply

- Templates carry their own brand (built-ins: setting `builtin_template_brand_id`, White Tusker).
  This replaced "Drava as template preview default". Never hard-code theme colours.
- Template picture downloads happen only in `seed-media`; tests and checks use `--fixture`.
- Companies only group brands on the Brands tab. No company switcher, nothing else scoped by company.
- Routes: `/frames`, `/frames/templates`, `/frames/brands`, `/frames/brands/{id}`, `/frames/media`,
  `/new`, `/edit/{slug}`. Old `/c/…` URLs redirect.
- A frame's company is derived (frame → brand → company). A frame may have no brand; it then gets the
  plain default look and the Look panel shows no brand.
- Every brand is in exactly one company; every company has at least one brand and exactly one default.
- A company can be deleted only with a single unused brand.
- Never edit an applied migration; add a new one.
- Tests and browser checks never run on the dev database.
- Anything that deletes or migrates media must use `crates/frames-api/src/media_refs.rs`.
- Device testing (BrightSign/TV) and LAN tests are postponed; revisit before the renderer grows.
- Goal now: ready for a review demo, including UI polish.
- Git: do not commit or push unless asked; never commit `backups/` or database dumps.

## Working notes

- Run: `docker compose up -d db`, then `cargo run -p frames-api` (http://127.0.0.1:3000/frames).
  Stop the API before rebuilding it (Windows locks the exe).
- UI changes need `trunk build` in `crates/frames-editor` (player: `crates/frames-player`).
- Checks: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`.
- **Browser checks and smoke tests always use a temporary database, never the dev DB** (user's
  rule). `scripts/smoke.ps1` does this itself. For other checks: create `frames_tmp`, start the API
  with `CARGO_TARGET_DIR=target/verify`, `DATABASE_URL=…/frames_tmp`, `BIND_ADDR=127.0.0.1:3011`,
  then stop it and drop the database.
- Do not stop the user's own server; ask them to restart it.
- Database backups: `backups/before-0008.sql`, `backups/before-0009.sql`.
- The user runs commands themselves and is not a Rust developer: give exact PowerShell commands.

## Open gaps (not scheduled)

- Renderer uses only colours, fonts and radius from theme tokens (not type scale, spacing, border,
  logo).
- Design editor has no Brand panel and still uses the old layout.
- Template preview modal is a still, not the full player.
- Nex integration (screens are mocked).

## History

- **Up to 2026-12-02:** workspace, API, player, editor, wizard, media, interactive and design
  editors, 9 timeline styles, templates tab. Then Company → Brand → Theme with a company switcher
  (migration 0008).
- **2026-12-02, Round 1 change:** company scoping removed (migration 0009, media de-duplicated by
  sha256, merging one row), Drava moved to White Tusker (0010), new Brands tab grouped by company,
  default-brand rules in the API, Move to company, grouped brand pickers.
- **2026-12-02:** temp API on :3010 stopped. Checked that nothing refers to the merged-away media id
  `3961615e-474f-4893-af37-acbf8a0b019e`, so no fix migration was needed. `cargo test --workspace`
  passed (18 API tests at that time). An unrequested delete of Drava `190af877…` was blocked by the
  permission classifier; it was approved by the user afterwards (step 3).
- **2026-12-02:** added `media_refs.rs` (used by the media delete route and a startup warning) and
  two tests. `cargo test -p frames-api`: 20 passed; fmt and clippy clean.
- **2026-12-03:** added this file and `CLAUDE.md`. :3000 is running the new build.
- **2026-12-03:** user dropped git for now and set the goal: editor and UX ready for review. Took a
  read-only screenshot pass and wrote the punch list.
- **2026-12-03:** built the continuous timeline and template brand (above). 21 API, 17 core,
  8 editor and 11 render tests pass; clippy and fmt clean; both web apps built.
- **2026-12-03:** the six fixes (above). Migration 0012. Browser checks against temporary APIs:
  Brands tab and wizard 32/32; video 4 s and 38 s clips closed at 3.9 s and 29.9 s; Cards drag, tap,
  "+" and marker menu worked.
- **2026-12-03:** fixed the media reference gap and deleted-only media; two layout fixes (browser
  checked against a throwaway database); wrote the purge preview.
- **2026-12-03:** user approved the purge (keep the NEX logo): backed up, deleted 110 frames, 2
  push-history rows and 31 pictures. Temporary-database guard for scripts; smoke.ps1 brought up to
  date (it predated companies); Sample Co seed removed.
- **2026-12-03:** White Tusker templates (above). AVIF is decoded in pure Rust (`re_rav1d`);
  see-through pictures are saved as PNG, not JPEG; client logos sit on a white plate. Rehearsed on a
  temporary copy of the dev data; fixed the welcome-screen heading alignment found there.
- **2026-12-03:** Drava colours in `theme.css`. Started an audit of everything outside the editor;
  stopped by the user (notes above). Temporary API and database removed.
- **2026-12-03:** review prep (above): 10 of 10 done, checked in a browser on `frames_tmp`, which was
  dropped afterwards. Dev database untouched (17 frames, 91 media).
- **2026-12-03:** two review fixes (above). Dev database: backed up, then `item_colors` set on the 12
  White Tusker frames only.
- **2026-12-03:** pictures never cropped (above). Dev database not written to.
- **2026-12-03:** the user's working rules added to `CLAUDE.md`.
- **2026-12-03:** Templates toolbar: centred toggle, one Filters button (not browser checked).
- **2026-12-03:** UI consistency pass, Nex colours, maps in item media with local Protomaps data
  (above). Checked on `frames_tmp`, dropped afterwards. Dev: backed up, Collins map added to
  "Selected work"; saving also dropped the retired `image_fit` and wrote two defaults on that frame.
- **2026-12-04:** six small fixes (above). Confirmed GitHub holds only `master`, with no dumps.
- **2026-12-04:** Phase 1 (above). Dev: backed up, 9 theme rows deleted, three brands' fonts set.
  Sweep rehearsed on `frames_tmp`, dropped afterwards.
- **2026-12-04:** attachment fixes (above). Dev database not written to.
- **2026-12-04:** Editor phase A (above). Browser pass on `frames_tmp` (a copy of dev), dropped
  afterwards.
- **2026-12-04:** phase A follow-ups (above). Dev: backed up, one value changed (White Tusker's text
  on accent). No browser check.
- **2026-12-04:** text readable everywhere (above). Dev database only read.
- **2026-12-04:** accent allowed on step and year labels where it passes 4.5:1 (White Tusker red on
  white again).
- **2026-12-04:** Design editor Block 1 (above). Dev database only read.
- **2026-12-04:** Design editor Block 2 (above). Dev database only read.
- **2026-12-04:** "Budget mode" added to `CLAUDE.md` at the user's request (until they say otherwise).
  It overrides the usual checks and report format. No code changed.
- **2026-12-04:** new `import-design` command (`design_import.rs`); 37 api tests, fmt, clippy pass.
  Run once on dev (backup `backups/before-drava-template.sql`): Design template "Six TVs, one tablet",
  Drava, 10 pages, 15 pictures. Source copied from Downloads to `templates/source/drava-six-tvs/`
  (untracked). Not checked on screen.
- **2026-12-04:** `import-design` reads fill objects, picture backgrounds, connectors, bullets; Design
  elements gained `letter_spacing` and `border_color` (gradients/transparency are CSS in `fill`). Tests,
  clippy, fmt pass; both web apps built. Imported "Three products" (27 pages) on dev, backup
  `backups/before-three-products.sql`. Source is in `templates/source/`. Not checked on screen; the
  user must restart the server.
- **2026-12-04:** Design fixes: elements may hang off the page (veiled in the editor); brand cards
  380 px grid; Icons section and "From templates" in Elements; template pictures hidden from Media
  (migration 0016, marking approved by the user; applies at next server start; backup
  `backups/before-template-assets.sql`). Tests, fmt, clippy pass; both web apps built. Not checked on
  screen. Tables (part 4) not started.
- **2026-12-04:** tables in Design (`frames-core/src/table.rs`, `design/table.rs`): size picker, cell
  typing with Tab, rows/columns, merge, fill, borders, align, draggable lines; the importer now makes
  table elements (not run since). Existing templates not re-imported. Tests, fmt, clippy pass; both web
  apps built. Not checked on screen; the user must restart the server.
- **2026-12-04:** brand cards smaller (320 px wide, 170 px preview, logo up to 44 px). CSS only; editor built.
- **2026-12-04:** fixed: mouse-dragging in Design still stopped at the page edges (reported done earlier, was not). Editor tests, fmt, clippy pass; editor built. Not checked on screen.
- **2026-12-04:** editor tweaks: Edit | Preview above the canvas; "Body", no "When tapped"; attachment
  titles, descriptions, preview popup and rotation (`MediaRef.title/rotate`; no migration); "+ Add" stays;
  Cards and Tab cards text no longer cut (line counts are estimated). Tests, fmt, clippy pass; both web
  apps built. Not checked on screen; the user must restart the server. "Budget mode" renamed and permanent.
- **2026-12-04:** "Design" shown as "DIY", items as "sections"; hover label; bigger section toolbar and
  "+"; one Attachments row (Photo, Video, Map, Touchpoints; video chapters can no longer be added); left
  panel click brings the section into view. Tests, fmt, clippy pass; both web apps built. Not checked on
  screen. J: was full: removed the temporary build caches `target/verify` and `target/chk` (56 GB).
- **2026-12-04:** showcase styles Grid, Carousel, Strips, Wheel, Folders (`frames-render/src/showcase.rs`), switched in the
  toolbar; Key facts, QR code (`qrcode` crate), Related, short line, several filters; Strips fill exception in CLAUDE.md.
  Built-in showcase templates are now Folders, Strips, Wheel, Carousel, Grid, Our clients. No migration, dev data not touched.
  Tests (core, render, editor, api), fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen; the user
  must restart the server.
- **2026-12-04:** Folders fixes: clicking a card picture on the canvas opens Change / Rotate / Remove (new `cover_rotate`);
  Folders has two body boxes (bullet lines = left, the rest = right; same stored `body`, no migration); empty-space click closes
  a folder; section bar sits beside its tab. Wheel removed from the showcase picker and templates (saved "wheel" loads as
  Carousel; none on dev, read only). Tests, fmt, clippy pass; both web apps built. Not checked on screen; restart needed.
- **2026-12-04:** free-hand items (Interactive): drawn over content and take the pointer first; toolbar and right panel show
  controls per kind (new `LayerItem` rotate, transparency, border, radius; no migration); small bar beside the selected item;
  Paste only on Ctrl+V and right-click. Tests, fmt, clippy pass; both web apps built. Not checked on screen; restart needed.
- **2026-12-04:** Interactive editor: one place per control (rule added to CLAUDE.md). Toolbar: text formatting and style
  controls only; picture, logo, shape, section settings (incl. Marker, card picture) in the right panel; one Rotate button.
  Editor tests, fmt, clippy pass; editor built. Not checked on screen.
- **2026-12-04:** Sections sidebar is an accordion listing each section's attachments (thumbnail or icon, title; drag to reorder
  pictures); new `Sel::Media` keeps sidebar, right panel and screens bar in step; right panel shows only the selected
  attachment's settings. Tests, fmt, clippy pass; both web apps built. Not checked on screen.
- **2026-12-04:** four batches: Delete section only on floating bar / right-click (bar also on the details screen); Strips are a
  draggable row (fifth-width, open 60%, one back arrow, no filters); save status as text; peek panels close at once; your
  templates first by last use (**migration 0017**, applies at next start; backup `backups/before-template-used.sql`); wizard
  preview popup, note, portrait shape; carousel chevrons. Tests, fmt, clippy pass; both web apps built. Not checked on screen.
- **2026-12-04:** fixes from testing: no hover panels; no floating bar on sections (Duplicate/Delete under the thumbnails);
  empty click deselects; zoomed canvas scrolls to the track with the bar; Strips back button, no fades, hint above the bar;
  one chevron button for pictures (carousel side arrows hidden); QR code and Related removed (fields kept, `qrcode` dropped);
  portrait wizard preview and `?size` kept current. Core, editor, render tests, fmt, clippy (native, wasm) pass; both web
  apps built. Not checked on screen.
- **2026-12-04:** open strip too zoomed in: smaller type (heading 40, sub 22, body 21 at 1080), smaller numbers (48), no empty
  top row, wider pictures column. Render tests, fmt, clippy pass; both web apps built. Not checked on screen.
- **2026-12-04:** touchpoints, part 1 of 2 (`frames-core/src/touch.rs`, `frames-render/src/touch.rs`, `editor/touch.rs`): markers in
  Interactive (+ Add) and DIY (Elements), pinning, right-panel settings, Text and Pictures popup, old attachments converted on
  load (dev has one, empty; read only). No migration. **Part 2 left:** Video, Magnify, Map, remote/keyboard. Tests, fmt, clippy
  pass; both web apps built. Not checked on screen; restart needed.
- **2026-12-04:** touchpoints part 2: popup holds optional text and/or picture, video and map slides; Magnify gone; sizes
  XS/S/M (existing markers now S); remote/keyboard; markers pin to round timeline markers. Resizable side panels in both
  editors (`editor/edges.rs`, localStorage). **Case studies batch not done: its text never arrived.** No migration, no data
  change. Tests (core, render, editor, api), fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen;
  restart needed.
- **2026-12-04:** fixed: touchpoints were invisible in Preview and on screens (`stage.rs` did not load the touch styles). Render tests,
  fmt, clippy pass; player built. Not checked on screen; Ctrl+F5 is enough.
- **2026-12-04:** popup auto-close waits while its video plays. Case studies (wheel) and Feedback (wall, local QR via `qrcode`) added as
  kinds of showcase (`ShowcaseLook.kind`; DB main_type stays showcase, no migration): `frames-core/src/cases.rs`,
  `frames-render/src/cases.rs`, grouped in +New and Templates, two built-in templates (Challenge, Results, Quote left empty).
  Tests (core, render, editor, api), fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen; restart needed.
- **2026-12-04:** case studies: split view (wheel 45% left, or along the bottom; the case opens beside it, × or 60 s returns), no
  separate screen; no arrows on screen, upright cards, few cards repeated, band for the progress bar. Feedback cards got a floating
  bar (Duplicate, Delete, ⋯). Render and editor tests, fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen.
- **2026-12-04:** left navigation: Frames group (Templates, Brands, Your frames), tab row removed, breadcrumbs also in the editor
  (hidden under 1200 px). Side panels' grids and fields follow the panel width; touchpoint slides show an icon, not a broken image.
- **2026-12-04:** welcome screens (a fourth showcase kind, `frames-core/src/welcome.rs`, `frames-render/src/welcome.rs`): guests
  are the sections; built-ins 110–112 (Spotlight, Split, Together); `Theme.brand_name` added. No migration, dev data not touched.
  Tests (core, render, editor, api), fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen; restart needed.
- **2026-12-04:** Frames sub-pages moved out of the sidebar back to a tab row (Templates, Brands, Your frames) beside "+ New"; sidebar has one Frames item. Editor tests, fmt, clippy pass; editor built. Not checked on screen.
- **2026-12-04:** testing fixes: Brands button beside "+ New" (tab removed); type cards trimmed; touchpoint size L; media chips and pictures-only Photo picker; confirm buttons focused, Enter submits no form (wizard: Next); wizard preselects a template of the chosen showcase kind; DIY picture-frame tiles removed. Core and editor tests, fmt, clippy pass; both web apps built. Not checked on screen.
- **2026-12-04:** set up on a second machine (`D:\Github\frames-rust`, no Docker): portable PostgreSQL 16.11 in
  `C:\Users\Kushal\tools\pgsql` (data `C:\Users\Kushal\tools\pgdata`, user/password/db `frames`, port 5432) instead of
  `docker compose`. `.env` copied from the example; both web apps and the API built; API running on :3000, migrations
  applied to the new empty database. No code changed; seeds not run.
- **2026-12-04:** Vercel: draft `vercel.json` only (three services, public rewrites, no bindings: the web apps call the
  API from the browser on the same domain). No app code changed, nothing deployed. Waiting for the user: service names
  and paths, how to run the API (Vercel Rust function, container, or elsewhere), hosted Postgres, map tiles provider.
- **2026-12-04:** Vercel build failed: Rust service needs an `entrypoint`. Set it to `src/main.rs` (a guess; Vercel's docs
  don't say the format). `main.rs` now runs the same router through `vercel_runtime` (axum layer) when `VERCEL` is set, and
  skips the hourly media sweep there; sqlx gained `tls-rustls` for hosted Postgres. Local server unchanged. 37 api tests,
  fmt, clippy pass. Not committed or pushed yet. Still needed on Vercel: a hosted `DATABASE_URL`; uploads over 4.5 MB fail.
- **2026-12-04:** Vercel web apps: services now point at `web/editor` and `web/player` (no Cargo.toml there, so Vercel
  doesn't treat them as Rust functions); `web/build.sh` builds the crate with trunk into that folder. Fixed for Vercel's
  image: trunk goes in `~/.local/bin`, and the toolchain install retries when the two builds collide. Player build checked
  locally; the user pushes.
- **2026-12-04:** Vercel: trunk's gnu build needs glibc 2.35 (Vercel has older); `web/build.sh` now downloads the static musl build.
- **2026-12-05:** Vercel, not pushed (user said don't push): API runs as a plain server on `$PORT` (Vercel's builder runs a
  binary without `vercel_runtime` as a standalone server), `vercel_runtime` removed, reqwest on rustls (no OpenSSL). Faster
  builds: compiled output goes to `.vercel/cache` (kept between successful builds; API via `crates/frames-api/.cargo/config.toml`,
  web apps via `web/build.sh`), incremental release builds there; each web app gets its own toolchain and trunk folder (the
  parallel builds collided: "text file busy", exit 126). Code split not needed: already 5 crates. 37 api tests, fmt, clippy pass.
- **2026-12-05:** at the user's request, merged `vercel-setup` into `master` (`a417672`) and pushed: Vercel production build triggered. Needs a hosted `DATABASE_URL` before the API works online.
- **2026-12-05:** Neon instead of Docker: migrations use `DATABASE_URL_UNPOOLED` when set (Neon's direct address; the pooled one
  can't hold the migration lock), everything else `DATABASE_URL`; `docker-compose.yml` removed; README and `.env.example` describe
  Neon; `smoke.ps1` uses `psql` and an optional `TEST_DATABASE_URL`. 37 api tests, fmt, clippy pass; API started with the direct
  address (migrations ran). Not committed. CLAUDE.md's restart block still says `docker compose up -d db` (left for the user).
- **2026-12-05:** Neon project linked: `frames` (`calm-glitter-66025775`, org `org-odd-feather-68411587`, branch `production`,
  region ap-southeast-1) with `neon init --services postgres`. Added `.neon`, `neon.ts` (starter, no services), `package.json`,
  `package-lock.json`; `.gitignore` gained `.neon`, `node_modules/`. Neon's values are in `.env.neon` (ignored); `.env` restored
  to the local database (backup `backups/.env.before-neon`). API started on Neon at :3011: migrations ran, `/api/health` ok
  (`neondb`); stopped. Neon plugin (skills + MCP) installed for Claude Code, skills for Gemini/Copilot/Antigravity. Not deployed.
- **2026-12-05:** at the user's request, one `.env`: Neon's addresses are now active there, the local address is kept as a
  comment, `.env.neon` deleted. The server now uses the (empty) Neon database; frames and media are still only local.
- **2026-12-05:** deleted the `review/` screenshots (186 JPGs) at the user's request; older entries still mention them. Not committed.
- **2026-12-05:** exported the dev database for Neon (read only): `db_backup.dump` and `db_backup.sql` (both ignored by git) and
  `DB_RESTORE.md`. Not restored anywhere. The app needs a TLS feature on `sqlx` (root `Cargo.toml`) before it can use Neon; not
  changed.
- **2026-12-05:** added `tls-rustls-ring-webpki` to `sqlx` (not committed). Both dumps restored into a temporary postgres:16 container
  and matched row counts and media bytes; `DB_RESTORE.md` updated. TLS not tried against Neon. The container `frames-restore-test`
  is for the user to remove.
- **2026-12-05:** merged the remote Vercel work: conflicts in `.gitignore`, `Cargo.toml`, `Cargo.lock`, `PROGRESS.md` resolved
  (both sides kept; `sqlx` keeps `tls-rustls-ring-webpki`). The user commits.
- **2026-12-05:** checked `.env` pointing at Neon (read only). TLS connects. Neon holds only seeded brands (no frames or media: our
  dump is not loaded) and its migration checksums are from CRLF files, so the app stops with `VersionMismatch(1)`. Nothing
  changed on Neon; waiting for the user.
- **2026-12-05:** restored `db_backup.dump` into a new Neon database `frames` (row counts, media bytes and migration records match
  local); `neondb` untouched. `.env` points at `frames` with `FRAMES_SEED=0`; added `.gitattributes` (not committed). App start against
  Neon not tried. Do not run `cargo test` with this `.env`.
- **2026-12-05:** merged `origin/master` (`9e14ea7`: review screenshots deleted, `DB_RESTORE.md`, `sqlx` TLS feature) into the
  local Neon commits; the only conflict was `PROGRESS.md` (both sides' entries kept). The user commits.
- **2026-12-05:** merged the teammate's move to Neon; only `PROGRESS.md` conflicted (both kept). 37 api tests (local database),
  fmt, clippy pass. The user commits.
- **2026-12-05:** `.env`: both Neon addresses point at `frames`; added `TEST_DATABASE_URL` (local). Tests replace `DATABASE_URL`
  with it and refuse any server not on this machine (`crates/frames-api/src/test_db.rs`, `ctor`); `smoke.ps1` the same (not
  run). 38 api tests, fmt, clippy pass. Local database: `docker start frames-rust-db-1`. Not committed.
- **2026-12-05:** `neondb` backed up (`backups/neondb-before-restore-2026-12-05.dump`, listed and read back), then our data restored
  into it: row counts, content, media bytes and migration records match local. Vercel API answers from `neondb` (not checked in a
  browser). The Neon `frames` database is kept until the user says to delete it.
- **2026-12-05:** speed, on branch `shrutha`, **not committed** (`master` deploys to production; do not change it unasked).
  Production runs in iad1, database in Singapore: `vercel.json` now asks for sin1. `/api/media` was slowest (6-7.5 s): thumbnails
  now ask `?usage=false`. Pool timeouts set; the missing-media check is skipped on Vercel. Media caching already worked.
  38 api and 29 editor tests, fmt, clippy pass; editor built. Not measured in production after the change.
- **2026-12-05:** editor consistency (not committed): one outlined button style (toolbar `.fx-tool` included); shared header, Edit |
  Preview and zoom bar; DIY pages bar like the screens bar; template preview (player takes `template:{id}`); click order section →
  picture/text, Esc steps up; Nex scroll bars, none in the player; Touchpoint first. Grid cards can now be typed on. Section floating
  bar not re-added. Editor, render, player tests, fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen.
- **2026-12-05:** menus under the floating bar's ⋯ and at the pointer share `ui::Menu` with `at` (root level); DIY mini bar uses icons;
  DIY has the right panel (shape, picture, video, logo, icon, table, several, animation, touchpoint), toolbar keeps text and page
  settings, Rotate added for pictures; template header shows the badge before "Saved". Editor and render tests, fmt, clippy pass;
  both web apps built. Not checked on screen.
- **2026-12-05:** at the user's request, DIY object settings moved from the right panel to the row right of Edit | Preview; the right
  panel shows only for touchpoints. Interactive unchanged. Editor tests, fmt, clippy pass; editor built. Not checked on screen.
- **2026-12-05:** UX redesign started on `shrutha` (see "UX redesign"): new home page, committed and
  pushed there. No data or schema change.
- **2026-12-07:** DIY hidden at the user's request (`pickers::SHOW_DIY`): no toggle on Templates, no Type filter, no type step
  in the wizard. Saved DIY frames still show and open; no data change. 31 editor tests, fmt, clippy (native, wasm) pass;
  editor built. Not checked on screen.
- **2026-12-07:** Back button on the Brands page; a type card on the home page now opens that type's own page
  (`/frames/templates/{type}`, `home::TypePage`) instead of a popup. 31 editor tests, fmt, clippy (native, wasm) pass; editor
  built. Not checked on screen.
- **2026-12-07:** home type cards share the frame cards' columns and height (`--home-card-height`). Template preview is now the
  live player (`/play/draft`, chosen brand and size via sessionStorage); Previous/Next move through the main view and sections.
  Editor and render tests, fmt, clippy (native, wasm) pass; both web apps built. Not checked on screen.
- **2026-12-07:** template cards have no hover buttons; clicking a card opens the preview (which has "Use template"). 31 editor
  tests, fmt, clippy (native, wasm) pass; editor built. Not checked on screen.
- **2026-12-07:** bigger home page cards (`theme.css`: column 19rem, picture 13rem, height 26.5rem). CSS only; editor built.
  Not checked on screen.
- **2026-12-07:** home cards are only as tall as their content (no fixed height, no stretching to the row). CSS only; editor
  built. Not checked on screen.
- **2026-12-07:** Back buttons (Brands and type pages) styled like "+ New"; "Brands" title beside Back. 31 editor tests, fmt,
  clippy (native, wasm) pass; editor built. Not checked on screen.
- **2026-12-07:** Brands button on the home page styled like "+ New"; the icon before "Frames" in the breadcrumb removed. 31
  editor tests, fmt, clippy (native, wasm) pass; editor built. Not checked on screen.
- **2026-12-07:** Interactive editor rework, stage A of A-D (rules now in CLAUDE.md): no Edit | Preview (Preview button in header),
  no Style or Numbering; labels are typed text (old ones converted on load); Section colours and logos in the Brand panel; "+ Add"
  alone at top-left. Core, render, editor tests, fmt, clippy pass; both apps built. API tests not run (no local database).
  Not checked on screen. Next: B (all text on canvas), C (toolbar, floating bar), D (right panel); wait for the user's test.
- **2026-12-07:** stage B: every text is typed on the canvas, with limits and a counter. Not typed there: case study wheel
  cards (use the open case), an open folder's large title (use its tab), filter names. Core, editor, render tests, fmt, clippy
  pass; both web apps built. API tests not run. Not checked on screen. Next: C after the user's test.
- **2026-12-07:** fixed: headings could not be typed on the canvas (timelines: the card area lay over them; showcases, case
  studies, feedback: never made typeable, though stage B said so). Empty subtitles show a placeholder. Render tests, fmt,
  clippy pass; both web apps built. Not checked on screen.
- **2026-12-07:** stage C: toolbar by selection (text, shape, line, picture, card, attachment, touchpoint) using brand fonts
  and colours; one floating bar (Lock, Duplicate, Delete, menu); duplicates removed from the right panel; wall speed moved to
  Settings. New serde-default fields (TextStyle, line, lock). Core, editor, render tests, fmt, clippy pass; both apps built.
  API tests not run. Not checked on screen. Next: D after the user's test.
- **2026-12-07:** stage D: right panel only for an attachment, a touchpoint, a section screen and the feedback QR; double-click
  opens a card's section; filters and picture focus on the card toolbar; welcome loop pictures and welcome screen logo and
  background moved to Settings. Case study cards got their toolbar and floating bar. Editor, render, core tests, fmt, clippy
  pass; editor built. API tests not run. Not checked on screen. Stages A-D are all done.
- **2026-12-07:** Slides-style Interactive editor redesign requested. Read code only; sent a staged plan, conversion plan and
  questions. No code or data changed. Waiting for the user's "go".
- **2026-12-07:** cleanup: left rail only Sections; Brand… and Settings… in the header menu open in the right panel; right panel
  closes on ×, Esc, empty canvas. "+ Add" has no Video (needs a model change). Editor tests, fmt, clippy pass; editor built.
  Not checked on screen.
- **2026-12-07:** new editor stage 1 of 10 ("go" given): deck model and converter for timelines and showcases
  (`frames-core/src/deck.rs`), view only at `/play/slides/{slug}`; nothing saved, no migration. CLAUDE.md has "New editor".
  Core, render, editor, media_refs tests, fmt, clippy pass; player built. Not seen on screen. Next: stage 2 (player).
- **2026-12-07:** new editor stage 2: slide player at `/play/slides/{slug}` (real timeline, showcase and picture views; links,
  Back, welcome loop, idle return, touch and remote; L shows the slide list). No auto-play; old player unchanged. Fixed stage 1:
  showcase cards lost borrowed pictures. Core, render tests, fmt, clippy pass; player built. Not seen on screen. Next: stage 3.
- **2026-12-07:** new editor stage 3 at `/slides/{slug}` (nothing links to it): header, menu bar, slide list, canvas, zoom,
  preview; new, duplicate, delete, drag, welcome loop, undo. Works on a trial copy in the browser (localStorage), so no database
  write or migration until stage 10. Core, render, editor tests, fmt, clippy pass; both apps built. Not seen on screen. Next: stage 4.
- **2026-12-07:** new editor stage 4 (`/slides/{slug}`): select, move, resize with guides, type in place, toolbar, insert,
  clipboard, group, lock, arrange, align, right-click, shortcuts. Heading, subtitle, logo and welcome slides are now ordinary
  elements. Core, render, editor tests, fmt, clippy pass; both apps built. Not seen on screen. Next: stage 5 (links).
- **2026-12-07:** new editor stage 5: links (toolbar, Insert, right-click, Ctrl+K; to a slide, Previous, Next, Back, remove).
  "Create a linked slide?" moved to stage 6 with adding cards. Core, editor tests, fmt, clippy pass; editor built. Not seen on screen.
- **2026-12-07:** from the user's screenshot: fixed the sideways right-click menu; new editor controls and typing box use the app's
  and brand's styles; removed the "L" slide list from the player. Render, editor tests, fmt, clippy pass; both apps built.
- **2026-12-07:** new editor links and layout fixes: lines, groups and cards (not Strips/Folders, which open in place) can
  link; no link badge, a "Goes to" tooltip instead; text and button boxes fit their words (`editor/slides/measure.rs`); full
  window. Core, render, editor tests, fmt, clippy (wasm) pass; both web apps built. Not seen on screen.
- **2026-12-07:** new editor stage 6, cards in timelines and showcases (`frames-core/src/deck_cards.rs`, `editor/slides/cards.rs`):
  select, type in place, picture, marker, filters, "+" and drag, duplicate, delete, "Create a linked slide?", open Strips and
  Folders, wheel to move along a track. Core, render, editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
  Next: stage 7 (media slider, maps, touchpoints, media library panel). A new linked slide has no pictures until then.
- **2026-12-07:** new editor stage 7, media slider (`frames-core/src/deck_slider.rs`, `editor/slides/slider.rs`): Insert →
  Media slider; right panel for items (reorder, title, description, voice-over, maps), touchpoints on pictures, media library
  with search. The map editor is still the old window, not in the panel. No data or schema change. Core, render, editor tests,
  fmt, clippy (wasm) pass; both apps built. Not seen on screen. Next: stage 8 (case studies, feedback wall, guest list).
- **2026-12-07:** new editor stage 8: case study wheel, feedback wall and guest list convert, play and are edited in
  `/slides/{slug}` (their heading is the block's own; case studies open on the canvas). Touchpoints on cases are left out
  (kept in the original). No data or schema change. Core, render, editor tests, fmt, clippy (wasm) pass; both apps built.
  Not seen on screen. Next: stage 9 (Brand and Settings panels, table, icon, QR, video).
- **2026-12-07:** new editor: touchpoints on any picture, video or map (slide or media slider), placed with a crosshair;
  Insert → Map; tapping one pauses its video. Core, render, editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-07:** new editor: a draggable scroll bar under the canvas for cards that run past the slide's side.
  Render, editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-07:** new editor: button colour, shape and text size; the button fills its box; typing boxes copy the drawn
  look (slide text, buttons, card text). Core, render, editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-07:** new editor touchpoints: counters back inside the panel; label and "Show label" first in the panel; types as
  picture buttons; size slider (16-96 px, new `Touch.across`); the real marker is shown and follows the pointer. Core, render,
  editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-07:** new editor stages 9 and 10: Insert table and icon (no QR, the user's choice), slide transitions, Brand and
  Settings panels, Frame menu, Push to screen. Interactive frames now open in it (`NEW_EDITOR`; Auto-play frames stay in the
  old one) and save slides as `content.deck` beside the old content; no migration. Not done: Layout, gallery thumbnails of
  slides, Maps chip, removing the old editor. Core, render, editor, media_refs tests, fmt, clippy pass; both apps built.
  Other API tests could not run (no local database). Not seen on screen; restart needed.
- **2026-12-07:** filters on timelines and showcases hidden for now (`frames_core::SHOW_FILTERS`): no chips on screens, no
  filter settings in the new editor; saved filters kept. Old editor settings unchanged. Tests, fmt, clippy pass; both apps built.
- **2026-12-07:** from the user's screenshot: wrapped text that does not fit its box is set smaller (was cut off); the slide
  player highlights a button only when a remote or keyboard is used. Core, render, editor tests, fmt, clippy pass; both apps built.
- **2026-12-07:** welcome loop (idle screen) hidden for now (`frames_core::SHOW_WELCOME_LOOP`): not played, welcome slides and
  settings hidden in both editors, saved ones kept; bigger preview close button. Tests, fmt, clippy pass; both apps built.
- **2026-12-07:** Enter in "Use template" creates the frame; slides have the logo bottom left and Back bottom right (saved slides move
  too unless arranged by hand, `settle` in `frames-core/src/deck.rs`); "Any screen" choice in the wizard (1920 x 1080). Core, render,
  editor tests, fmt, clippy (wasm) pass; both web apps built. Not seen on screen.
- **2026-12-07:** new editor: Insert -> Icon and "Change icon" open a box showing every icon; shortcuts are off while a dialog is
  open. Editor tests, fmt, clippy (wasm) pass; editor built. Not seen on screen. Case study editing: asked what to change.
- **2026-12-07:** wizard: Back top left, Next top right (stays while scrolling). Timeline markers: "Change icon" (or a click on the
  selected card's marker) opens the box of drawn icons, with Label and Picture choices. Editor tests, fmt, clippy (wasm) pass; editor
  built. Not seen on screen.
- **2026-12-07:** new editor: clicking a case study opens a right panel (list of cases, add/duplicate/delete, pictures and videos, all
  words); words and pictures left the toolbar (CLAUDE.md panel rule updated). Wizard layouts: Welcome screens first. Editor tests,
  fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** server start failed with `PoolTimedOut`. Checked from here: the Neon address resolves and every IP answers on
  5432. Login not tested (Docker off, no `psql`). Cause not found; asked the user to retry. No code or data changed.
- **2026-12-08:** home pages have a left menu (Create, Dashboard, Templates, Your frames, Settings) and a Dashboard at `/frames`;
  pages at `/frames/templates`, `/frames/yours`, `/frames/settings` (Brands); + New, Brands button, Back on Brands and the sidebar
  collapse button removed. Wizard takes `?template=`. 30 editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** the new-frame wizard (`/new`) fills the window: no left menu or breadcrumb, no width limit. Editor tests, fmt,
  clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** corrected: the wizard keeps the left menu and breadcrumb; only its width limit is gone. Editor tests, fmt,
  clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** Templates page: a heading per type with its templates in one sideways-scrolling row (replaces the five type
  cards; a card opens the preview). Type pages remain but nothing links to them. 30 editor tests, fmt, clippy (native, wasm)
  pass; editor built. Not seen on screen.
- **2026-12-08:** Templates page: no sideways scroll; each type shows one line with a "Show all N" drop-down. 30 editor tests, fmt,
  clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** Templates page: "Show all N" replaced by a down arrow beside the type heading. 30 editor tests, fmt, clippy
  (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** template cards (Templates page, wizard template step) have an eye at top right that opens the preview; in the
  wizard a click on the picture now chooses the template. 30 editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** Dashboard template cards have the eye too; its preview's "Use template" opens the wizard with that template.
  30 editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** wizard template step: the card's eye and a click on the large preview open `/play/preview?size=WxH` in a new
  window (chosen size and brand; title "<name> · Preview"; nothing saved); the wizard's preview popup is removed. Editor and
  player tests, fmt, clippy (native, wasm) pass; both web apps built. Not seen on screen.
- **2026-12-08:** template preview opens in a new window from every template card (Dashboard, Templates, wizard); the preview
  popup and "Use template" dialog are removed; a click on a Templates card opens the wizard with that template. 30 editor tests,
  fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** template preview opens in a new browser tab, not a window. 30 editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** template preview tab has a "Use template" button at top right (opens the wizard in that tab with the template, brand
  and size). 30 editor tests, fmt, clippy (native, wasm) pass; both web apps built. Not seen on screen.
- **2026-12-08:** brand logo at bottom left on every screen of templates and frames (was top right; welcome screens too, except the
  "Together" design, where it stays paired with the client logo). Render tests, fmt, clippy pass; both web apps built. Not seen on screen.
- **2026-12-08:** Dashboard "Recent frames" shows one line only (as many as fit). Editor tests, fmt, clippy pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor: the frame name in the header can be typed over; "Frame" in the menu bar opens one right panel (brand and
  logos, settings, duplicate/template/delete) instead of a menu; logos drag from it onto the slide. Editor tests, fmt, clippy
  (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor: the Frame panel stays open when a logo is dragged or clicked onto the slide. Editor tests, fmt,
  clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor: logo tiles in the Frame panel use the brand background (was white, hiding light logos). Editor
  tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor Frame panel: "Page colour" and "Highlight colour" swatches (brand colours only; saved with the frame,
  reset by changing brand or updating its look). Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor Frame panel: "Highlight colour" and "Section colours" removed (the user plans colour choices on text and
  section shapes instead; saved values kept). Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor Frame panel: "Screen size" is now "Screen orientation" (Landscape or Portrait of the frame's own size).
  Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor Frame panel spacing (rules between parts, labels above full-width boxes, no second "Brand" label).
  Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor Frame panel headings in three sizes: "Frame" (24), Brand / Settings / This frame (18), and the labels
  inside them (12, muted). Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide editor type sizes made consistent: panel titles 18, panel headings 15, everything else 14 (Frame title is back to
  18, like other panels). CSS only; editor built. Not seen on screen.
- **2026-12-08:** slide editor: a selected text's font, size, colour, bold, italic, align, spacing and Link are in the right panel, not
  the toolbar. Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-08:** slide text can take any brand colour (the user's choice; hard-to-read ones only say so on hover). "Auto", buttons and
  step cards still keep 4.5:1. Core, render, editor tests, fmt, clippy (native, wasm) pass; both web apps built. Not seen on screen.
- **2026-12-08:** slide editor text colour: no "Auto" button; the colour in use is marked (and shown first if it is not a brand colour).
  Editor tests, fmt, clippy (native, wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** slide editor: drag on empty space draws a selection box (Shift adds; smart blocks are not boxed; shift-click and
  grouping already existed). Right-click on a selection: "Link…" (groups several first), "Make this a section" (new slide after the last
  section, built like the other sections, title from the first text, Back button, one undo step), "Open linked slide" and "Remove link"
  when it already links. Ungrouping a linked group removes the link. Core, editor tests, fmt, clippy (native, wasm) pass; editor
  build run. Not seen on screen.
- **2026-12-09:** wizard Layout step: "Smart blocks" heading over the layouts, and a new "Start from scratch" heading with "Design it
  yourself" (one empty slide, no Template or Extras step). New `Deck::blank`; `POST /api/frames` takes `blank` (saved as `content.deck`,
  main type stored as timeline). No migration. Core, editor tests, fmt, clippy (native, wasm) pass; API tests not run (no local
  database). Not seen on screen; the server must be restarted (the old one ignores `blank`).
- **2026-12-09:** a new frame with no name is called "Untitled", then "Untitled 2", "Untitled 3" (lowest number free; server side in `routes/frames.rs` `create`, all frame types). Api clippy, fmt pass; tests not run (no local database). Not seen on screen; restart needed.
- **2026-12-09:** wizard "Extras" step removed (and its upload code). Editor clippy (wasm), fmt checked; editor not rebuilt. Not seen on screen.
- **2026-12-09:** new editor: "Insert" opens a right panel (tiles by group: Text, Media, Shapes, Brand, More) instead of a dropdown; same width as Frame, only one of the two open; stays open after inserting; Picture/Video show the media library and Icon the icon list inside it, with a back arrow. "Link" removed from Insert (toolbar, right-click, Ctrl+K stay). No "Attachments" label was found in the new editor. CLAUDE.md panel list has Insert. Editor tests, fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** Insert panel stays open until its × (own `insert` state, not cleared by selection or empty-canvas click); a selected text, slider or touchpoint shows its own panel over it, and Insert returns when it is deselected. Frame and Insert still replace each other. Editor tests, fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** new editor: the typing box is see-through (no fill), so what is behind the text shows while typing. CSS only; editor built. Not seen on screen.
- **2026-12-09:** new editor: while typing in a text box, the words drawn under it are hidden (they showed through the see-through box as doubled text). Editor tests, fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** rich text, stage 1 of 3 (backup `backups/before-rich-text.dump`, taken from Neon `frames` before any change; no migration, no data change). Model in `frames-core/src/richtext.rs`: paragraphs, runs, list styles, `TextStyle.px/underline/list`, `Align::Justify`, `SlideKind::Text.rich/fixed`, `ButtonLook.text`, block `role_styles`, card `runs` (all serde defaults; old frames load and draw as before, tested). Renderer reads them (text boxes, buttons, card text via `text_css`, lists); toolbar on the whole box: size (px, - / + / list), colour, B I U + Ctrl keys, alignment, bullets/numbered, Link; new text boxes keep their width and grow. S/M/L at 1080: plain 24/30/38, heading 48/60/75, body 28/35/43, button 22/28/35 px. Stage 2 (styling selected characters, rich typing) and stage 3 (card text controls) not started; card runs are not drawn yet. Tests (core, render, editor, api), fmt, clippy pass; both web apps built. Not seen on screen; restart needed.
- **2026-12-09:** new editor: no toolbar; the right panel is always shown and holds every control for the selection (Slide when nothing is selected), with "Link" at the bottom (Ctrl+K and right-click "Link…" open it there, no popup). Text panel: Font, Size, Colour, B I U, Alignment, Lists, Spacing. "See-through" is a Transparency slider with a number; "Auto" colour is gone (saved Auto shapes, buttons and icons are settled to the accent they drew, `settle_inks`; test added). Right-click menus ordered with dividers (link/section, arrange, clipboard); only Bring to front / Send to back; "Make this a section" also shows on linked elements. Insert panel head no longer cut. Layout row left out on request. Editor, core tests, fmt, clippy pass; editor built. Not seen on screen.
- **2026-12-09:** new editor: "Auto" kept only for text colour (greyed when under 4.5:1; text that a background change makes unreadable returns to Auto in the same undo step, `reset_unreadable_text`); font choice lists the brand's two fonts by name, saved Auto fonts settle to Heading/Body by role. Pictures got Corners (Square default, Rounded, Brand; `SlideElement.corners`, serde default; rounded pictures show whole, not rotated ones). Slide panel is now background and transition only; the smart block's controls moved into the card/block panel. Duplicate slide already copied everything (one action for menu, right-click, shortcut); test added. Core, render, editor tests, fmt, clippy pass; both web apps built. Not seen on screen.
- **2026-12-09:** rich text, stage 2 of 3 (no migration, no data change): text boxes are typed on a contenteditable surface (`slides/rich.rs`) that is edited as paragraphs (`frames-core/src/richedit.rs`: styles on selected characters, Enter/Tab/Backspace in lists, plain paste, own undo steps per word or pause) and drawn by the same markup code as the slide (`paragraphs_html`). The Text panel's size, colour, B I U, alignment and lists act on the selected characters while typing (mixed shows blank) and on the whole box otherwise; Ctrl+B/I/U too. Numbered lists go 1. a. i. by level, bullets • ◦ ▪. Colours under 4.5:1 are disabled with "Hard to read on this background". Buttons still type in the plain box (a button has no per-character styles in the model); card text is stage 3. Core, render, editor tests, fmt, clippy pass; editor built. Not seen on screen.
- **2026-12-09:** text colour: the 4.5:1 rule is for Auto only. Every brand colour is clickable (a hover note says "Hard to read on this background"); the rule that put a picked colour back to Auto after a background change is gone (`reset_unreadable_text`, `can_read` removed). CLAUDE.md readability lines updated. Core, editor tests, fmt, clippy pass; editor built. Not seen on screen.
- **2026-12-09:** buttons are gone as items (backup `backups/before-buttons-to-groups.dump`, Neon `frames`, nothing changed in it; no migration): an old button converts on load to a Rect shape + centred text box in one group, link on both (`frames-core/src/buttons.rs`). Mapping: pill/rounded → filled shape with Corners 999/16 and Auto words; outline → new `no_fill` shape with a border and pill corners; text-only → one text box with the link. Text keeps the old size (28 px steps → px), bold (on unless set), italic, underline, body font. Shape panel got "No fill" (first swatch) and a "Pill" corner; the Button panel is removed; a selected group shows "N selected" + Link (one link, set on all members); double-click picks a member; groups have grips that scale members, words keep size and stay centred. Built-in templates convert the same way. Tests: old button vs shape + words drawing, group link, group resize. Core, render, editor tests, fmt, clippy pass; both apps built. Not seen on screen.
- **2026-12-09:** slide editor: the "Edit" menu is removed from the menu bar (its actions stay on shortcuts and right-click). Clippy passes; editor built. Not seen on screen.
- **2026-12-09:** slide editor: an item inserted from the Insert panel opens its own panel at once (Insert comes back when that panel is closed); right-panel controls laid out with the label above each control, wrapping rows and even spacing (CSS and small markup changes). Clippy passes; editor built. Not seen on screen.
- **2026-12-09:** new editor panels: Rotation (0-359°) and Corner radius (px; pictures when Rounded, rectangles) each have a slider and a small typed number; the Rotate button is gone; Transparency uses the same compact control. Pictures can be turned to any angle (shown whole inside their box; touchpoints follow only quarter turns). Core, render, editor tests, fmt, clippy (native, wasm) pass; both web apps built. Not seen on screen.
- **2026-12-09:** new editor: typing surface now sits exactly over the drawn text (`measure::placed` + `text_css`: same rect, padding, wrapping, decoration; card box no longer widened to a minimum, which moved and rewrapped card text). Counter sits below the box's bottom-right (above near the slide bottom, cards). Touchpoint panel spacing (CSS `sd-touch-panel`). Editor tests (pure style/position test), fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** new editor: lines and shapes have Rotation (0-359°, turns the drawn shape; its selection box stays upright); rectangles have a "Sides" number (3-12; 4 or fewer than 3 is the plain rectangle; polygons ignore corners, border and "No fill"). New `SlideElement.sides` (serde default, skipped at 0; no migration); `polygon_points` in `frames-core`. Core, render, editor tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-09:** new editor: a picture turned to a slanted angle is drawn small enough to stay whole inside its box (`fit_scale`, `--fit`; was clipped at the corners). Render tests, fmt, clippy (wasm) pass; both apps built. Not seen on screen.
- **2026-12-09:** new editor panels: the touchpoint CSS was already in the built page (checked in a fresh browser on a temporary database, dropped; I could not reproduce the old look). Titles were cut because a long panel scrolls and the title scrolled away: every right panel's title is now sticky (`.sd-panel` in `slides.css`, one rule). Touchpoint "Type" buttons are equal, 3 per row, chosen one outlined. CSS only; editor built; screenshots checked.
- **2026-12-09:** new editor menu bar: an open menu's backdrop swallowed clicks on the other menu names (now above it; hover switches menus; Frame/Insert hover closes the open one); Slide menu has "Background" and "Transition…" that open the Slide panel's sections (no second copy); no Edit menu line in CLAUDE.md. Paste: greyed state was fixed at build time (now live), Ctrl+V pastes a step (~20 px) further each time (`Slide::paste_by`), right-click on empty slide offers Paste at the click, new card ids on pasted blocks (a block is skipped if the slide has one). Core, editor tests, fmt, clippy pass; editor built. Not checked in a browser.
- **2026-12-09:** Paste cause not reproduced (no browser check asked): only the stale greyed state was found by reading the code.
- **2026-12-09:** Insert panel: the Rectangle tile is now called Polygon (label only). Editor built.
- **2026-12-09:** new editor typing, wrapping, dragging (checked in a browser on a temporary database, dropped). Invisible typing: the typing surface took the height of the drawn words, which is 0 for an empty box (a bar along the top edge); it now sits in a wrapper (words + counter) that grows with the text and fills the box (`measure::place_css`, `rich.rs`). "Type here" hides on the first character; the counter sits below the box (below the card for card text); card text boxes grow with their words and sit exactly on the drawn text (padding-box fix). Long words break (`overflow-wrap:anywhere` on `.dk-words`, so player and thumbnails too).
- **2026-12-09:** dragging and resizing move the drawn item itself live (`canvas::apply_live`), one undo step; move cursor on a selected item, resize arrows on handles, I-beam in text. Not done: a card's neighbours do not reflow while its text is typed (they are overlapped until Escape). Core, render, editor tests, fmt, clippy pass; editor and player built.
- **2026-12-09:** Insert in the menu bar now opens its panel even with something selected (it lets go of the selection first). Clippy (wasm) passes; editor built.
- **2026-12-09:** new editor: picture, video and map share one panel order (Replace / Edit map, Rotation, Corner radius, Transparency, Add touchpoint, then Link on a slide); media slider items have the same, then Title, Description, Remove (no Link, "Rotate ↻" gone); panel titles Picture / Video / Map. New `SliderItem.radius` and `.transparency` (serde defaults, skipped at 0; no migration, no data change); an old slider item's turn (already in degrees) is now its Rotation, unchanged. Corners now follow rotated pictures, videos and maps (`Turned`, `MapTurned`, `SlideVideo`). Core, render, editor tests, fmt, clippy (native, wasm) pass; both web apps built. Not seen on screen.
- **2026-12-09:** new editor: "Slide" in the menu bar opens the Slide panel (no dropdown); New slide, Duplicate slide, Delete slide are buttons under "This slide" there, above Background and Transition. Editor tests, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** media slider panel: new order (thumbnails and adds, Title, Description, Add touchpoint, Rotation, Transparency, Corner radius, Replace, Remove), compact slider rows like the Picture panel, no sideways scroll, title always "Media slider". Editor tests, fmt, clippy (wasm) pass; editor built. Not seen on screen.
- **2026-12-09:** rich text, stage 3 of 3 (new editor; no migration, no data change): card text of every smart block is typed on the stage 2 surface (`rich.rs`, `Rich.field`) and the Text panel opens for it (`words::card_controls`, shows the template's size/bold from the drawn words). Card text selected, not typing: a change sets the kind of text on every card (`SmartBlock::set_role_style`, `role_styles`); characters selected while typing: per-card runs (`Card.runs`, `Deck::set_card_rich`), drawn in editor, player and thumbnails (`edit::field_words`, `FrameLook.runs`; ignored once the words change another way). Typed words go into the deck live (one undo step at the end) so neighbouring cards and the card's other text make room. A picked colour on card text is used even if hard to read. No old card style controls existed to remove. Core (4 new), render (1 new), editor tests, fmt, clippy (native, wasm) pass; render's native clippy warning (approx constant in a test) fixed; both web apps built. `cargo test` doc-tests ICE in rustc's archive writer (`--lib` passes). Not seen on screen; restart needed.
- **2026-12-09:** new editor: menu bar is Frame, Slide, Section, Insert, Arrange. "Section" opens a Sections panel (`slides/sections.rs`): this slide's sections in reading order (`Deck::sections_on`: items or groups linked to another slide; not Previous/Next/Back, not block cards), click outlines their items (`State.lit`), Open, double-click renames the section slide (`Deck::rename_slide`; the title is the slide's name, no data change). "Make this a section" asks for a title first (`make_section_titled`, prefilled from the first text, never empty). CLAUDE.md updated.
- **2026-12-09:** core test covers titled creation, empty title, reading order, Previous/Next not listed, renaming; editor tests, fmt, clippy (native core, wasm editor) pass; editor built. Not seen on screen.
- **2026-12-09:** typing in a text box, card text or block heading shows only the selection outline (the typing surface's own outline and focus ring removed; CSS only). Editor tests, fmt, clippy pass; editor built.
- **2026-12-09:** Sections panel lists a smart block's linked cards (grouped under the block's name, card order, then "Other sections"; click outlines the card, Open goes to its slide); card picture has Rotation, Corner radius, Transparency (new `Card.radius`/`.transparency`, serde defaults, no migration; "Rotate ↻" removed); a timeline card's outline fits its words and marker (`measure::take`). A card's title and its slide's name are two values (a card title edit renames the slide; renaming in the list renames the slide only). Not seen on screen.
- **2026-12-09:** tests added in frames-core (card order, new card adds a row); CLAUDE.md says every card with a linked slide is a section.
- **2026-12-09:** sections are named groups (new `SlideElement.section`, serde default, no migration; nothing is converted: linked groups and old buttons stay plain linked groups). "Make this a section" names a group (no slide, no link); Link has "New slide" (named for the section, after the last section slide, one undo step); "Ungroup section" in right-click, the Section panel and Sections rows removes name, group and link; a section's name and its slide's name are separate (cards' rows still rename the slide). Sections panel lists named sections and block cards only.
- **2026-12-09:** "N selected" and the new Section panel (Name, actions, Link) share the right-click actions (`selection_actions`). Core tests: make-section without link, Link → New slide, ungroup, linked button group not listed. CLAUDE.md updated. Not seen on screen.
- **2026-12-09:** checks: core 102, editor 34 tests, fmt, clippy (core, wasm editor) pass; editor built.

# Progress log

Read this first in a new chat. Update it at the end of every step: change "Where we are" and add a
dated entry under "History". Keep it short and factual.

## Where we are (2026-12-03)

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

Seen, not changed: Cards style and showcase cards have unreadable text on White Tusker (Surface is
slate); "Drag to explore" hint is black on slate; portrait tab cards keep the old arrangement; two
`_sqlx_test_…` databases are left in the Postgres container.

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
- No git repo for now.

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

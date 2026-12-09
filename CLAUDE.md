# Frames (Rust)

At the start of every chat, read [PROGRESS.md](PROGRESS.md): it says where the work stands, what is
approved but not yet done, and the decisions that still apply.

Keep it current: after each step (and before ending a session), update "Where we are" and add a dated
line under "History". Record only what was actually done and checked.

Build and run instructions are in [README.md](README.md).

## Git rules for the UX redesign (these override everything else)

- All redesign work goes on the branch `shrutha`.
- The redesign on `shrutha` must **never** reach `master`: no merge, rebase, cherry-pick or pull request.
  `master` is production and stays as it is.
- Never commit or push to `master`.
- Before any `git commit` or `git push`, check the current branch (`git branch --show-current`) and
  stop if it is `master`.
- Commit and push only `shrutha`. Do not open a pull request from it.

## How we work on Frames

Frames is the Rust rebuild of the Nex Frames feature: interactive experiences (timelines, showcases)
and, later, DIY (canvas) content for displays. Read PROGRESS.md for current state and the
architecture doc for the design.

### Roles

| Who | Does | Doesn't |
| --- | --- | --- |
| Shrutha (owner) | Decides scope and priorities, approves data changes, tests in the browser on the dev database, runs the server | Write code |
| Claude (planning chat) | Turns feedback into specs and prompts, reviews screenshots and reports | Touch the repo |
| You (coding agent) | Implement, run automated checks, report | Make product decisions beyond small defaults, change the owner's data without approval |

### Working style

- Small or clear tasks: start straight away. No plan step unless the prompt asks for one, or the task
  changes the data model, migrations or the overall layout.
- Decide small things yourself. Pick a sensible default, keep going, and list every default in your
  report.
- Stop only for real blockers: something that would break existing work, delete or change the owner's
  data, or needs information you don't have. Otherwise skip that item, say why, and continue.
- Time-boxes are firm. At the limit, stop at a clean point. Never leave anything half-done in a broken
  state: finish it, revert it, or put it behind a setting that's off.
- Do only what was asked. Note other problems you notice in the report instead of fixing them unasked.

### Testing: match the effort to the change

| Change | Examples | Checks |
| --- | --- | --- |
| Small | Visual tweak, wording, one screen, a bug fix | `cargo test` for affected crates, `cargo fmt --check`, `cargo clippy`. No browser check. The owner checks in the browser. |
| Medium | A new feature within one area | Small checks + browser check of the changed screens only, on a temporary database |
| Large | Data model, migrations, editor layout, anything across several areas | Plan first. Medium checks + smoke test + screenshots of the changed screens |

- Once the automated check suite exists, use it: the affected area after each change, the full suite
  only before a review.
- Never run a full manual audit unless asked.
- Screenshots: only for medium and large changes, or when asked.

### Data rules

- The dev database belongs to the owner. Never change, delete or "clean up" its records unless the
  prompt explicitly approves those specific records.
- Before any approved data change or new migration on the dev database: back it up to `backups/` and
  say where.
- Never edit an applied migration; add a new one.
- Tests, browser checks and scripts run on temporary databases only, never the dev `DATABASE_URL`.
  Remove temporary databases and servers when done.
- Seeds must be idempotent and must not bring back things the owner deleted.

### Product rules (don't break these)

- On screen the canvas frame type is called "DIY" (code says `Design`), and the items of a timeline or
  showcase are called "sections".
- Brand comes from the database. Never hard-code brand colours, fonts or logos in rendering.
  Exception: the Frames app's own UI theme matches Nex (dark, lime accent) and lives only in the
  theme file.
- Auto text colour is always readable (at least 4.5:1). A colour the user picks is their choice: allowed, with a hover note if it's hard to read.
- Never crop pictures. Show them whole; fill leftover space with the surface colour (or a blurred copy
  on full-screen slides). One exception: in the showcase "Strips" style pictures fill their strip,
  and each section has a focus choice (Left / Centre / Right).
- Item colours default to "Single colour": one fill for all items, brand accent only for emphasis.
  Never generate hues outside the brand.
- The player never shows edit UI. Keep the test for it.
- Built-in templates live in code (`frames-core`), never as database rows. Every template carries a
  brand.
- New content fields get serde defaults, so old content always loads.
- Media goes through `MediaStore` and is referenced by `MediaId`. Images for screens must be formats
  TVs can show (JPEG/PNG, not AVIF).
- Fonts and icons are bundled locally (Lucide icons as SVG); nothing loads from the web at runtime.
- No new UI framework; Leptos components and the theme file.

### UX rules

- Plain words on screen. No "app", "module", "NEEDS_INPUT", or technical notes in labels.
- Every setting has one home. Don't add the same control in two places.
- **Old editor, until stage 10** (the rules down to the end of this list):
- Interactive editor: it is always in edit mode; the header has ⋯, "Preview" and "Push to screen".
  A style comes with its template. "+ Add" sits at the top-left of the canvas area.
  - Top toolbar = how the selected thing looks, limited to the brand.
  - Floating bar above the selection = actions.
  - Right panel = only content that can't be seen or edited on the canvas.
  - No control is in two of these places.
- Nothing covers the selected item: toolbars and popovers sit beside it.
- Choices are preselected to the sensible default (default brand, default theme, Single colour).
- Follow the Canva-style editor layout: header, left icon rail with panels, contextual toolbar,
  right panel only when needed, screen tabs under the canvas. (The DIY editor keeps Edit | Preview.)

### New editor (Interactive, from stage 1; replaces the old editor rules at stage 10)

- A frame is a deck of slides. A section is a named group of items on a slide; linking it is optional, via Link (which can create a new slide). Smart-block cards are also sections. Sections are listed in the Sections panel. Smart blocks
  (timeline, showcase, case-study wheel, feedback wall, guest list, media slider) are elements.
- No button item: a button is a shape + text box grouped, with a link on the group.
- Any element can link to a slide, "Previous slide", "Next slide" or "Back" (where you came from).
- Strips, Folders and the case-study wheel open in place; open the card on the canvas to edit it.
- No style switching: each style is its own template. "+" between cards adds one; drag to reorder.
- Heading and subtitle are anchored to a top corner, the logo to the bottom left; blocks arrange themselves; warn when
  free-placed elements may need fixing after a size change.
- Header: back, name, undo, redo, save status, ⋯, Preview, Push to screen. Menu bar: Frame, Slide, Section, Insert, Arrange (no Edit menu: edit actions are in right-click and shortcuts; undo/redo in the header) ("Frame" opens
  the frame panel at the right: brand, settings, frame actions). No toolbar: the right panel (see below). Left: slide list only.
  No floating bar: actions are in menus, right-click and shortcuts.
- No toolbar. The right panel is always shown and holds every control for the current selection (nothing selected = Slide). Link sits at the bottom of each panel that can link.
- Right panel shows: Slide (nothing selected), Text, Shape/Line, Picture/Video/Map, Button, Table, Icon, smart block or card, media slider, touchpoint, case study, "N selected" (Link only), and Frame, Sections, Insert and the media library, which replace the selection's panel. While Insert is open, inserting does not switch panels; clicking an item on the slide does.
- Right-click menus: link/section actions first, then arrange, then Cut, Copy, Paste, Duplicate, Delete last. Arrange keeps only Bring to front and Send to back.
- Actions for a multi-selection or section appear in both right-click and the panel (same actions, same order).
- Filter names and colours and wall speed: the block's panel. No highlight or section colour choice in
  the Frame panel (colours for text and section shapes will be picked on them later).
- Touchpoints sit on pictures, videos and maps (on a slide or in a media slider), never on text,
  shapes, lines, cards or the slide. A map can be on a slide or in a media slider.
- Feedback and guest cards have no linked slides. "Layout" is the template's slide arrangement.
- Auto-play comes later: keep the old one working; do not port it.
- Converted frames keep their original content until the user signs off stage 10. Back up the
  database before any migration.

### Reporting

End every task with:

1. Status table: item · done / not done · one-line note.
2. Defaults you chose.
3. Anything the owner must do: restart, approve, supply information.
4. Restart needed? If yes, exactly: Ctrl+C in the server terminal, then:

   ```powershell
   cd J:\Shrutha\Github\frames-rust
   docker compose up -d db
   cargo run -p frames-api
   ```

   Then open http://127.0.0.1:3000/frames and press Ctrl+F5.
5. Problems noticed but not fixed (one line each).

Keep it short. Update PROGRESS.md at the end of every task.

## Scope and testing discipline

Follow strictly. Where it differs from the sections above, this wins.

- Touch only what the task needs. No refactors, no clean-ups, no "while I'm here" changes, no new features beyond the request.
- Read narrowly: search for the exact function or file with grep/rg; read only the lines you need. Don't re-read files you've already read in this task. Don't explore the repo.
- Edit, don't rewrite: change the lines needed instead of rewriting whole files.
- Checks only once, at the end of the task: `cargo test -p <changed crates>`, then `cargo fmt --check` and `cargo clippy -p <changed crates>`. Not after every step. Not the whole workspace unless several crates changed.
- No browser checks, no smoke tests, no screenshots, no temporary databases unless I explicitly ask. I test on screen myself.
- If a check fails, fix only that failure and rerun only that check.
- Don't build both web apps unless the change touches them; build only the one that changed.
- Reports: 10 lines max: what's done, what isn't, restart yes/no with the commands, anything I must do. No tables of defaults unless a default changes behaviour I'd notice.
- PROGRESS.md: append 3–5 lines per task; don't rewrite it.
- If a task looks bigger than about 1 hour, stop and tell me the size before starting.

@PROGRESS.md

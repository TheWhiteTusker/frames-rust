# Drava · "Six TVs, one tablet": Design template source

Extracted from `drava___Six_TVs_One_Tablet.pptx` for import as a **Design template**.

- Company: **White Tusker** · Brand: **Drava** · Size: **1920 × 1080** · 10 pages.
- `content.json`: one entry per page: `background` colour, speaker `notes`, and `elements` in top-to-bottom drawing order.
  - Coordinates `x, y, w, h` and font `size` are in **px at 1920×1080** (already converted from PowerPoint).
  - `type: "shape"`: `shape` (RECTANGLE, ROUNDED_RECTANGLE…), `fill`, `line {color,width}`, optional `paragraphs` → a text box (with fill = a shape with text).
  - `type: "image"`: `src` points into `assets/` (logo, icons, arrows, the large drava mark).
  - `type: "table"` (page 3 only): `col_widths`, `row_heights`, `cells[]` with `fill` and `paragraphs`.
  - Text runs: `text, size, bold, italic, color`; paragraphs have `align`.
- `previews/page-NN.png`: how each page should look (rendered from the original).
- Source font is **Arial** everywhere → use **Arimo** (same letter widths, so nothing reflows).
- Colours used: background #393B3D, cards #4A4D51, dark #16181A / #2A2C2E, text #FFFFFF / #E1E1E6 / #C3C3CB, accent #92FF5F.

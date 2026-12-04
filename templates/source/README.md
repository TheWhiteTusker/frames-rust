# Three products (Nex, Grid, Mosaic): Design template source

Extracted from `drava_grid_and_nex.pptx` for import as a **Design template**.
Company: **White Tusker** · Brand: **Drava** · 1920 × 1080 · 27 pages · fonts in source: Archivo, Inter

## content.json
- `slides[]`: `page`, `background`, `notes` (ignore), `elements[]` in drawing order (first = back).
- All positions (`x, y, w, h`), sizes, font sizes, letter spacing and line heights are **px at 1920×1080**.
- Fills: `{kind:"solid", color, alpha}` · `{kind:"gradient", angle (deg), stops:[{pos 0..1, color, alpha}]}` · `{kind:"image", src}`. `alpha` 0..1 is transparency.
- `type:"shape"`: `shape` (rect, roundRect, ellipse, line…), `fill`, `line {color, alpha, width}`, `corner_radius` (px, roundRect), optional text: `paragraphs`, `text_anchor` (top/middle/bottom), `padding` [l,t,r,b].
- `type:"line"`: connector with `flipH/flipV`, `arrow_start/arrow_end`.
- `type:"image"`: `src` in `assets/`.
- `type:"table"`: `col_widths`, `row_heights`, `cells[] {row, col, fill, paragraphs}`.
- Paragraph: `align`, optional `line_height_px` or `line_height` (multiple), `bullet`; runs: `text, size, bold, italic, font, color, alpha, letter_spacing`.

## previews/
`page-NN.jpg`: how each page must look. Compare against these.

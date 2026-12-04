# Bundled fonts

Served from this app, never from a web font service. These are the only fonts a brand can choose
(`BUNDLED_FONTS` in `frames-core`). All are under the SIL Open Font License 1.1, taken from the
Fontsource packages (v5.3.0), Latin and Latin Extended only.

| Font | Styles |
| --- | --- |
| Archivo | variable weight, width; normal and italic |
| Arimo | variable weight; normal and italic |
| Inter | variable weight; normal and italic |
| Roboto | variable weight; normal and italic |
| Open Sans | variable weight; normal and italic |
| Montserrat | variable weight; normal and italic |
| DM Sans | variable weight; normal and italic |
| Playfair Display | variable weight; normal and italic |
| Poppins | regular, bold; normal and italic |
| Lato | regular, bold; normal and italic |

"Archivo Expanded" is Archivo held at 125% width. The app's own look uses Inter and Archivo.
The `@font-face` rules are in `crates/frames-render/src/fonts.rs`.

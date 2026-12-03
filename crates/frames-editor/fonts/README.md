# Bundled fonts

Served from this app, never from a web font service, so the editor looks the same offline.

| File | Font | Use | Licence |
| --- | --- | --- | --- |
| `inter-var.woff2` | Inter (variable, weight axis, latin) | `--font-ui` | SIL Open Font License 1.1 |
| `archivo-var.woff2` | Archivo (variable, weight and width axes, latin) | `--font-display`, used at `font-stretch: 125%` for the expanded look | SIL Open Font License 1.1 |

Both come from the `@fontsource-variable` packages (v5.1.0). Only the latin subset is included; add
the other subsets from the same packages if the UI needs more scripts.

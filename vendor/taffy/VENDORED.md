# Vendored Taffy

Taffy v0.17.0 merged with the table layout branch (DioxusLabs/taffy#1380 at 8184dccb), plus the
fixes from DioxusLabs/taffy#1464 (`max-width` of an auto-width table), #1463 and #1465
(`min-height` and `max-height` of a cell). Our own changes, in block layout: the min-content
contribution of a replaced box with a width and a percentage `max-width`, that of a table with a
width, quirky margins (`quirky_margins`, `ignores_quirky_margins`), and the last baseline (flex and
grid containers export their only one as both). In the
table layout, column widths are rounded down to 1/64 of a pixel, as in Chrome, and the last column
gets the rest. Only `src`, `Cargo.toml`, the readme and the licence.

Replace it with a released Taffy once these have landed.

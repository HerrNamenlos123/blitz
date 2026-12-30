# Vendored Glifo

Glifo 0.6.0 as published on crates.io, with one change of our own: `HINTING_OPTIONS` in
`src/glyph.rs` hints like FreeType's `FT_LOAD_TARGET_LIGHT` (the automatic hinter, vertically only),
which browsers use on Linux, instead of with the font's own instructions. Only `src`, `Cargo.toml`,
the readme and the licences.

`vello_cpu` depends on it, so it takes effect through `[patch.crates-io]`, which Cargo reads from the
final workspace only: an app outside this repository needs the same patch in its own `Cargo.toml`.

# Vendored Fontique

Fontique 0.14.0 as published on crates.io, with one change of our own: the patterns that generic
families and script fallbacks are looked up with in `src/backend/fontconfig.rs` go through
`FcDefaultSubstitute`, as fontconfig asks for. Without it the fonts of a generic family come in
another order than in browsers and every other application, and symbols are taken from other fonts.
Only `src`, `Cargo.toml`, the readme and the licences.

Several crates depend on it, so it takes effect through `[patch.crates-io]`, which Cargo reads from
the final workspace only: an app outside this repository needs the same patch in its own
`Cargo.toml`.

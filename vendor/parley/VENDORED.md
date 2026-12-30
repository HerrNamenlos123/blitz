# Vendored Parley

Parley 0.14.0 as published on crates.io, with these changes of our own. Only `src`, `Cargo.toml`, the
readme and the licences.

- The line height calculation quirk of HTML's quirks modes (`Layout::set_line_height_quirk`).
- Emoji take the generic emoji family before the families of the text.
- Space beside spans, for the margin, border and padding of inline elements
  (`Layout::set_span_edges`), tab stops (`Layout::set_tab_sizes`), and whole-pixel advances for
  characters from a fallback font (`Layout::round_fallback_advances`): `src/layout/span_edges.rs`.
  Tabs are drawn with the space glyph, whose id and advance come from `skrifa`, a new dependency.
- `GlyphRun::content_range` leaves out span edges and white space that collapses at a line's end.
- `AlignmentBaseline::MiddleOnBaseline`, for `align=middle` on images.
- A font with a hyphen (U+2010) also covers the non-breaking hyphen (U+2011), as the shaper draws it.
- `Layout::set_fit_tolerance`: how much wider than the available width a line can be without wrapping.
- On Linux and FreeBSD, font sizes are cut off to 1/64 of a pixel, as FreeType does it, so that text
  is as wide as in browsers.
- `Run::script`.

A crate that uses Parley together with `blitz-dom` has to take it from here too, or its types differ.

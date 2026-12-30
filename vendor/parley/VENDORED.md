# Vendored Parley

Parley 0.14.0 as published on crates.io, with two changes of our own: the line height calculation
quirk of HTML's quirks modes (`Layout::set_line_height_quirk`), and emoji take the generic emoji
family before the families of the text. Only `src`, `Cargo.toml`, the readme and the licences.

A crate that uses Parley together with `blitz-dom` has to take it from here too, or its types differ.

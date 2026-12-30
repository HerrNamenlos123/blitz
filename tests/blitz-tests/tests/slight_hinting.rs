//! Glyphs are hinted slightly, as browsers do on Linux: a letter is as many pixel rows high as in
//! Chromium. The font's own instructions round some sizes the other way.

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_paint::paint_scene;
use blitz_test_harness::{Harness, HarnessOptions};

const SIZE: u32 = 40;

/// The number of pixel rows an "E" covers at `font_size`.
fn letter_rows(font_size: u32) -> usize {
    let html = format!(
        r#"<!DOCTYPE html><body style="margin:0;background:#fff"><div style="font:{font_size}px/40px Liberation Sans">E</div>"#
    );
    let options = HarnessOptions {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    };
    let mut harness = Harness::from_html_with(&html, options);
    let rgba = render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| paint_scene(scene, &mut harness.base_mut(), 1.0, SIZE, SIZE, 0, 0),
        SIZE,
        SIZE,
    );
    rgba.chunks((SIZE * 4) as usize)
        .filter(|row| row.chunks(4).any(|pixel| pixel[0] < 128))
        .count()
}

#[test]
fn letters_are_as_high_as_in_chrome() {
    let sizes = [10, 11, 12, 13, 14, 15, 16, 18, 20, 24];
    let rows = sizes.map(letter_rows);
    if rows[0] == 0 {
        eprintln!("skipping: Liberation Sans is not installed");
        return;
    }
    assert_eq!(rows, [8, 8, 9, 9, 10, 10, 12, 13, 14, 17]);
}

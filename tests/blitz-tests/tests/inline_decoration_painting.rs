//! Where inline backgrounds and borders, underlines, list bullets and `bordercolor` are drawn. The
//! expected pixel rows and columns are Chromium's.

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_paint::paint_scene;
use blitz_test_harness::{Harness, HarnessOptions};

const SIZE: u32 = 40;

fn pixels(html: &str) -> Vec<[u8; 3]> {
    let options = HarnessOptions {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    };
    let html = format!(r#"<!DOCTYPE html><body style="margin:0;background:#fff">{html}"#);
    let mut harness = Harness::from_html_with(&html, options);
    render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| paint_scene(scene, &mut harness.base_mut(), 1.0, SIZE, SIZE, 0, 0),
        SIZE,
        SIZE,
    )
    .chunks(4)
    .map(|p| [p[0], p[1], p[2]])
    .collect()
}

/// The first and last row and the first and last column with a dark pixel.
fn dark_area(html: &str) -> Option<[u32; 4]> {
    let dark: Vec<_> = pixels(html)
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] < 128)
        .map(|(i, _)| (i as u32 / SIZE, i as u32 % SIZE))
        .collect();
    let rows = || dark.iter().map(|(row, _)| *row);
    let columns = || dark.iter().map(|(_, column)| *column);
    Some([
        rows().min()?,
        rows().max()?,
        columns().min()?,
        columns().max()?,
    ])
}

fn has_liberation_sans() -> bool {
    let harness = Harness::from_html("<body style='font:100px Liberation Sans'><b id=p>x</b>");
    let width = harness.base().node_client_rects(harness.node("#p"))[0].width;
    let installed = (width - 55.6).abs() < 0.1;
    if !installed {
        eprintln!("skipping: Liberation Sans is not installed");
    }
    installed
}

const FONT: &str = "font:16px/40px Liberation Sans";

#[test]
fn an_inline_background_and_border_cover_the_padding() {
    if !has_liberation_sans() {
        return;
    }
    for style in [
        "background:#000;padding:2px 5px",
        "border:solid #000;border-width:2px 0;padding:0 5px",
    ] {
        let html = format!("<div style='{FONT}'>&nbsp;<span style='{style}'>&nbsp;</span></div>");
        assert_eq!(dark_area(&html), Some([9, 29, 4, 18]), "{style}");
    }
}

#[test]
fn an_underline_is_as_far_below_the_text_as_in_chrome() {
    if !has_liberation_sans() {
        return;
    }
    for (size, expected) in [(16, 26..=26), (24, 30..=31), (30, 32..=34)] {
        let text = pixels(&format!(
            "<div style='font:{size}px/40px Liberation Sans'><u>nnnn</u></div>"
        ));
        let underlined = (0..SIZE as usize)
            .filter(|row| text[row * 40..row * 40 + 26].iter().all(|p| p[0] < 128));
        assert!(underlined.eq(expected), "at {size}px");
    }
}

#[test]
fn bullets_have_the_place_and_size_of_chrome() {
    if !has_liberation_sans() {
        return;
    }
    for shape in ["disc", "square"] {
        let html = format!(
            "<ul style='margin:0;padding:0 0 0 20px;{FONT};list-style:{shape}'><li>&nbsp;</ul>"
        );
        assert_eq!(dark_area(&html), Some([18, 22, 4, 8]), "{shape}");
    }
}

#[test]
fn bordercolor_makes_a_table_border_solid() {
    let table = pixels(
        "<table border=4 bordercolor=red cellspacing=0 cellpadding=0 width=40 height=40><tr><td></table>",
    );
    for row in [0, 3, 36, 39] {
        assert_eq!(table[row * 40 + 20], [255, 0, 0], "row {row}");
    }
}

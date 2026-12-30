//! The `align` attribute: a float or a vertical alignment on images, a text alignment elsewhere, in
//! any case. The expected positions are Chromium's for Liberation Sans.

use blitz_test_harness::{Harness, Rect};

fn page(body: &str) -> Harness {
    Harness::from_html(&format!(
        r#"<!DOCTYPE html><body style="margin:0;font:14px/20px Liberation Sans">{body}"#
    ))
}

fn left_top(harness: &Harness, selector: &str) -> (f32, f32) {
    let Rect { x, y, .. } = harness.layout_rect(selector);
    (x, y)
}

/// The place of the picture, the top of the text beside it and the height of both.
fn beside_image(align: &str, style: &str) -> ((f32, f32), f64, f32) {
    let harness = page(&format!(
        "<div id=d><b id=t>Text</b> <img id=i align='{align}' style='{style}' width=30 height=60></div>"
    ));
    let text = harness.base().node_client_rects(harness.node("#t"))[0];
    (
        left_top(&harness, "#i"),
        text.y,
        harness.layout_rect("#d").height,
    )
}

#[test]
fn align_floats_an_image() {
    for (align, x) in [("left", 0.0), ("RIGHT", 570.0)] {
        let harness = page(&format!(
            "Text <img id=i align='{align}' width=30 height=60>"
        ));
        let width = harness.layout_rect("body").width;
        assert_eq!(
            left_top(&harness, "#i"),
            (if x > 0.0 { width - 30.0 } else { x }, 0.0)
        );
    }
    assert_eq!(beside_image("left", "").2, 20.0);
}

#[test]
fn align_places_an_image_vertically() {
    for (align, text_top, height) in [
        ("top", 2.0, 60.0),
        ("middle", 17.0, 60.0),
        ("Center", 17.0, 60.0),
        ("absmiddle", 20.7, 60.0),
        ("AbsCenter", 20.7, 60.0),
        ("bottom", 47.0, 65.0),
        ("absbottom", 42.0, 60.0),
        ("texttop", 2.0, 62.0),
    ] {
        let (_, top, line) = beside_image(align, "");
        assert!(
            (top - text_top).abs() <= 1.0,
            "{align}: text at {top}, expected {text_top}"
        );
        assert!(
            (line - height).abs() <= 1.0,
            "{align}: {line} high, expected {height}"
        );
    }
    // A style sheet wins over the attribute.
    assert!((beside_image("middle", "vertical-align:top").1 - 2.0).abs() <= 1.0);
}

#[test]
fn align_on_blocks_and_cells_ignores_case_and_knows_middle() {
    for (align, x) in [
        ("CENTER", 75.0),
        ("middle", 75.0),
        ("Right", 150.0),
        ("left", 0.0),
    ] {
        let harness = page(&format!(
            "<div align={align} style='width:200px'><div id=i style='width:50px;height:5px'></div></div><table cellpadding=0 cellspacing=0 width=200><tr><td align={align}><div id=j style='width:50px;height:5px'></div></table>"
        ));
        assert_eq!(left_top(&harness, "#i").0, x, "{align} on a div");
        assert_eq!(left_top(&harness, "#j").0, x, "{align} on a cell");
    }
}

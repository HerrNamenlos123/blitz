//! A bevelled border without a colour of its own is shaded from a fixed light grey, as in Chrome.

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_paint::paint_scene;
use blitz_test_harness::{Harness, HarnessOptions};

/// The colours of the top and the bottom edge of a box at the top of the page.
fn edges(html: &str) -> [[u8; 3]; 2] {
    let (w, h) = (40u32, 20u32);
    let mut harness = Harness::from_html_with(
        &format!(r#"<!DOCTYPE html><body style="margin:0;background:#fff">{html}"#),
        HarnessOptions {
            width: w,
            height: h,
            ..Default::default()
        },
    );
    let rgba = render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| paint_scene(scene, &mut harness.base_mut(), 1.0, w, h, 0, 0),
        w,
        h,
    );
    [0, h - 1].map(|y| {
        let i = ((y * w + w / 2) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    })
}

#[test]
fn bevelled_border_without_a_color_is_light_grey() {
    const DARK: [u8; 3] = [154; 3];
    const LIGHT: [u8; 3] = [238; 3];
    let div = |style: &str| {
        edges(&format!(
            r#"<div style="box-sizing:border-box;height:20px;{style}"></div>"#
        ))
    };
    assert_eq!(div("border:4px inset"), [DARK, LIGHT]);
    assert_eq!(div("border:4px outset"), [LIGHT, DARK]);
    assert_eq!(div("border:4px groove"), [DARK, LIGHT]);
    assert_eq!(div("border:4px ridge"), [LIGHT, DARK]);
    assert_eq!(div("border:4px inset;color:red"), [DARK, LIGHT]);
    assert_eq!(edges(r#"<hr style="margin:0;height:18px">"#), [DARK, LIGHT]);
    // A colour of its own is kept, and so is the text colour of a flat border.
    assert_eq!(div("border:4px inset red")[1], [255, 0, 0]);
    assert_eq!(div("border:4px solid;color:red"), [[255, 0, 0]; 2]);
}

#[test]
fn bevel_shades_depend_on_the_colour_and_the_element() {
    let table = |color: &str| {
        edges(&format!(
            r#"<table border=4 cellspacing=0 cellpadding=0 width=40 height=20 style="color:{color}"><tr><td></table>"#
        ))
    };
    // A table shades its text colour, and lightens both sides of one close to black.
    let [top, bottom] = table("#000");
    assert!(top[0] > bottom[0] && bottom[0] > 0, "{top:?} {bottom:?}");
    let [top, bottom] = table("#00f");
    assert!(
        top[2] == 255 && bottom[2] < 255 && bottom[0] == 0,
        "{top:?} {bottom:?}"
    );
}

//! A block inside an inline element splits it. What comes before and after the block is on lines of
//! its own, and the sides of the element are there, not around the block. The expected positions are
//! Chromium's for Liberation Sans; the tests are skipped where that font is missing.

use blitz_dom::qual_name;
use blitz_test_harness::Harness;

type Rect = (f64, f64, f64, f64);

/// Asserts the `(x, y, width, height)` of each line fragment of the elements named by selector.
fn assert_rects(html: &str, expected: &[(&str, &[Rect])]) {
    let page = |body: &str| {
        Harness::from_html(&format!(
            r#"<!DOCTYPE html><body style="margin:0;font:14px/20px Liberation Sans">{body}"#
        ))
    };
    let probe = page("<b id=p>x</b>");
    let width = probe.base().node_client_rects(probe.node("#p"))[0].width;
    if (width - 7.8).abs() > 0.1 {
        eprintln!("skipping: Liberation Sans is not installed");
        return;
    }
    let harness = page(html);
    for (selector, expected) in expected {
        let rects = harness.base().node_client_rects(harness.node(selector));
        let rects: Vec<Rect> = rects
            .iter()
            .map(|r| (r.x, r.y, r.width, r.height))
            .collect();
        let near = |a: &Rect, b: &Rect| {
            (a.0 - b.0).abs() < 0.1
                && (a.1 - b.1).abs() <= 0.5
                && (a.2 - b.2).abs() < 0.1
                && (a.3 - b.3).abs() <= 0.5
        };
        assert!(
            rects.len() == expected.len() && rects.iter().zip(*expected).all(|(a, b)| near(a, b)),
            "{selector} in {html}: {rects:?}, expected {expected:?}"
        );
    }
}

#[test]
fn the_sides_of_an_inline_element_go_on_the_lines_before_and_after_its_blocks() {
    assert_rects(
        "<div id=o><a id=a style='padding:4px'><p id=p style='margin:0 0 10px'>x</p>y</a></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 70.0)]),
            ("#p", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='padding:4px'><div id=p>x</div></a></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 60.0)]),
            ("#p", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='padding:0 4px 0 0'><div id=p>x</div><b id=y>y</b></a></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 40.0)]),
            ("#p", &[(0.0, 0.0, 800.0, 20.0)]),
            ("#y", &[(0.0, 22.0, 7.8, 16.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='padding:0 6px'><b id=y>y</b><div id=p>x</div></a></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 60.0)]),
            ("#y", &[(6.0, 2.0, 7.8, 16.0)]),
            ("#p", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='padding:0 4px'><i id=i style='padding:0 5px'><div id=p>x</div></i></a></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 60.0)]),
            ("#p", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o style='width:200px'><a id=a style='border:3px solid red;padding:2px'>y<div id=p>x</div>z</a></div>",
        &[
            ("#o", &[(0.0, 0.0, 200.0, 60.0)]),
            ("#p", &[(0.0, 20.0, 200.0, 20.0)]),
        ],
    );
}

#[test]
fn an_inline_element_without_space_at_the_sides_has_no_lines_of_its_own() {
    assert_rects(
        "<div id=o><a id=a><div id=p style='margin:10px 0'>x</div></a></div>",
        &[
            ("#o", &[(0.0, 10.0, 800.0, 20.0)]),
            ("#p", &[(0.0, 10.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='padding:9px 0'><div id=p style='margin:10px 0'>x</div></a></div>",
        &[
            ("#o", &[(0.0, 10.0, 800.0, 20.0)]),
            ("#p", &[(0.0, 10.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<div id=o><a id=a style='margin:15px 0'><div id=p>x</div></a><div id=q>q</div></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 40.0)]),
            ("#p", &[(0.0, 0.0, 800.0, 20.0)]),
            ("#q", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn sizes_do_not_apply_to_an_inline_element_with_blocks() {
    assert_rects(
        "<div id=o><a id=a style='width:100px;height:90px;max-width:50px;overflow:hidden'><div id=p>x</div></a><div id=q>q</div></div>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 40.0)]),
            ("#p", &[(0.0, 0.0, 800.0, 20.0)]),
            ("#q", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn a_list_item_without_content_is_as_high_as_its_marker() {
    assert_rects(
        "<ul id=o style='margin:0'><li id=a></li><li id=b>x</li><li id=c><p id=p style='margin:7px 0'>q</p></li><li id=e> <!-- --> </li></ul><ul id=f style='list-style:none;margin:0'><li id=g></li></ul><ul style='list-style-position:inside;margin:0'><li id=h></li></ul>",
        &[
            ("#o", &[(0.0, 0.0, 800.0, 94.0)]),
            ("#a", &[(40.0, 0.0, 760.0, 20.0)]),
            ("#b", &[(40.0, 20.0, 760.0, 20.0)]),
            ("#c", &[(40.0, 47.0, 760.0, 20.0)]),
            ("#p", &[(40.0, 47.0, 760.0, 20.0)]),
            ("#e", &[(40.0, 74.0, 760.0, 20.0)]),
            ("#f", &[(0.0, 94.0, 800.0, 0.0)]),
            ("#g", &[(40.0, 94.0, 760.0, 0.0)]),
            ("#h", &[(40.0, 94.0, 760.0, 20.0)]),
        ],
    );
}

#[test]
fn a_changed_padding_or_block_changes_the_lines() {
    let mut harness = Harness::from_html(
        "<!DOCTYPE html><body style='margin:0;font:14px/20px Liberation Sans'>\
         <div id=o><a id=a><div id=p>x</div></a></div>",
    );
    let height = |harness: &Harness| harness.layout_rect("#o").height;
    assert_eq!(height(&harness), 20.0);
    let (a, p) = (harness.node("#a"), harness.node("#p"));
    for (node, style, expected) in [
        (a, "padding:0 4px", 60.0),
        (a, "padding:0 0 0 4px", 40.0),
        (p, "display:inline", 20.0),
        (p, "", 40.0),
        (a, "", 20.0),
    ] {
        (harness.base_mut().mutate()).set_attribute(node, qual_name!("style"), style);
        harness.pump();
        assert_eq!(height(&harness), expected, "{style}");
    }
}

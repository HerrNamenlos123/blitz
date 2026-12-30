//! Positions in tables with `border-collapse: collapse`. The expected positions are Chromium's for
//! Liberation Sans; the tests are skipped where that font is missing.

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::qual_name;
use blitz_paint::paint_scene;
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
fn cells_get_half_of_the_widest_border_at_each_edge() {
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a style='border-top:20px solid red'></table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 0.0, 20.0)]),
            ("#r", &[(0.0, 10.0, 0.0, 10.0)]),
            ("#a", &[(0.0, 10.0, 0.0, 10.0)]),
            ("#q", &[(0.0, 20.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a style='border:2px solid'>a<td id=b style='border:10px solid red'>b<tr id=s><td id=c>c<td id=d style='border-left:6px solid'>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 37.59, 60.0)]),
            ("#r", &[(1.0, 5.0, 31.59, 30.0)]),
            ("#a", &[(1.0, 5.0, 13.8, 30.0)]),
            ("#b", &[(14.8, 5.0, 17.8, 30.0)]),
            ("#s", &[(1.0, 35.0, 31.59, 25.0)]),
            ("#c", &[(1.0, 35.0, 13.8, 25.0)]),
            ("#d", &[(14.8, 35.0, 17.8, 25.0)]),
            ("#q", &[(0.0, 60.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style>td{border:1px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a>a<td id=b>b<tr id=s><td id=c>c<td id=d>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 18.59, 43.0)]),
            ("#r", &[(0.5, 0.5, 17.59, 21.0)]),
            ("#a", &[(0.5, 0.5, 8.8, 21.0)]),
            ("#b", &[(9.3, 0.5, 8.8, 21.0)]),
            ("#s", &[(0.5, 21.5, 17.59, 21.0)]),
            ("#c", &[(0.5, 21.5, 8.8, 21.0)]),
            ("#d", &[(9.3, 21.5, 8.8, 21.0)]),
            ("#q", &[(0.0, 43.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style>td{border:3px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a>a<td id=b>b<tr id=s><td id=c>c<td id=d>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 24.59, 49.0)]),
            ("#r", &[(1.5, 1.5, 21.59, 23.0)]),
            ("#a", &[(1.5, 1.5, 10.8, 23.0)]),
            ("#b", &[(12.3, 1.5, 10.8, 23.0)]),
            ("#s", &[(1.5, 24.5, 21.59, 23.0)]),
            ("#c", &[(1.5, 24.5, 10.8, 23.0)]),
            ("#d", &[(12.3, 24.5, 10.8, 23.0)]),
            ("#q", &[(0.0, 49.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style>tr{border-bottom:1px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t width=200><tr id=r><td id=a>a<td id=b>b<tr id=s><td id=c>c<td id=d>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 200.0, 42.0)]),
            ("#r", &[(0.0, 0.0, 200.0, 20.5)]),
            ("#a", &[(0.0, 0.0, 100.0, 20.5)]),
            ("#b", &[(100.0, 0.0, 100.0, 20.5)]),
            ("#s", &[(0.0, 20.5, 200.0, 21.0)]),
            ("#c", &[(0.0, 20.5, 100.0, 21.0)]),
            ("#d", &[(100.0, 20.5, 100.0, 21.0)]),
            ("#q", &[(0.0, 42.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a>a<td id=b>b<tr id=s><td id=c style='border-left:12px solid'>c<td id=d style='border-right:8px solid'>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 34.8, 40.0)]),
            ("#r", &[(6.0, 0.0, 24.8, 20.0)]),
            ("#a", &[(6.0, 0.0, 13.0, 20.0)]),
            ("#b", &[(19.0, 0.0, 11.8, 20.0)]),
            ("#s", &[(6.0, 20.0, 24.8, 20.0)]),
            ("#c", &[(6.0, 20.0, 13.0, 20.0)]),
            ("#d", &[(19.0, 20.0, 11.8, 20.0)]),
            ("#q", &[(0.0, 40.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a style='border-top:2px solid'></table><table id=u width=100%><tr><td id=b style='min-width:100%;border-top:20px solid transparent'></table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 0.0, 2.0)]),
            ("#r", &[(0.0, 1.0, 0.0, 1.0)]),
            ("#a", &[(0.0, 1.0, 0.0, 1.0)]),
            ("#u", &[(0.0, 2.0, 800.0, 20.0)]),
            ("#b", &[(0.0, 12.0, 800.0, 10.0)]),
            ("#q", &[(0.0, 22.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn a_table_with_collapsed_borders_has_no_padding_and_no_spacing() {
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t style='border:5px solid blue;padding:9px'><tr id=r><td id=a>a<td id=b>b</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 25.59, 30.0)]),
            ("#r", &[(2.5, 2.5, 20.59, 25.0)]),
            ("#a", &[(2.5, 2.5, 10.3, 25.0)]),
            ("#b", &[(12.8, 2.5, 10.3, 25.0)]),
            ("#q", &[(0.0, 30.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t border=1 cellpadding=5 cellspacing=9><tr id=r><td id=a>a<td id=b>b</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 18.59, 22.0)]),
            ("#r", &[(0.5, 0.5, 17.59, 21.0)]),
            ("#a", &[(0.5, 0.5, 8.8, 21.0)]),
            ("#b", &[(9.3, 0.5, 8.8, 21.0)]),
            ("#q", &[(0.0, 22.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style>td{border:1px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t cellspacing=20 style='margin:5px'><tr id=r><td id=a>a</table><div id=q>q</div>",
        &[
            ("#t", &[(5.0, 5.0, 9.8, 22.0)]),
            ("#r", &[(5.5, 5.5, 8.8, 21.0)]),
            ("#a", &[(5.5, 5.5, 8.8, 21.0)]),
            ("#q", &[(0.0, 32.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn borders_of_rows_columns_and_groups_collapse_too() {
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t><colgroup style='border:6px solid'><col style='border-left:2px solid'><col></colgroup><tbody id=g style='border:4px solid'><tr id=r><td id=a>a<td id=b>b</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 27.59, 32.0)]),
            ("#g", &[(3.0, 3.0, 21.59, 26.0)]),
            ("#r", &[(3.0, 3.0, 21.59, 26.0)]),
            ("#a", &[(3.0, 3.0, 10.8, 26.0)]),
            ("#b", &[(13.8, 3.0, 10.8, 26.0)]),
            ("#q", &[(0.0, 32.0, 800.0, 20.0)]),
        ],
    );
    assert_rects(
        "<style> table{border-collapse:collapse} td{padding:0}</style><table id=t width=100%><tr id=r style='border:1px solid #ccc'><td id=a style='padding:6px'>a<td id=b>b<tr id=s style='border-top:3px solid'><td id=c>c<td id=d>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 800.0, 56.0)]),
            ("#r", &[(0.5, 0.5, 799.0, 34.0)]),
            ("#a", &[(0.5, 0.5, 567.16, 34.0)]),
            ("#b", &[(567.66, 0.5, 231.84, 34.0)]),
            ("#s", &[(0.5, 34.5, 799.0, 21.5)]),
            ("#c", &[(0.5, 34.5, 567.16, 21.5)]),
            ("#d", &[(567.66, 34.5, 231.84, 21.5)]),
            ("#q", &[(0.0, 56.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn a_hidden_border_wins() {
    assert_rects(
        "<style>td{border:4px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a style='border-right:hidden'>a<td id=b>b</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 23.59, 28.0)]),
            ("#r", &[(2.0, 2.0, 19.59, 24.0)]),
            ("#a", &[(2.0, 2.0, 9.8, 24.0)]),
            ("#b", &[(11.8, 2.0, 9.8, 24.0)]),
            ("#q", &[(0.0, 28.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn collapsed_borders_of_spanning_cells() {
    assert_rects(
        "<style>td{border:1px solid} table{border-collapse:collapse} td{padding:0}</style><table id=t width=300><tr id=r><td id=a colspan=2 style='border-bottom:7px solid'>a<td id=b rowspan=2 style='border:4px solid'>b<tr id=s><td id=c>c<td id=d>d</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 300.0, 52.0)]),
            ("#r", &[(0.5, 2.0, 297.5, 24.0)]),
            ("#a", &[(0.5, 2.0, 180.86, 24.0)]),
            ("#b", &[(181.36, 2.0, 116.64, 48.0)]),
            ("#s", &[(0.5, 26.0, 297.5, 24.0)]),
            ("#c", &[(0.5, 26.0, 79.08, 24.0)]),
            ("#d", &[(79.58, 26.0, 101.78, 24.0)]),
            ("#q", &[(0.0, 52.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn collapsed_borders_and_the_width_of_cells() {
    assert_rects(
        "<style>td{border:4px solid;padding:3px} table{border-collapse:collapse} td{padding:0}</style><table id=t><tr id=r><td id=a style='width:50px'>a<td id=b width=60>b<td id=c style='width:50px;box-sizing:border-box;height:40px'>c</table><div id=q>q</div>",
        &[
            ("#t", &[(0.0, 0.0, 172.0, 44.0)]),
            ("#r", &[(2.0, 2.0, 168.0, 40.0)]),
            ("#a", &[(2.0, 2.0, 54.0, 40.0)]),
            ("#b", &[(56.0, 2.0, 64.0, 40.0)]),
            ("#c", &[(120.0, 2.0, 50.0, 40.0)]),
            ("#q", &[(0.0, 44.0, 800.0, 20.0)]),
        ],
    );
}

#[test]
fn the_wider_border_goes_through_where_collapsed_borders_meet() {
    let mut harness = Harness::from_html(
        "<!DOCTYPE html><body style='margin:0;background:#fff'><table style='border-collapse:collapse'><tr>\
         <td style='width:20px;height:20px;border:4px solid #f00;padding:0'></td>\
         <td style='width:20px;border:4px solid #f00;border-left:10px solid #00f;padding:0'></td></tr></table>",
    );
    let (width, height) = (62, 30);
    let rgba = render_to_buffer::<VelloCpuImageRenderer, _>(
        |scene| paint_scene(scene, &mut harness.base_mut(), 1.0, width, height, 0, 0),
        width,
        height,
    );
    let row = |y: u32| -> String {
        (0..width)
            .map(|x| {
                let i = ((y * width + x) * 4) as usize;
                match rgba[i..i + 3] {
                    [255, 0, 0] => 'r',
                    [0, 0, 255] => 'b',
                    [255, 255, 255] => '.',
                    _ => '?',
                }
            })
            .collect()
    };
    let through = format!("{}{}{}....", "r".repeat(24), "b".repeat(10), "r".repeat(24));
    let between = format!("rrrr{0}{1}{0}rrrr....", ".".repeat(20), "b".repeat(10));
    for y in 0..height {
        let expected = match y {
            0..4 | 24..28 => &through,
            4..24 => &between,
            _ => &".".repeat(62),
        };
        assert_eq!(&row(y), expected, "row {y}");
    }
}

#[test]
fn a_changed_border_of_one_cell_changes_the_table() {
    let mut harness = Harness::from_html(
        "<!DOCTYPE html><body style='margin:0'><table id=t style='border-collapse:collapse'><tr>\
         <td style='padding:0;height:10px'><td id=c style='padding:0;height:10px'></table>",
    );
    let height = |harness: &Harness| harness.layout_rect("#t").height;
    assert_eq!(height(&harness), 10.0);
    let cell = harness.node("#c");
    for (border, expected) in [("border:6px solid", 22.0), ("", 10.0)] {
        let style = format!("padding:0;height:10px;{border}");
        (harness.base_mut().mutate()).set_attribute(cell, qual_name!("style"), &style);
        harness.pump();
        assert_eq!(height(&harness), expected, "{border}");
    }
}

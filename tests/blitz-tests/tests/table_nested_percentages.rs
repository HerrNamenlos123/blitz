//! The content width of a table with percentage columns. The expected positions are Chromium's for
//! Liberation Sans; the tests are skipped where that font is missing.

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
fn percentage_columns_do_not_widen_a_table_in_a_cell_without_a_width() {
    assert_rects(
        "<table id=o><tr><td><table id=i><tr><td>a<td width=50%>bb<td>ccc</table></table>",
        &[
            ("#o", &[(0.0, 0.0, 64.38, 32.0)]),
            ("#i", &[(3.0, 3.0, 58.38, 26.0)]),
        ],
    );
    assert_rects(
        "<table id=o width=400><tr><td><table id=i width='100%'><tr><td>a<td width=50%>bb<td>ccc</table><td>z</table>",
        &[
            ("#o", &[(0.0, 0.0, 400.0, 32.0)]),
            ("#i", &[(3.0, 3.0, 340.88, 26.0)]),
        ],
    );
    assert_rects(
        "<table id=o width=400><tr><td style='display:block'><table id=i width='100%'><tr><td>a<td width=50%>bb<td>ccc</table></table>",
        &[
            ("#o", &[(0.0, 0.0, 400.0, 32.0)]),
            ("#i", &[(3.0, 3.0, 394.0, 26.0)]),
        ],
    );
    assert_rects(
        "<table id=o style='width:400px'><tr><td><table><tr><td><table id=i><tr><td>a<td width=50%>bb<td>ccc</table></table></table>",
        &[
            ("#o", &[(0.0, 0.0, 400.0, 38.0)]),
            ("#i", &[(6.0, 6.0, 58.38, 26.0)]),
        ],
    );
}

#[test]
fn percentage_columns_widen_a_table_elsewhere() {
    assert_rects(
        "<table id=o width=400><tr><td><table id=i><tr><td>a<td width=50%>bb<td>ccc</table><td>z</table>",
        &[
            ("#o", &[(0.0, 0.0, 400.0, 32.0)]),
            ("#i", &[(3.0, 3.0, 73.59, 26.0)]),
        ],
    );
    assert_rects(
        "<table id=o><tr><td width=300><table id=i><tr><td>a<td width=50%>bb<td>ccc</table></table>",
        &[
            ("#o", &[(0.0, 0.0, 306.0, 32.0)]),
            ("#i", &[(3.0, 3.0, 73.59, 26.0)]),
        ],
    );
    assert_rects(
        "<div id=o style='float:left'><table id=i><tr><td>a<td width=50%>bb<td>ccc</table></div>",
        &[
            ("#o", &[(0.0, 0.0, 73.59, 26.0)]),
            ("#i", &[(0.0, 0.0, 73.59, 26.0)]),
        ],
    );
}

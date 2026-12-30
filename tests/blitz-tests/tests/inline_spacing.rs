//! Margins, borders and padding of inline elements, and tab stops, take part in line layout. The
//! expected positions are Chromium's for Liberation Sans and Liberation Mono; the tests are skipped
//! where those fonts are missing.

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
fn an_inline_element_takes_its_margin_border_and_padding() {
    assert_rects(
        "<div>a<span id=s style='margin-left:7px;padding:3px 10px 4px 5px;border:1px solid'>b</span><b id=e>c</b></div>",
        &[
            ("#s", &[(14.8, -2.0, 24.8, 25.0)]),
            ("#e", &[(39.59, 2.0, 7.8, 16.0)]),
        ],
    );
    assert_rects(
        "<div><span id=o style='padding:0 5px'>x<i id=i style='padding:0 7px'>y</i></span><b id=e>z</b></div>",
        &[
            ("#o", &[(0.0, 2.0, 38.0, 16.0)]),
            ("#i", &[(12.0, 2.0, 21.0, 16.0)]),
            ("#e", &[(38.0, 2.0, 7.0, 16.0)]),
        ],
    );
    assert_rects(
        "<div style='width:400px'>a<span id=s style='padding-left:10%'>b</span></div>",
        &[("#s", &[(7.8, 2.0, 47.8, 16.0)])],
    );
}

#[test]
fn inline_padding_counts_when_lines_break() {
    // The left padding is on the first line only, the right padding on the last.
    assert_rects(
        "<div id=d style='width:120px'>aa <span id=s style='padding:0 20px'>one two three four five six seven</span> <b id=e>z</b></div>",
        &[
            ("#d", &[(0.0, 0.0, 120.0, 60.0)]),
            (
                "#s",
                &[
                    (19.47, 2.0, 69.05, 16.0),
                    (0.0, 22.0, 106.61, 16.0),
                    (0.0, 42.0, 57.36, 16.0),
                ],
            ),
            ("#e", &[(61.25, 42.0, 7.0, 16.0)]),
        ],
    );
    // The words alone would fit on the first line.
    assert_rects(
        "<div style='width:80px'>aaaa <span id=s style='padding:0 12px'>bbb</span> c</div>",
        &[("#s", &[(0.0, 22.0, 47.36, 16.0)])],
    );
    // The space at the end of the first line collapses inside the padding.
    assert_rects(
        "<div style='width:90px'>aaa <span id=s style='padding:0 10px'>bbb </span>cccccc</div>",
        &[("#s", &[(27.25, 2.0, 43.36, 16.0)])],
    );
}

#[test]
fn inline_padding_counts_for_shrink_to_fit_and_alignment() {
    assert_rects(
        "<div id=d style='float:left'>a <span style='padding:0 20px;margin:0 3px'>b</span> c</div>",
        &[("#d", &[(0.0, 0.0, 76.38, 20.0)])],
    );
    assert_rects(
        "<div style='width:200px;text-align:center'><span id=s style='padding:0 30px 0 6px'>mid</span></div>",
        &[("#s", &[(70.72, 2.0, 58.56, 16.0)])],
    );
}

const PRE: &str = "margin:0;font:13px Liberation Mono";

#[test]
fn tabs_advance_to_the_next_tab_stop() {
    assert_rects(
        &format!(
            "<pre style='{PRE}'>\t<b id=a>x</b>\nabc\t<b id=b>x</b>\n12345678\t<b id=c>x</b>\n\t\t<b id=d>x</b></pre>"
        ),
        &[
            ("#a", &[(62.42, 0.0, 7.81, 15.0)]),
            ("#b", &[(62.42, 15.0, 7.81, 15.0)]),
            ("#c", &[(124.83, 30.0, 7.81, 15.0)]),
            ("#d", &[(124.83, 45.0, 7.81, 15.0)]),
        ],
    );
    // Eight spaces of the element's own font, also in a proportional one.
    assert_rects(
        "<div style='white-space:pre'>name\t<b id=a>x</b>\nlonger name\t<b id=b>x</b></div>",
        &[
            ("#a", &[(62.23, 2.0, 7.8, 16.0)]),
            ("#b", &[(93.36, 22.0, 7.8, 16.0)]),
        ],
    );
}

#[test]
fn tab_size_and_inline_padding_move_tab_stops() {
    assert_rects(
        &format!(
            "<pre style='{PRE};tab-size:4'>\t<b id=a>x</b>\n12345\t<b id=b>x</b></pre><pre style='{PRE};tab-size:30px'>ab\t<b id=c>x</b></pre>"
        ),
        &[
            ("#a", &[(31.22, 0.0, 7.81, 15.0)]),
            ("#b", &[(62.42, 15.0, 7.81, 15.0)]),
            ("#c", &[(30.0, 30.0, 7.81, 15.0)]),
        ],
    );
    assert_rects(
        &format!("<pre style='{PRE}'>a<span style='padding:0 5px'>\t<b id=a>b</b></span></pre>"),
        &[("#a", &[(62.42, 0.0, 7.81, 15.0)])],
    );
}

#[test]
fn a_collapsible_tab_is_a_space() {
    assert_rects(
        "<div>a\t<b id=a>x</b></div>",
        &[("#a", &[(11.69, 2.0, 7.8, 16.0)])],
    );
}

/// Characters another font stands in for are a whole number of pixels wide, as in Chromium.
#[test]
#[cfg(target_os = "linux")]
fn fallback_characters_have_whole_pixel_widths() {
    let harness = Harness::from_html(
        "<!DOCTYPE html><body style='margin:0;font:14.3px/20px Liberation Sans'><span id=a>\u{1F600}</span> <span id=b>\u{4e2d}\u{6587}</span> <span id=c>x\u{2011}y</span> <span id=d>x-y</span>",
    );
    let width = |selector| harness.base().node_client_rects(harness.node(selector))[0].width;
    assert_eq!(width("#a").fract(), 0.0);
    assert_eq!(width("#b").fract(), 0.0);
    // The font has no non-breaking hyphen of its own but draws it with its hyphen.
    if width("#d").fract() != 0.0 {
        assert_eq!(width("#c"), width("#d"));
    }
}

#[test]
fn a_checkbox_stands_on_the_baseline_with_its_margin_below() {
    assert_rects(
        "<div style='font-size:16px'><p id=p style='margin:0'><input id=c type=checkbox> x</p>\
         <p id=q style='margin:0'><input id=r type=radio checked> x</p></div>",
        &[
            ("#p", &[(0.0, 0.0, 800.0, 21.0)]),
            ("#c", &[(4.0, 3.0, 13.0, 13.0)]),
            ("#q", &[(0.0, 21.0, 800.0, 21.0)]),
            ("#r", &[(5.0, 24.0, 13.0, 13.0)]),
        ],
    );
}

#[test]
fn text_is_as_wide_as_with_font_sizes_in_64ths_of_a_pixel() {
    // FreeType has no sizes in between, so that text with other ones is a little narrower
    assert_rects(
        "<b id=a style='font-size:11pt'>The quick brown fox jumps over the lazy dog and runs away again</b><br>\
         <b id=b style='font-size:13.33px'>The quick brown fox jumps over the lazy dog and runs away again</b>",
        &[
            ("#a", &[(0.0, 2.0, 461.77, 16.0)]),
            ("#b", &[(0.0, 23.0, 419.92, 15.0)]),
        ],
    );
}

#[test]
fn percentages_of_all_sides_of_an_inline_block_are_of_the_width() {
    assert_rects(
        "<div style='width:200px;height:400px'><span id=a style='display:inline-block;padding:10% 5%;margin-top:5%'>x</span></div>",
        &[("#a", &[(0.0, 10.0, 27.0, 60.0)])],
    );
}

#[test]
fn break_all_keeps_punctuation_with_the_text_before_it() {
    assert_rects(
        "<div style='width:46px;word-break:break-all'><span id=a>ab-cd|ef+12.5%</span></div>",
        &[(
            "#a",
            &[
                (0.0, 2.0, 38.67, 16.0),
                (0.0, 22.0, 39.33, 16.0),
                (0.0, 42.0, 20.23, 16.0),
            ],
        )],
    );
    assert_rects(
        "<div style='width:1px;word-break:break-all'><span id=a>a-b|c+1)$2.5</span></div>",
        &[(
            "#a",
            &[
                (0.0, 2.0, 7.8, 16.0),
                (0.0, 22.0, 4.67, 16.0),
                (0.0, 42.0, 7.8, 16.0),
                (0.0, 62.0, 3.64, 16.0),
                (0.0, 82.0, 7.0, 16.0),
                (0.0, 102.0, 8.19, 16.0),
                (0.0, 122.0, 12.45, 16.0),
                (0.0, 142.0, 19.47, 16.0),
                (0.0, 162.0, 7.8, 16.0),
            ],
        )],
    );
    // Next to a part with other rules
    assert_rects(
        "<div style='width:1px'><span id=b>a-b|c</span> <span id=a style='word-break:break-all'>a-b</span></div>",
        &[
            ("#b", &[(0.0, 2.0, 12.45, 16.0), (0.0, 22.0, 18.44, 16.0)]),
            (
                "#a",
                &[
                    (0.0, 42.0, 7.8, 16.0),
                    (0.0, 62.0, 4.67, 16.0),
                    (0.0, 82.0, 7.8, 16.0),
                ],
            ),
        ],
    );
}

//! An image with a width of its own and `max-width: 100%` does not hold open the table around
//! it: its smallest width is zero, whatever its `width` says. The expected values are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

/// The widths of the table and the image, in a cell 760px wide.
fn widths(table_style: &str, content: &str) -> [f32; 2] {
    let mut doc = HtmlDocument::from_html(
        &format!(
            r#"<!DOCTYPE html><body style="margin:0"><table cellpadding="0" cellspacing="0" width="100%" style="table-layout:fixed"><tr><td style="padding:20px"><table id="t" cellpadding="0" cellspacing="0" style="{table_style}"><tr><td>{content}</td></tr></table></td></tr></table>"#
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(800, 600, 1.0, ColorScheme::Light)),
            ..Default::default()
        },
    );
    doc.resolve_at_time_origin();
    ["#t", "img"].map(|selector| {
        let id = doc.query_selector(selector).unwrap().expect(selector);
        doc.get_node(id).unwrap().final_layout().size.width
    })
}

#[test]
fn image_with_percentage_max_width_does_not_hold_a_table_open() {
    let img =
        |style: &str| format!(r#"<img width="800" height="100" style="display:block;{style}">"#);
    let max = img("max-width:100%");
    let cases = [
        ("width:100%", max.clone(), [760.0, 760.0]),
        ("", max.clone(), [760.0, 760.0]),
        ("width:300px", max.clone(), [300.0, 300.0]),
        ("width:800px", max.clone(), [800.0, 800.0]),
        ("width:100%", format!("<div>{max}</div>"), [760.0, 760.0]),
        (
            "width:100%",
            img("width:800px;max-width:100%"),
            [760.0, 760.0],
        ),
        ("", img("max-width:50%"), [760.0, 380.0]),
        ("", img("max-width:100%;min-width:780px"), [780.0, 780.0]),
        // Without a percentage the image keeps its width.
        ("width:100%", img(""), [800.0, 800.0]),
        ("width:100%", img("max-width:770px"), [770.0, 770.0]),
    ];
    for (table, content, expected) in cases {
        assert_eq!(widths(table, &content), expected, "{table:?} {content}");
    }
}

//! A table grows beyond a width of its own to fit its content, and what is sized to fit that table
//! grows with it. The expected widths are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

/// The widths of `#outer` and `#inner`. `<T` opens a table without padding or spacing.
fn widths(content: &str) -> [f32; 2] {
    let content = content.replace("<T", r#"<table cellpadding="0" cellspacing="0""#);
    let mut doc = HtmlDocument::from_html(
        &format!("<!DOCTYPE html><body>{content}"),
        DocumentConfig {
            viewport: Some(Viewport::new(800, 400, 1.0, ColorScheme::Light)),
            ..Default::default()
        },
    );
    doc.resolve_at_time_origin();
    ["#outer", "#inner"].map(|selector| {
        let id = doc.query_selector(selector).unwrap().unwrap();
        doc.get_node(id).unwrap().final_layout().size.width
    })
}

#[test]
fn a_table_around_a_wider_table_grows() {
    let inner = r#"<T id="inner" width="600"><tr><td>x</td></tr></table>"#;
    assert_eq!(
        widths(&format!(
            r#"<T id="outer" style="width:500px"><tr><td>{inner}</td></tr></table>"#
        )),
        [600.0, 600.0]
    );
    assert_eq!(
        widths(&format!(
            r#"<T id="outer" style="width:400px"><tr><td><T style="width:500px"><tr><td>{inner}</td></tr></table></td></tr></table>"#
        )),
        [600.0, 600.0]
    );
}

#[test]
fn a_box_fits_the_used_width_of_a_table() {
    let wide = r#"<tr><td><div style="width:300px">x</div></td></tr></table></div>"#;
    let short = "<tr><td>x</td></tr></table></div>";
    for (style, rows, expected) in [
        ("width:200px", wide, [300.0, 300.0]),
        ("width:50%", wide, [300.0, 300.0]),
        ("width:200px;table-layout:fixed", wide, [200.0, 200.0]),
        ("width:300px;max-width:200px", short, [200.0, 200.0]),
        (
            "width:200px;padding:10px;border:1px solid;margin:0 5px",
            short,
            [210.0, 200.0],
        ),
    ] {
        let content =
            format!(r#"<div id="outer" style="float:left"><T id="inner" style="{style}">{rows}"#);
        assert_eq!(widths(&content), expected, "{style}");
    }
}

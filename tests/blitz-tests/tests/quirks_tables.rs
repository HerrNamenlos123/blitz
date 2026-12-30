//! Quirks-mode rules for tables: percentage heights resolve against the body, and text styles
//! are not inherited from the page. The expected values are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

fn layout(html: &str) -> HtmlDocument {
    let mut doc = HtmlDocument::from_html(
        html,
        DocumentConfig {
            viewport: Some(Viewport::new(600, 400, 1.0, ColorScheme::Light)),
            ..Default::default()
        },
    );
    doc.resolve_at_time_origin();
    doc
}

fn height(doc: &HtmlDocument, selector: &str) -> f32 {
    let id = doc.query_selector(selector).unwrap().expect(selector);
    doc.get_node(id).unwrap().final_layout().size.height
}

#[test]
fn percentage_height_resolves_against_the_body() {
    // (html style, body style, [html, body, table])
    let cases = [
        ("", "", [400.0, 384.0, 384.0]),
        ("", "height:100%", [416.0, 400.0, 400.0]),
        ("", "height:50%", [400.0, 200.0, 200.0]),
        ("", "height:100%;margin:0", [400.0, 400.0, 400.0]),
        (
            "",
            "height:100%;margin:0;padding:7px",
            [414.0, 414.0, 400.0],
        ),
        ("height:100%", "height:100%;margin:0", [400.0, 400.0, 400.0]),
        ("height:50%", "", [200.0, 184.0, 184.0]),
        ("height:300px", "height:50%", [300.0, 150.0, 150.0]),
        ("", "height:200px", [400.0, 200.0, 200.0]),
    ];
    for (html, body, expected) in cases {
        let doc = layout(&format!(
            r#"<html style="{html}"><body style="{body}"><table id="t" height="100%"><tr><td>x</td></tr></table></body></html>"#
        ));
        let actual = ["html", "body", "#t"].map(|selector| height(&doc, selector));
        assert_eq!(actual, expected, "html {html:?} body {body:?}");
    }
}

#[test]
fn percentage_height_looks_through_auto_height_blocks_only() {
    let table = r#"<table id="t" height="50%"><tr><td>x</td></tr></table>"#;
    let body = |content: &str| layout(&format!(r#"<body style="margin:0">{content}</body>"#));
    let doc = body(&format!("<center><div>{table}</div></center>"));
    assert_eq!(height(&doc, "#t"), 200.0);
    let doc = body(&format!(
        r#"<div style="height:200px"><div>{table}</div></div>"#
    ));
    assert_eq!(height(&doc, "#t"), 100.0);
    // Inside a cell or a flex container the height stays the content's.
    for content in [
        format!("<table><tr><td>{table}</td></tr></table>"),
        format!(r#"<div style="display:flex">{table}</div>"#),
    ] {
        assert!(height(&body(&content), "#t") < 40.0, "{content}");
    }
    // Standards mode has no such rule.
    let doc = layout(&format!(
        r#"<!DOCTYPE html><body style="margin:0">{table}</body>"#
    ));
    assert!(height(&doc, "#t") < 40.0);
}

#[test]
fn tables_do_not_inherit_text_styles() {
    let page = r#"<body style="font-size:40px;line-height:90px"><table><tr><td id="cell">x</td></tr></table></body>"#;
    assert!(height(&layout(page), "#cell") < 30.0);
    assert!(height(&layout(&format!("<!DOCTYPE html>{page}")), "#cell") >= 90.0);
}

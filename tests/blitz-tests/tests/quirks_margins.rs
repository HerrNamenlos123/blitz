//! In quirks mode the body and table cells ignore the default margins of paragraphs, headings
//! and lists at their start, and those of paragraphs at the end of a cell. The expected values
//! are Chromium's.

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

/// The top edge of `#t`, relative to the page.
fn top(html: &str) -> f32 {
    let doc = layout(html);
    let id = doc.query_selector("#t").unwrap().expect("#t");
    doc.get_node(id).unwrap().absolute_position(0.0, 0.0).y
}

/// The height of the table around `content`, less that of its lines (20px each).
fn cell_margins(doctype: &str, cell: &str, content: &str) -> f32 {
    let doc = layout(&format!(
        r#"{doctype}<table cellpadding="0" cellspacing="0" id="t"><tr><{cell} style="font-size:16px;line-height:20px">{content}</table>"#
    ));
    let id = doc.query_selector("#t").unwrap().expect("#t");
    doc.get_node(id).unwrap().final_layout().size.height
}

#[test]
fn the_body_ignores_default_margins_at_its_start() {
    let cases = [
        (r#"<p id="t">a"#, 8.0),
        (r#"<h4 id="t">a</h4>"#, 8.0),
        (r#"<ul id="t"><li>a</ul>"#, 8.0),
        (r#"<div><div><p id="t">a</p></div></div>"#, 8.0),
        (r#"<div></div><!-- x --> <p id="t">a"#, 8.0),
        (r#"<p></p><p id="t">a"#, 8.0),
        (
            r#"<div style="margin-top:12px"><p id="t">a</p></div>"#,
            12.0,
        ),
        // Not at the start of the body
        (r#"<div style="padding:1px"><p id="t">a</p></div>"#, 25.0),
        (
            r#"<div style="overflow:hidden"><p id="t">a</p></div>"#,
            24.0,
        ),
        // Not a default margin: it collapses with the body's own
        (r#"<p id="t" style="margin:16px 0">a"#, 16.0),
        (r#"<style>p{margin-top:16px}</style><p id="t">a"#, 16.0),
        (
            r#"<style>*{margin-block-start:0}p{margin-block:16px}body{margin:8px}</style><p id="t">a"#,
            16.0,
        ),
        (r#"<figure id="t">a</figure>"#, 16.0),
        (r#"<hr id="t">"#, 8.0),
    ];
    for (body, expected) in cases {
        assert_eq!(top(body), expected, "{body}");
        let standards = format!("<!DOCTYPE html>{body}");
        assert!(top(&standards) >= expected, "{standards}");
    }
    assert_eq!(top(r#"<!DOCTYPE html><p id="t">a"#), 16.0);
}

#[test]
fn a_cell_ignores_default_margins_at_its_start_and_those_of_paragraphs_at_its_end() {
    let cases = [
        ("<p>a</p>", 20.0),
        ("<pre style='font-size:16px'>a</pre>", 20.0),
        ("<p>a</p><p>b</p>", 56.0),
        ("<p>a</p>x", 56.0),
        ("x<p>a</p>", 56.0),
        ("<div><p>a</p></div>", 20.0),
        ("<div><p>a</p><p>b</p></div>", 56.0),
        ("<ul><li>a</ul>", 36.0),
        ("<blockquote>a</blockquote>", 36.0),
        ("<p></p>", 0.0),
        ("<p></p>x", 20.0),
        ("x<p></p>", 20.0),
        ("<div style='margin-top:5px'><p>a</p></div>", 25.0),
        ("<p style='margin:16px 0'>a</p>", 52.0),
        ("<p style='margin-bottom:16px'>a</p>", 36.0),
        ("<form>a</form>", 36.0),
    ];
    for cell in ["td", "th"] {
        for (content, expected) in cases {
            assert_eq!(
                cell_margins("", cell, content),
                expected,
                "{cell} {content}"
            );
        }
    }
    let limited = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">"#;
    for doctype in ["<!DOCTYPE html>", limited] {
        assert_eq!(cell_margins(doctype, "td", "<p>a</p>"), 52.0);
        assert_eq!(cell_margins(doctype, "td", "<form>a</form>"), 20.0);
    }
}

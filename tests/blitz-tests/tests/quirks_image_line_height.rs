//! The line height calculation quirk: in quirks and limited-quirks mode, a line that holds only
//! images is as tall as the images. The expected heights are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

const STANDARDS: &str = "<!DOCTYPE html>";
const LIMITED_QUIRKS: &str = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">"#;
const QUIRKS: &str = "";

const BOX: &str = r#"<span style="display:inline-block;width:20px;height:30px"></span>"#;

/// The height of a table cell with `content` in a 40px line height.
fn cell_height(doctype: &str, content: &str) -> f32 {
    let html = format!(
        r#"{doctype}<html><body><table cellpadding="0" cellspacing="0"><tr><td id="cell" style="line-height:40px">{content}</td></tr></table></body></html>"#
    );
    let mut doc = HtmlDocument::from_html(
        &html,
        DocumentConfig {
            viewport: Some(Viewport::new(600, 400, 1.0, ColorScheme::Light)),
            ..Default::default()
        },
    );
    doc.resolve_at_time_origin();
    let cell = doc.query_selector("#cell").unwrap().unwrap();
    doc.get_node(cell).unwrap().final_layout().size.height
}

#[test]
fn a_line_of_only_boxes_is_as_tall_as_they_are() {
    for doctype in [LIMITED_QUIRKS, QUIRKS] {
        assert_eq!(cell_height(doctype, BOX), 30.0);
        assert_eq!(cell_height(doctype, &format!("\n <a>{BOX}</a> \n")), 30.0);
        assert_eq!(cell_height(doctype, &format!("{BOX}<br>{BOX}<br>")), 60.0);
    }
}

#[test]
fn standards_mode_keeps_the_line_height() {
    assert!(cell_height(STANDARDS, BOX) > 40.0);
}

#[test]
fn a_line_with_text_or_an_empty_line_keeps_the_line_height() {
    for doctype in [LIMITED_QUIRKS, QUIRKS] {
        assert_eq!(cell_height(doctype, "text"), 40.0);
        assert_eq!(cell_height(doctype, "&nbsp;"), 40.0);
        assert!(cell_height(doctype, &format!("{BOX} text")) > 40.0);
    }
}

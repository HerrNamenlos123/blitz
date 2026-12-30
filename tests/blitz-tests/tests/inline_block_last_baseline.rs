//! The baseline an inline-block sits on: that of its last line, not its first. The expected heights
//! of the line around it are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

/// Name, content of an inline-block, and the height of the 20px high line that it sits on.
#[rustfmt::skip]
const CASES: &[(&str, &str, f32)] = &[
    ("two lines", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"line-height:20px;height:20px\">2</div>", 40.0),
    ("text2", "<div style=\"line-height:20px\">1<br>2</div>", 40.0),
    ("pad last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"line-height:20px;padding-bottom:9px\">2</div>", 49.0),
    ("empty last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"height:15px\"></div>", 35.0),
    ("table last", "<div style=\"line-height:20px;height:20px\">1</div><table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table>", 60.0),
    ("table first", "<table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table><div style=\"line-height:20px;height:20px\">1</div>", 60.0),
    ("table only", "<table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table>", 45.0),
    ("2row", "<table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr><tr><td style=\"line-height:20px\">z</td></tr></table>", 65.0),
    ("flex last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"display:flex;flex-direction:column;line-height:20px\"><i>a</i><i>b</i></div>", 60.0),
    ("float last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"float:left;line-height:20px\">2</div>", 40.0),
    ("abs last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"position:absolute;line-height:20px\">2</div>", 20.0),
    ("nested", "<div style=\"line-height:20px;height:20px\">1</div><div><div style=\"line-height:20px;height:20px\">2</div><div style=\"line-height:20px;height:20px\">3</div></div>", 60.0),
    ("hid last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"overflow:hidden;line-height:20px\">2</div>", 45.0),
    ("scroll fixed last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"overflow:hidden;height:10px;line-height:20px\">2<br>3</div>", 35.0),
    ("ib rel last", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"position:relative;top:5px;line-height:20px\">2</div>", 40.0),
    ("ib margin", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"margin:7px 0;line-height:20px\">2</div>", 54.0),
    ("hid,empty", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"overflow:hidden;line-height:20px\">2</div><div style=\"height:5px\"></div>", 45.0),
    ("hid mb,empty", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"overflow:hidden;line-height:20px;margin-bottom:3px\">2</div><div style=\"height:5px\"></div>", 48.0),
    ("table,empty", "<table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table><div style=\"height:5px\"></div>", 50.0),
    ("flexrow", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"display:flex;line-height:20px\"><i>a<br>b</i></div>", 60.0),
    ("flexcol only", "<div style=\"display:flex;flex-direction:column;line-height:20px\"><i>a</i><i>b</i></div><div style=\"height:5px\"></div>", 45.0),
    ("grid", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"display:grid;line-height:20px\"><i>a</i><i>b</i></div>", 60.0),
    ("flex in div", "<div style=\"line-height:20px;height:20px\">1</div><div><div style=\"display:flex;flex-direction:column;line-height:20px\"><i>a</i><i>b</i></div></div>", 60.0),
    ("table in div", "<div style=\"line-height:20px;height:20px\">1</div><div><table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table></div>", 60.0),
    ("table in div2", "<table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table><div><table cellpadding=0 cellspacing=0><tr><td style=\"line-height:20px\">t1<br>t2</td></tr></table></div><div style=\"height:5px\"></div>", 90.0),
    ("empty hid", "<div style=\"line-height:20px;height:20px\">1</div><div style=\"overflow:hidden;height:9px\"></div><div style=\"height:5px\"></div>", 34.0),
];

#[test]
fn an_inline_block_sits_on_its_last_baseline() {
    let mut wrong = Vec::new();
    for (name, content, expected) in CASES {
        let html = format!(
            r#"<!DOCTYPE html><body style="margin:0"><div id="c" style="font:16px Liberation Serif;line-height:20px"><span style="display:inline-block;width:1px;height:1px"></span><span style="display:inline-block">{content}</span></div>"#
        );
        let mut doc = HtmlDocument::from_html(
            &html,
            DocumentConfig {
                viewport: Some(Viewport::new(600, 400, 1.0, ColorScheme::Light)),
                ..Default::default()
            },
        );
        doc.resolve_at_time_origin();
        let block = doc.query_selector("#c").unwrap().unwrap();
        let actual = doc.get_node(block).unwrap().final_layout().size.height;
        if (actual - expected).abs() > 1.0 {
            wrong.push(format!("{name}: {actual}, expected {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

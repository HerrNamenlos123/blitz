//! The line height calculation quirk (<https://quirks.spec.whatwg.org/#the-line-height-calculation-quirk>):
//! in quirks and limited-quirks mode, an inline box counts towards the height of a line only if it
//! has text of its own on it. The expected heights are Chromium's.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

const QUIRKS: &str = "";
const LIMITED_QUIRKS: &str = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">"#;
const STANDARDS: &str = "<!DOCTYPE html>";

/// Name, content of a block with a 40px line height, and its height in quirks, limited-quirks and
/// standards mode. `[S]` opens a span with a 10px line height, `[B]` is a 20x30px inline-block.
#[rustfmt::skip]
const CASES: &[(&str, &str, [f32; 3])] = &[
    ("small", "[S]a</span>", [10.0, 10.0, 40.0]),
    ("text+small", "x[S]a</span>", [40.0, 40.0, 40.0]),
    ("small ws", "\n [S]a</span> \n", [10.0, 10.0, 40.0]),
    ("small nbsp", "[S]a</span>&nbsp;", [40.0, 40.0, 40.0]),
    ("small sp small", "[S]a</span> [S]b</span>", [40.0, 40.0, 40.0]),
    ("text br small", "x<br>[S]a</span>", [50.0, 50.0, 80.0]),
    ("small br small", "[S]a</span><br>[S]b</span>", [20.0, 20.0, 80.0]),
    ("small br in", "[S]a<br>b</span>", [20.0, 20.0, 80.0]),
    ("small br end", "[S]a</span><br>", [10.0, 10.0, 40.0]),
    ("br", "<br>", [40.0, 40.0, 40.0]),
    ("small br br small", "[S]a</span><br><br>[S]b</span>", [60.0, 60.0, 120.0]),
    ("small[br] br", "[S]<br></span>", [10.0, 10.0, 40.0]),
    ("nested", "<b><i>[S]a</span></i></b>", [10.0, 10.0, 40.0]),
    ("nested mid", "<span style=\"line-height:60px\">[S]a</span></span>", [10.0, 10.0, 60.0]),
    ("nested mid text", "<span style=\"line-height:60px\">z[S]a</span></span>", [60.0, 60.0, 60.0]),
    ("padded", "<span style=\"line-height:60px;padding:3px 0\">[S]a</span></span>", [10.0, 10.0, 60.0]),
    ("bordered", "<span style=\"line-height:60px;border-top:1px solid\">[S]a</span></span>", [10.0, 10.0, 60.0]),
    ("padleft", "<span style=\"line-height:60px;padding-left:3px\">[S]a</span></span>", [60.0, 60.0, 60.0]),
    ("box", "[B]", [30.0, 30.0, 45.0]),
    ("box br", "[B]<br>", [30.0, 30.0, 45.0]),
    ("br box", "<br>[B]", [70.0, 70.0, 85.0]),
    ("box small", "[B][S]a</span>", [33.0, 33.0, 45.0]),
    ("box text", "[B]x", [45.0, 45.0, 45.0]),
    ("box sp box", "[B] [B]", [45.0, 45.0, 45.0]),
    ("link box", "<a>[B]</a>", [30.0, 30.0, 45.0]),
    ("sup", "<span style=\"vertical-align:super;font-size:8px;line-height:10px\">a</span>", [10.0, 10.0, 40.0]),
    ("top", "<span style=\"vertical-align:top;font-size:8px;line-height:10px\">a</span>", [10.0, 10.0, 40.0]),
    ("small+big", "[S]a</span><span style=\"font-size:30px;line-height:34px\">b</span>", [34.0, 34.0, 42.0]),
    ("pre nl", "<span style=\"white-space:pre-wrap\">[S]a</span>\n[S]b</span></span>", [20.0, 20.0, 80.0]),
    ("pre sp", "<span style=\"white-space:pre-wrap\">[S]a</span> </span>", [40.0, 40.0, 40.0]),
    ("wrap", "<div style=\"width:20px\">[S]aaaa bbbb cccc</span></div>", [30.0, 30.0, 120.0]),
    ("wrap root", "<div style=\"width:20px\">[S]aaaa</span> bbbb [S]cccc</span></div>", [60.0, 60.0, 120.0]),
    ("wrap sp", "<div style=\"width:20px\">[S]aaaa</span> [S]cccc</span></div>", [20.0, 20.0, 80.0]),
    ("li", "<ul style=\"margin:0\"><li>[S]a</span></ul>", [40.0, 40.0, 40.0]),
    ("li inside", "<ul style=\"margin:0;list-style-position:inside\"><li>[S]a</span></ul>", [40.0, 40.0, 40.0]),
    ("li box", "<ul style=\"margin:0\"><li>[B]</ul>", [45.0, 45.0, 45.0]),
    ("li none", "<ul style=\"margin:0;list-style:none\"><li>[S]a</span></ul>", [40.0, 40.0, 40.0]),
    ("floated", "<span style=\"float:left\">f</span>[S]a</span>", [10.0, 10.0, 40.0]),
    ("abs", "<span style=\"position:absolute\">f</span>[S]a</span>", [10.0, 10.0, 40.0]),
    ("before", "<style>#c::before{content:\"q\"}</style>[S]a</span>", [40.0, 40.0, 40.0]),
    ("ibl", "<span style=\"display:inline-block\">[S]a</span></span>", [10.0, 10.0, 40.0]),
    ("ibl text", "<span style=\"display:inline-block\">[S]a</span></span>x", [40.0, 40.0, 40.0]),
    ("sp br", "[S]a</span> <br>[S]b</span>", [20.0, 20.0, 80.0]),
    ("box sp br box", "[B] <br>[B]", [60.0, 60.0, 90.0]),
    ("margin", "<span style=\"line-height:60px;margin-left:3px\">[S]a</span></span>", [10.0, 10.0, 60.0]),
    ("padl box", "<span style=\"line-height:60px;padding-left:3px\">[B]</span>", [60.0, 60.0, 60.0]),
    ("li none div", "<ul style=\"margin:0;list-style:none\"><li><div>[S]a</span></div></ul>", [10.0, 10.0, 40.0]),
    ("a small", "<a href=x style=\"font-size:8px;line-height:10px\">a</a>", [10.0, 10.0, 40.0]),
    ("normal in 40", "<span style=\"line-height:normal;font-size:10px\">abc</span>", [11.0, 11.0, 40.0]),
    ("zwsp", "[S]a</span>&#8203;", [40.0, 40.0, 40.0]),
    ("br in small", "[S]a</span>[S]<br></span>[S]b</span>", [20.0, 20.0, 80.0]),
    ("big ws small", "<span style=\"line-height:60px\"> [S]a</span> </span>", [10.0, 10.0, 60.0]),
    ("2 small ws wrap", "<div style=\"width:60px\">[S]aaaa</span> [S]cccc</span> [S]aaaa</span> [S]cccc</span></div>", [50.0, 50.0, 80.0]),
    ("flex", "<div style=\"display:flex\">[S]a</span></div>", [10.0, 10.0, 10.0]),
    ("anon", "[S]a</span><div>x</div>[S]b</span>", [60.0, 60.0, 120.0]),
    ("li2", "<ul style=\"margin:0\"><li>[S]a</span><br>[S]b</span></ul>", [80.0, 80.0, 80.0]),
    ("dl", "<div style=\"display:list-item\">[S]a</span></div>", [40.0, 40.0, 40.0]),
    ("btn", "<button style=\"padding:0;border:0;font:inherit;line-height:40px\">[S]a</span></button>", [10.0, 10.0, 40.0]),
    ("tab", "[S]a</span><span style=\"white-space:pre\">\t</span>", [40.0, 40.0, 40.0]),
    ("shy", "[S]a</span>&shy;", [40.0, 40.0, 40.0]),
];

fn height(doctype: &str, content: &str) -> f32 {
    let content = content
        .replace("[S]", r#"<span style="font-size:8px;line-height:10px">"#)
        .replace(
            "[B]",
            r#"<span style="display:inline-block;width:20px;height:30px"></span>"#,
        );
    let html = format!(
        r#"{doctype}<html><head></head><body><div id="c" style="font:16px Liberation Serif;line-height:40px">{content}</div></body></html>"#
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
    doc.get_node(block).unwrap().final_layout().size.height
}

#[test]
fn lines_are_as_tall_as_in_chrome() {
    let mut wrong = Vec::new();
    for (name, content, expected) in CASES {
        let actual = [QUIRKS, LIMITED_QUIRKS, STANDARDS].map(|doctype| height(doctype, content));
        // Glyph metrics put the baseline of a line up to a pixel away from Chromium's
        if actual
            .iter()
            .zip(expected)
            .any(|(a, e)| (a - e).abs() > 1.0)
        {
            wrong.push(format!("{name}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

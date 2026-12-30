//! The legacy `background` attribute loads an image behind table elements and the body.

use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::net::{NetHandler, NetProvider, Request};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Requested(Mutex<Vec<String>>);

impl NetProvider for Requested {
    fn fetch(&self, _doc_id: usize, request: Request, _handler: Box<dyn NetHandler>) {
        self.0.lock().unwrap().push(request.url.to_string());
    }
}

fn requested(html: &str) -> Vec<String> {
    let net = Arc::new(Requested::default());
    let mut doc = HtmlDocument::from_html(
        html,
        DocumentConfig {
            net_provider: Some(Arc::clone(&net) as Arc<dyn NetProvider>),
            ..Default::default()
        },
    );
    doc.resolve_at_time_origin();
    let mut urls = net.0.lock().unwrap().clone();
    urls.sort();
    urls
}

#[test]
fn background_attribute_loads_the_image() {
    let html = r#"<!DOCTYPE html><body background="https://x.test/body.png">
        <table background="https://x.test/table.png"><tr background="https://x.test/tr.png">
        <td background=" https://x.test/td.png ">cell</td></tr></table>
        <div background="https://x.test/div.png">not a table element</div>"#;
    assert_eq!(
        requested(html),
        ["body", "table", "td", "tr"].map(|name| format!("https://x.test/{name}.png"))
    );
}

#[test]
fn style_wins_over_the_background_attribute() {
    let html = r#"<!DOCTYPE html><table><tr>
        <td background="https://x.test/a.png" style="background:none">cell</td></tr></table>"#;
    assert_eq!(requested(html), Vec::<String>::new());
}

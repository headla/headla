//! Markdown as elements, for the preview of the Markdown control. The text is parsed as CommonMark
//! (pulldown-cmark, pure Rust) and turned into a small tree of nodes that is drawn as Dioxus
//! elements, so there is no HTML string anywhere: a `<script>` or an `onerror=` in the text is drawn
//! as text, never run (OWASP XSS Prevention Cheat Sheet: prefer safe APIs that treat data as text;
//! CommonMark spec, "Raw HTML": a renderer for untrusted text must not pass raw HTML on). A link
//! goes only to `https:`, `http:`, `mailto:` or `tel:`; an image is drawn as its description, since
//! the image controls wait for the file storage (issue #3).

use crate::i18n::t;
use super::tree::{parse, Node};
use dioxus::prelude::*;

/// A node as an element.
fn element(node: &Node) -> Element {
    match node {
        Node::Text(t) => rsx! { "{t}" },
        Node::Break => rsx! { br {} },
        Node::Rule => rsx! { hr {} },
        Node::Tag {
            name,
            href,
            start,
            children,
        } => {
            let inner = rsx! { for (i, c) in children.iter().enumerate() { span { key: "{i}", style: "display: contents", {element(c)} } } };
            match *name {
                "p" => rsx! { p { {inner} } },
                "h1" => rsx! { h2 { class: "md-h1", {inner} } },
                "h2" => rsx! { h3 { class: "md-h2", {inner} } },
                "h3" | "h4" | "h5" | "h6" => rsx! { h4 { class: "md-h3", {inner} } },
                "blockquote" => rsx! { blockquote { {inner} } },
                "pre" => rsx! { pre { {inner} } },
                "code" => rsx! { code { {inner} } },
                "ul" => rsx! { ul { {inner} } },
                "ol" => rsx! { ol { start: start.map_or(1, |n| n as i64).to_string(), {inner} } },
                "li" => rsx! { li { {inner} } },
                "em" => rsx! { em { {inner} } },
                "strong" => rsx! { strong { {inner} } },
                "del" => rsx! { del { {inner} } },
                "a" => match href {
                    Some(h) => {
                        rsx! { a { href: "{h}", target: "_blank", rel: "noopener noreferrer", {inner} } }
                    }
                    None => rsx! { span { {inner} } },
                },
                _ => rsx! { span { {inner} } },
            }
        }
    }
}

/// The preview of Markdown text: what the text will look like, as elements. Headings are drawn one
/// level down (the page's own heading is above), and an empty text says so.
#[component]
pub fn MarkdownView(text: String, #[props(default)] testid: String) -> Element {
    let nodes = parse(&text);
    rsx! {
        div { class: "md-view", "data-testid": "{testid}",
            if nodes.is_empty() {
                p { class: "dimmed", {t!("controls-view-nothing-to-preview-yet")} }
            }
            for (i, n) in nodes.iter().enumerate() { div { key: "{i}", style: "display: contents", {element(n)} } }
        }
    }
}

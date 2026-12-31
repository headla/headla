//! Markdown text as a small tree of nodes (CommonMark by pulldown-cmark, pure Rust). Raw HTML in
//! the text becomes text; a link keeps its address only when that cannot run script; an image is its
//! description. Pure code, unit-tested; `markdown_view.rs` draws the tree as elements.

use crate::presentation::shared::values::link_target;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// One piece of the rendered text.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Text(String),
    /// A element: its tag, the address of a link, the first number of a numbered list, and what is inside.
    Tag {
        name: &'static str,
        href: Option<String>,
        start: Option<u64>,
        children: Vec<Node>,
    },
    Break,
    Rule,
}

fn tag(name: &'static str) -> Node {
    Node::Tag {
        name,
        href: None,
        start: None,
        children: vec![],
    }
}

fn heading(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "h1",
        HeadingLevel::H2 => "h2",
        HeadingLevel::H3 => "h3",
        HeadingLevel::H4 => "h4",
        HeadingLevel::H5 => "h5",
        HeadingLevel::H6 => "h6",
    }
}

/// The node a start tag opens, or None for a tag that only passes its text on.
fn opened(t: &Tag) -> Node {
    match t {
        Tag::Paragraph => tag("p"),
        Tag::Heading { level, .. } => tag(heading(*level)),
        Tag::BlockQuote(_) => tag("blockquote"),
        Tag::CodeBlock(CodeBlockKind::Indented | CodeBlockKind::Fenced(_)) => tag("pre"),
        Tag::List(None) => tag("ul"),
        Tag::List(Some(n)) => Node::Tag {
            name: "ol",
            href: None,
            start: Some(*n),
            children: vec![],
        },
        Tag::Item => tag("li"),
        Tag::Emphasis => tag("em"),
        Tag::Strong => tag("strong"),
        Tag::Strikethrough => tag("del"),
        Tag::Link { dest_url, .. } => Node::Tag {
            name: "a",
            href: link_target("", dest_url),
            start: None,
            children: vec![],
        },
        // An image is its description; a table, a footnote or anything else only passes its text on.
        _ => tag("span"),
    }
}

fn children_of(node: &mut Node) -> Option<&mut Vec<Node>> {
    match node {
        Node::Tag { children, .. } => Some(children),
        _ => None,
    }
}

/// Put `n` inside the node that is open.
fn add(stack: &mut [Node], n: Node) {
    if let Some(c) = stack.last_mut().and_then(children_of) {
        c.push(n);
    }
}

/// The open node is finished: it goes inside the one below it.
fn close(stack: &mut Vec<Node>) {
    if let Some(done) = stack.pop() {
        add(stack, done);
    }
}

/// A code block is `pre` around `code` around the text.
fn wrap_code(stack: &mut [Node]) {
    if let Some(Node::Tag { children, .. }) = stack.last_mut() {
        let inner = std::mem::take(children);
        children.push(Node::Tag {
            name: "code",
            href: None,
            start: None,
            children: inner,
        });
    }
}

/// `code` in a line of text.
fn inline_code(text: &str) -> Node {
    Node::Tag {
        name: "code",
        href: None,
        start: None,
        children: vec![Node::Text(text.to_string())],
    }
}

/// The text as a tree of nodes.
pub fn parse(text: &str) -> Vec<Node> {
    let mut stack: Vec<Node> = vec![tag("root")];
    let parser = Parser::new_ext(text, Options::ENABLE_STRIKETHROUGH);
    for event in parser {
        match event {
            Event::Start(t) => stack.push(opened(&t)),
            Event::End(TagEnd::CodeBlock) => {
                wrap_code(&mut stack);
                close(&mut stack);
            }
            Event::End(_) => close(&mut stack),
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                add(&mut stack, Node::Text(t.to_string()))
            }
            Event::Code(t) => add(&mut stack, inline_code(&t)),
            Event::SoftBreak => add(&mut stack, Node::Text(" ".into())),
            Event::HardBreak => add(&mut stack, Node::Break),
            Event::Rule => add(&mut stack, Node::Rule),
            Event::TaskListMarker(done) => add(
                &mut stack,
                Node::Text(if done { "[x] " } else { "[ ] " }.into()),
            ),
            _ => {}
        }
    }
    // An unfinished document (it cannot happen with this parser) still ends up in the root.
    while stack.len() > 1 {
        close(&mut stack);
    }
    match stack.pop() {
        Some(Node::Tag { children, .. }) => children,
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(nodes: &[Node]) -> Vec<&'static str> {
        nodes
            .iter()
            .filter_map(|n| match n {
                Node::Tag { name, .. } => Some(*name),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn markdown_becomes_headings_paragraphs_lists_and_emphasis() {
        let nodes = parse("# Title\n\nSome **bold** and *slanted* and `code`.\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted\n\n---\n");
        assert_eq!(tags(&nodes), ["h1", "p", "ul", "ol", "blockquote"]);
        assert!(nodes.contains(&Node::Rule));
        let Node::Tag { children, .. } = &nodes[1] else {
            panic!("paragraph")
        };
        assert_eq!(tags(children), ["strong", "em", "code"]);
    }

    #[test]
    fn a_fenced_block_is_pre_around_code_with_its_text() {
        let nodes = parse("```rust\nlet a = 1;\n```\n");
        let Node::Tag {
            name: "pre",
            children,
            ..
        } = &nodes[0]
        else {
            panic!("pre")
        };
        let Node::Tag {
            name: "code",
            children: inner,
            ..
        } = &children[0]
        else {
            panic!("code")
        };
        assert_eq!(inner, &vec![Node::Text("let a = 1;\n".into())]);
    }

    #[test]
    fn raw_html_is_text_and_never_a_tag() {
        let nodes = parse("<script>alert(1)</script>\n\nhi <img src=x onerror=alert(1)> there\n");
        fn only_text_or_known(nodes: &[Node]) {
            for n in nodes {
                if let Node::Tag { name, children, .. } = n {
                    assert!(
                        !["script", "img", "iframe", "style"].contains(name),
                        "{name}"
                    );
                    only_text_or_known(children);
                }
            }
        }
        only_text_or_known(&nodes);
        let shown = format!("{nodes:?}");
        assert!(
            shown.contains("<script>") && shown.contains("onerror"),
            "the text is kept, as text: {shown}"
        );
    }

    #[test]
    fn a_link_goes_only_to_a_safe_address_and_an_image_is_its_description() {
        let nodes = parse("[ok](https://example.com) [mail](mailto:a@b.co) [bad](javascript:alert(1)) [rel](/x) ![a cat](cat.png)");
        let Node::Tag { children, .. } = &nodes[0] else {
            panic!("paragraph")
        };
        let hrefs: Vec<Option<String>> = children
            .iter()
            .filter_map(|n| match n {
                Node::Tag {
                    name: "a", href, ..
                } => Some(href.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            hrefs,
            [
                Some("https://example.com".into()),
                Some("mailto:a@b.co".into()),
                None,
                None
            ]
        );
        assert!(!format!("{children:?}").contains("img"));
        assert!(
            format!("{children:?}").contains("a cat"),
            "the description stays"
        );
    }

    #[test]
    fn nothing_makes_nothing() {
        assert!(parse("").is_empty());
        assert_eq!(
            parse("a\nb"),
            vec![Node::Tag {
                name: "p",
                href: None,
                start: None,
                children: vec![
                    Node::Text("a".into()),
                    Node::Text(" ".into()),
                    Node::Text("b".into())
                ]
            }]
        );
    }
}

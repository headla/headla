//! What the sanitiser of rich text (`html.rs`) writes: the text, the elements that are open, and the formatting that goes on.
//!
//! An element that cannot stand where it begins ends what is open first (`html_nesting.rs`). Formatting that ends this way (bold, italics and
//! their relatives) goes on before the next word, until its own end tag, as in a browser (HTML Standard, section 13.2.4.3, "the list of active
//! formatting elements"). In four points the sanitiser is stricter or simpler than a browser:
//!
//! * a link that ends early does not go on: its address, as long as it may be, would be written again for every block after it;
//! * the same formatting goes on once, however often it was open, so a short text cannot become a huge one;
//! * white space between two elements does not bring the formatting back;
//! * an end tag ends the formatting that was typed inside its element for good.

use super::html::DEPTH;
use super::html_nesting::{ends_paragraph, stays_open, Element};
use super::html_read::{entity_len, escape, safe_href, Tag};

/// Elements without an end tag.
const VOID: [&str; 2] = ["br", "hr"];

/// Elements that go on after the element around them ended early.
const FORMATTING: [&str; 7] = ["b", "strong", "em", "i", "u", "s", "code"];

/// The output, and what is open in it.
#[derive(Default)]
pub(super) struct Writer {
    out: String,
    /// The outermost first.
    open: Vec<Element>,
    /// The formatting that begins again before the next word, the outermost first. All of it began after the formatting in `open`.
    again: Vec<String>,
}

impl Writer {
    /// A character of the text, escaped.
    pub(super) fn character(&mut self, c: char) {
        if !c.is_ascii_whitespace() {
            self.go_on();
        }
        escape(c, &mut self.out);
    }

    /// A well-formed entity, as it stands in the text.
    pub(super) fn entity(&mut self, entity: &[char]) {
        self.go_on();
        self.out.extend(entity);
    }

    /// An element that is on the list begins.
    pub(super) fn begin(&mut self, tag: &Tag) {
        self.end_early(stays_open(&self.open, &tag.name));
        if !ends_paragraph(&tag.name) {
            self.go_on();
        }
        if self.open.len() < DEPTH {
            self.write_tag(tag);
            if !VOID.contains(&tag.name.as_str()) {
                self.open.push(Element {
                    name: tag.name.clone(),
                    went_on: false,
                });
            }
        }
    }

    /// The end tag of `name`: it ends the innermost element of that name with all that is in it, or formatting that waits to go on.
    pub(super) fn end(&mut self, name: &str) {
        if let Some(at) = self.again.iter().position(|n| n == name) {
            self.again.remove(at);
        } else if let Some(at) = self.open.iter().rposition(|e| e.name == name) {
            let inside = self.close_to(at + 1);
            self.close_to(at);
            self.wait(inside.into_iter().filter(|e| e.went_on));
        }
    }

    /// The whole output, with all that is still open closed.
    pub(super) fn finish(mut self) -> String {
        self.close_to(0);
        self.out
    }

    /// Close all but the `stay` outermost elements, because another one begins that cannot stand in them.
    fn end_early(&mut self, stay: usize) {
        let ended = self.close_to(stay);
        self.wait(ended.into_iter());
    }

    /// Close the innermost elements, so that `stay` of them stay open, and give the closed ones, the outermost first.
    fn close_to(&mut self, stay: usize) -> Vec<Element> {
        let closed = self.open.split_off(stay);
        for element in closed.iter().rev() {
            self.out.push_str(&format!("</{}>", element.name));
        }
        closed
    }

    /// The formatting among `ended` waits to go on, before what waits already, each name once.
    fn wait(&mut self, ended: impl Iterator<Item = Element>) {
        let names = ended
            .map(|e| e.name)
            .filter(|n| FORMATTING.contains(&n.as_str()));
        let later = std::mem::take(&mut self.again);
        for name in names.chain(later) {
            if !self.again.contains(&name) {
                self.again.push(name);
            }
        }
    }

    /// Begin the formatting again that waits, as far as there is room.
    fn go_on(&mut self) {
        let room = DEPTH - self.open.len();
        for name in self.again.drain(..room.min(self.again.len())) {
            self.out.push_str(&format!("<{name}>"));
            self.open.push(Element {
                name,
                went_on: true,
            });
        }
    }

    /// The start tag, rebuilt: only a link has attributes, its address and what belongs to it.
    fn write_tag(&mut self, tag: &Tag) {
        let out = &mut self.out;
        out.push('<');
        out.push_str(&tag.name);
        if tag.name == "a" {
            if let Some(href) = tag.href.as_deref().and_then(safe_href) {
                out.push_str(" href=\"");
                write_value(&href, out);
                out.push('"');
            }
            if tag
                .target
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("_blank"))
            {
                out.push_str(" target=\"_blank\"");
            }
            out.push_str(" rel=\"noopener noreferrer\"");
        }
        out.push('>');
    }
}

/// Write an attribute value the way text is written: a well-formed entity stays as it is (so a second
/// pass changes nothing), any other `&` and the markup characters are escaped.
fn write_value(value: &str, out: &mut String) {
    let chars: Vec<char> = value.chars().collect();
    let mut rest = chars.as_slice();
    while let Some((&c, after)) = rest.split_first() {
        let entity = if c == '&' { entity_len(after) } else { 0 };
        if entity > 0 {
            out.extend(&rest[..=entity]);
        } else {
            escape(c, out);
        }
        rest = &after[entity..];
    }
}

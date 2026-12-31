//! What may stand in what in rich text, for the sanitiser (`html.rs`). A browser does not keep every nesting it reads: it ends a paragraph
//! where a heading begins and a link where another link begins (HTML Standard, section 13.2.6.4.7, "in body"). The sanitiser ends the same
//! elements before it writes the tag, so a browser reads its output as it is written (issue #1542). The rules are the ones for the twenty
//! elements of the list; the self-test step `rich-text-browser` tries every element in every other one in a real
//! browser.

/// Elements that end an open paragraph.
const BLOCKS: [&str; 10] = [
    "p",
    "ul",
    "ol",
    "li",
    "h2",
    "h3",
    "h4",
    "blockquote",
    "pre",
    "hr",
];

/// An element that is open in what the sanitiser writes.
pub(super) struct Element {
    pub(super) name: String,
    /// Formatting that began again without a tag of its own in the text.
    pub(super) went_on: bool,
}

const HEADINGS: [&str; 3] = ["h2", "h3", "h4"];

/// Elements an entry of a list may stand in without ending the entry around them.
const HOLD_ENTRIES: [&str; 7] = ["ul", "ol", "blockquote", "pre", "h2", "h3", "h4"];

/// Whether an element `name` ends an open paragraph, and so is no element inside a line.
pub(super) fn ends_paragraph(name: &str) -> bool {
    BLOCKS.contains(&name)
}

/// How many of the open elements (the outermost first) stay open when an element `name` begins: the others end before it.
pub(super) fn stays_open(open: &[Element], name: &str) -> usize {
    let outermost = |wanted: &str| open.iter().position(|e| e.name == wanted);
    let ends = match name {
        "a" => outermost("a"),
        "li" => open_entry(open).or_else(|| outermost("p")),
        _ if ends_paragraph(name) => outermost("p"),
        _ => None,
    };
    let stay = ends.unwrap_or(open.len());
    let in_heading = open[..stay]
        .last()
        .is_some_and(|e| HEADINGS.contains(&e.name.as_str()));
    if in_heading && HEADINGS.contains(&name) {
        return stay - 1;
    }
    stay
}

/// Where the entry of a list is that another entry would end.
fn open_entry(open: &[Element]) -> Option<usize> {
    let at = open
        .iter()
        .rposition(|e| e.name == "li" || HOLD_ENTRIES.contains(&e.name.as_str()))?;
    (open[at].name == "li").then_some(at)
}

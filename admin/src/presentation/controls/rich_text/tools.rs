//! The toolbar of the rich text control, as data: its groups of buttons in the order they show. A button runs a browser editing
//! command on the selection (`Exec`) or opens the link form (`Link`). Each button has a name that is its tooltip and its accessible
//! name, and either a letter (for the headings), or an icon of the pinned Lucide set (bold is `letter-b`, the icon that was named `bold`).

use crate::i18n::key;

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A browser editing command, with its argument ("" for none), such as `formatBlock` with `h2`.
    Exec(&'static str, &'static str),
    /// Open the link form for the selection.
    Link,
}

/// What a button shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// A letter, given as its message key (the letter differs by language).
    Letter(&'static str),
    /// An icon of the Lucide set, by name.
    Icon(&'static str),
}

/// One button of the toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    /// The short id that the test ids of the buttons use.
    pub id: &'static str,
    /// The message key of the name (tooltip and accessible name).
    pub name: &'static str,
    pub look: Look,
    pub action: Action,
}

const BOLD: Tool = Tool { id: "bold", name: key!("controls-editor-bold"), look: Look::Icon("letter-b"), action: Action::Exec("bold", "") };
const ITALIC: Tool = Tool { id: "italic", name: key!("controls-editor-italic"), look: Look::Icon("italic"), action: Action::Exec("italic", "") };
const HEADING_2: Tool = Tool { id: "heading-2", name: key!("controls-editor-heading-2"), look: Look::Letter(key!("controls-editor-heading-2-glyph")), action: Action::Exec("formatBlock", "h2") };
const HEADING_3: Tool = Tool { id: "heading-3", name: key!("controls-editor-heading-3"), look: Look::Letter(key!("controls-editor-heading-3-glyph")), action: Action::Exec("formatBlock", "h3") };
const HEADING_4: Tool = Tool { id: "heading-4", name: key!("controls-editor-heading-4"), look: Look::Letter(key!("controls-editor-heading-4-glyph")), action: Action::Exec("formatBlock", "h4") };
const BULLETS: Tool = Tool { id: "bulleted-list", name: key!("controls-editor-bulleted-list"), look: Look::Icon("list"), action: Action::Exec("insertUnorderedList", "") };
const NUMBERED: Tool = Tool { id: "numbered-list", name: key!("controls-editor-numbered-list"), look: Look::Icon("list-ordered"), action: Action::Exec("insertOrderedList", "") };
const QUOTE: Tool = Tool { id: "quote", name: key!("controls-editor-quote"), look: Look::Icon("quote"), action: Action::Exec("formatBlock", "blockquote") };
const LINK: Tool = Tool { id: "link", name: key!("controls-editor-link"), look: Look::Icon("link"), action: Action::Link };
const CLEAR: Tool = Tool { id: "clear", name: key!("controls-editor-clear-formatting"), look: Look::Icon("eraser"), action: Action::Exec("removeFormat", "") };
const UNDO: Tool = Tool { id: "undo", name: key!("controls-editor-undo"), look: Look::Icon("undo-2"), action: Action::Exec("undo", "") };
const REDO: Tool = Tool { id: "redo", name: key!("controls-editor-redo"), look: Look::Icon("redo-2"), action: Action::Exec("redo", "") };

/// The groups of the toolbar: a rule is drawn between them.
pub const GROUPS: [&[Tool]; 5] = [
    &[BOLD, ITALIC],
    &[HEADING_2, HEADING_3, HEADING_4],
    &[BULLETS, NUMBERED, QUOTE],
    &[LINK, CLEAR],
    &[UNDO, REDO],
];

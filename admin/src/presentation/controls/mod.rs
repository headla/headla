//! The controls of the admin: how the value of a field is edited in the item form and in the live
//! preview of the data model editor (issue #1). One module per control in this folder (a file, or a
//! folder when the control has parts of its own), each with `pub static ENTRY` of a type that implements
//! `ControlView`; the list is generated from the folder (`build.rs`), so a new control is a new module.
//! The control is a setting of the field (`FieldInfo::control` with its options; the data type gives one
//! when nothing is set) and [`FieldControl`] draws the label, the help text and the editor of the entry
//! with that id. Every editor is a shared component of issue #103 or, for Markdown, rich text and code,
//! one of its own; none is a bare browser control. The form keeps every value as text (a list as JSON
//! text), so a control only has to turn its own value into text and back.

use crate::app::state::FieldInfo;
use crate::i18n::t;
use crate::presentation::shared::{unread, Ctl, Offered};
use crate::presentation::ControlView;
use dioxus::prelude::*;
use headla_core::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/controls.rs"));

/// The controls of the admin, as a registry of their own.
pub fn builtin() -> Registry<dyn ControlView> {
    Registry::new(entries())
}

/// The controls of the admin as one shared value.
pub fn shared() -> &'static Registry<dyn ControlView> {
    static SHARED: OnceLock<Registry<dyn ControlView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The view of a control; the text control for an id that is not known (a field is saved only with a
/// known one).
pub fn view(id: &str) -> &'static dyn ControlView {
    shared().get(id).unwrap_or(&text::ENTRY)
}

/// Does the control need the whole width of the form?
pub fn is_wide(control: &str) -> bool {
    view(control).wide()
}

/// What the item form (and the live preview of the data model editor) gives a control.
#[derive(Props, Clone, PartialEq)]
pub struct ControlProps {
    pub f: FieldInfo,
    pub value: String,
    pub onchange: EventHandler<String>,
    /// For a relation: the items to pick from.
    #[props(default)]
    pub options: Offered,
    #[props(default)]
    pub disabled: bool,
}

/// The help text under the box of a field: its own, else why it cannot be typed in, else the control's.
pub fn help_of(f: &FieldInfo) -> String {
    let own = f.help_text.trim();
    // A field that cannot be typed in says why, so its grey box is not a mystery (issue #341).
    if !own.is_empty() {
        own.to_string()
    } else if f.readonly {
        t!("controls-filled-in-automatically")
    } else {
        view(&f.control).help().unwrap_or_default()
    }
}

/// The editor of the field's control, with its label and help text. A relation whose choices could not be read has the same locked
/// box whichever control it has (issue #1698), so a control never draws one.
#[component]
pub fn FieldControl(props: ControlProps) -> Element {
    let ControlProps {
        f,
        value,
        onchange,
        options,
        disabled,
    } = props;
    let help = help_of(&f);
    let c = Ctl {
        label: f.title(),
        testid: format!("field-{}", f.field),
        help,
        f,
        value,
        onchange,
        options,
        disabled,
    };
    match c.options.failure() {
        Some(why) => unread(&c, why),
        None => view(&c.f.control).editor(&c),
    }
}

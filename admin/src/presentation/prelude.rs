//! The names the views of the controls use (issue #532), so a module imports them in one line and holds only what
//! makes it different.

pub use super::shared::{
    choice_opts, in_a_row, kept, labeled, list_of, list_text, sample_list, Ctl, Offered,
};
pub use super::{ControlView, Gallery};
pub use crate::app::state::FieldInfo;
pub use dioxus::prelude::*;
pub use serde_json::Value;

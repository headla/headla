//! The frame every field shares (issue #529): the props of a field's box, written once. A field writes its own props (its
//! value, what it calls on a change, its own options) inside [`field_props!`], which adds the id of the box, its test id, its
//! name for assistive technology and the disabled, read-only and invalid states. With `limits` after the name it also adds the
//! earliest and the latest value (`min`, `max`).

/// The props struct of a field: `field_props! { /// docs  pub struct DateProps limits { pub value: String, ... } }`.
macro_rules! field_props {
    ($(#[$m:meta])* pub struct $name:ident limits { $($body:tt)* }) => {
        field_props! {
            $(#[$m])*
            pub struct $name {
                $($body)*
                /// The earliest value offered (ISO text, `HH:MM` for a time; empty: none).
                #[props(default)]
                pub min: String,
                /// The latest value offered (ISO text, `HH:MM` for a time; empty: none).
                #[props(default)]
                pub max: String,
            }
        }
    };
    ($(#[$m:meta])* pub struct $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(dioxus::prelude::Props, Clone, PartialEq)]
        pub struct $name {
            $($body)*
            /// The id of the box.
            #[props(default)]
            pub id: String,
            #[props(default)]
            pub testid: String,
            /// The name assistive technology reads when no label points to the box.
            #[props(default)]
            pub aria_label: String,
            #[props(default)]
            pub disabled: bool,
            #[props(default)]
            pub readonly: bool,
            #[props(default)]
            pub invalid: bool,
        }
    };
}

pub(crate) use field_props;

/// The id of a field's box for as long as the field is on the page: the one given, else a new one that starts with `prefix`.
pub fn use_field_id(given: String, prefix: &str) -> String {
    dioxus::prelude::use_hook(move || {
        if given.is_empty() {
            crate::util::unique_id(prefix)
        } else {
            given
        }
    })
}

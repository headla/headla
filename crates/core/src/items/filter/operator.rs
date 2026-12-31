//! A filter operator (`_eq`, `_in`, `_contains`, ...): what a person reads about it and the shape of the value it takes.
//! The operators are a registry (`operators/`, one module per operator, each with `pub static ENTRY`); the
//! SQL of each is the module of the same name in `headla-db`. The filter JSON is public API, so the ids never
//! change.

use crate::registry::Entry;

/// The shape of the value that stands under an operator in a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueShape {
    /// One value, or a variable that is one.
    One,
    /// A list of values, or a variable that is a list.
    List,
    /// A list of two values: the lower and the upper bound.
    TwoBounds,
    /// `true`, or `false` for the opposite.
    TrueOrFalse,
}

impl ValueShape {
    /// What the page `docs/reference/access-rules.md` says about it.
    pub fn about(self) -> &'static str {
        match self {
            ValueShape::One => "Takes one value.",
            ValueShape::List => "Takes a list of values.",
            ValueShape::TwoBounds => {
                "Takes a list of exactly two values: the lower bound and the upper bound."
            }
            ValueShape::TrueOrFalse => "Takes `true` or `false`; `false` asks for the opposite.",
        }
    }
}

/// What a person reads about an operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperatorMeta {
    /// How it reads in a filter row: "does not equal".
    pub label: &'static str,
    /// The shape of the value it takes in a filter; a test in `headla-db` holds it to what the SQL of the operator reads.
    pub value: ValueShape,
    /// Does a filter row of the admin ask for its value (`false` for "is empty" and "is not empty", where the row writes `true`)?
    pub takes_value: bool,
    /// Is it offered in the filter row of the admin (in the order of the registry)?
    pub in_picker: bool,
    /// A whole filter that uses it, as JSON text, on the fields `status` (text), `views` (whole number) and `code` (a UUID): the page
    /// `docs/reference/access-rules.md` shows it, and a test compiles it.
    pub example: &'static str,
}

/// A filter operator.
pub trait OperatorSpec: Entry {
    fn meta(&self) -> OperatorMeta;
}

/// The entry of an operator: `operator!(id, label, order, shape of the value, takes_value, in_picker, example)`. The
/// order is where it stands in the filter row of the admin.
macro_rules! operator {
    ($id:literal, $label:literal, $order:literal, $value:ident, $takes:literal, $picker:literal, $example:literal) => {
        /// The operator.
        #[derive(Debug)]
        pub struct Op;

        pub static ENTRY: Op = Op;

        impl $crate::registry::Entry for Op {
            fn id(&self) -> &'static str {
                $id
            }

            fn order(&self) -> u16 {
                $order
            }
        }

        impl $crate::items::filter::OperatorSpec for Op {
            fn meta(&self) -> $crate::items::filter::OperatorMeta {
                $crate::items::filter::OperatorMeta {
                    label: $label,
                    value: $crate::items::filter::ValueShape::$value,
                    takes_value: $takes,
                    in_picker: $picker,
                    example: $example,
                }
            }
        }
    };
}

pub(crate) use operator;

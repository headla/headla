//! Inputs: the controls a person types into, picks with or toggles. Every one is a shared component
//! that the forms, the filters and the data model editor use; none is a bare browser control.

mod autocomplete;
mod checkbox;
mod color_input;
pub(crate) mod date_input;
mod fields;
mod file_input;
mod frame;
mod list_search;
pub mod listbox;
mod lockable_button;
mod multi_select;
mod number_input;
mod password_input;
mod pin_input;
pub(crate) mod radio;
mod required_note;
pub(crate) mod select;
mod slider;
mod switch;
mod tags_input;
mod textarea;
mod typed_input;

pub use autocomplete::Autocomplete;
pub use checkbox::{Checkbox, CheckboxGroup};
pub use color_input::{
    expected_color, parse_color, pick_step, read_recent, ColorInput, ColorPicker,
};
pub use date_input::{
    expected_date, expected_time, DateInput, DateRangeInput, DateTimeInput, TimeInput,
};
pub use fields::{title_case_options, SelectField, TextArea, TextField};
pub use file_input::FileInput;
pub use list_search::{words_match, ListSearch};
pub use listbox::Opt;
pub use lockable_button::LockableButton;
pub use multi_select::MultiSelect;
pub use number_input::{as_float, Grid, NumberInput, NumberRule};
pub use password_input::PasswordInput;
pub use pin_input::{CodeField, PinInput};
pub use radio::{RadioGroup, SegmentedControl};
pub use required_note::RequiredNote;
pub use select::Select;
pub use slider::{nine, slider_rule, RangeSlider, Slider};
pub use switch::Switch;
pub use tags_input::{tags_with_typed, TagsInput};
pub use textarea::Textarea;
pub(crate) use typed_input::{Check, TypedInput};

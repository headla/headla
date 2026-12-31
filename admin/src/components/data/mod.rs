//! Data: showing records: the data table and the badges of a status.

mod code_example;
mod code_words;
pub mod data_table;
mod date_width;
mod facts;
mod moment;
mod sortable;
mod sql_preview;
mod status;
mod text_width;

pub use code_example::ApiExampleList;
pub use code_words::CodeWords;
pub use date_width::date_width;
pub use facts::{facts_panel, load_failed, log_time, Facts};
pub use moment::MomentText;
pub use sortable::{
    in_whole, use_sortable, Axis, Config, Dropped, SortHandle, SortLive, Sortable, Start,
};
pub use sql_preview::SqlPreview;
#[cfg(test)]
pub use status::registered;
pub use status::{badge_width, label_of, register_labels, Entry, StatusBadge};
pub use text_width::{
    card_label_width, follow_fonts, heading_width, name_width, use_font_watch, words_width,
};

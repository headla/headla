//! Export the selected rows as CSV: the text (the rules of `headla_core::items::csv`, shared with the server's export), and
//! the download.

pub use crate::platform::download::download;
pub use headla_core::items::csv::csv;

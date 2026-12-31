//! The look of the admin as data: the check that every text and control pair of both themes has enough
//! contrast (WCAG 2.2 SC 1.4.3 and 1.4.11), and the theme a person chose put on the page (`apply`).

mod apply;
#[cfg(test)]
mod contrast;
mod reading;

pub use apply::{apply, from_wire, preview};
pub use reading::{apply as apply_reading, reading_of};

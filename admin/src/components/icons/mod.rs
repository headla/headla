//! Icons: the Lucide set (`lucide/`; one icon system, nothing is drawn by hand), and the logo of Headla.
//! `icon(name, size)` draws one of the icons of the admin's own chrome.

mod logo;
pub mod lucide;

pub use logo::{loader_mark, logo, logo_large};
#[cfg(test)]
pub use logo::{BEAMS, RING};
pub use lucide::icon;

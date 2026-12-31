//! Small reusable building blocks the pages are composed from, grouped by role: `inputs`, `overlays`,
//! `navigation`, `data`, `feedback` and `icons`. Nothing but this file and those folders sits directly
//! under `components/` (`crates/arch` checks it). Every component is re-exported here, so a page asks for
//! `crate::components::Select` and does not need to know the group.

mod data;
mod feedback;
pub mod icons;
mod inputs;
mod navigation;
mod overlays;

pub use data::*;
pub use feedback::*;
pub use icons::lucide;
pub use inputs::*;
pub use navigation::*;
pub use overlays::*;

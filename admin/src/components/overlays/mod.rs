//! Overlays: what opens over the page: popovers and tooltips (and where they go), dialogs and the
//! re-authentication dialog.

mod icon_tips;
mod menu;
mod modal;
mod placement;
mod popover;

pub use icon_tips::IconTips;
pub use menu::{MenuDivider, MenuLabel};
pub use modal::{dialog_keys, Confirm, Modal};
pub use placement::{focus, rect_of, Rect};
pub use popover::{Popover, PopoverButton, Tooltip};

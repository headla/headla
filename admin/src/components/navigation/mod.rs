//! Navigation: the shell around the pages, links, breadcrumbs, tabs, pagination and the head of a page.

mod breadcrumbs;
mod disclosure;
pub mod groups;
mod link;
mod page_frame;
mod page_head;
mod pagination;
mod shell;
mod tabs;
mod title_break;

pub use breadcrumbs::{Breadcrumbs, Crumb};
pub use disclosure::Disclosure;
pub use link::Link;
pub use page_frame::{PageFrame, PageKind};
pub use page_head::{Action, MenuItem, PageHead};
pub use pagination::Pagination;
pub use shell::{use_shell, Shell};
pub use tabs::Tabs;

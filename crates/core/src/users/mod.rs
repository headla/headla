//! Users: the fields of a user, their checks and the rules of a profile.

pub mod events;
pub mod language;
pub mod link;
pub mod person_name;
pub mod personal;
pub mod reading;
pub mod resources;
pub mod theme;
pub mod time_zone;
mod user;

pub use person_name::{check_person_name, split_person_name, MAX_PERSON_NAME_LEN};
pub use user::*;

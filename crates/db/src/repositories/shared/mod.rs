//! What several domains use: sealed values (the SMTP password, the two-factor secrets) and their rotation, and the row loops
//! of the repositories.

pub(crate) mod rows;
mod sealed;

pub use sealed::{rotate_sealed, Reseal, Resealed, Sealed};

//! The `auth` feature: sign-in, the first-run setup, recovery links and API tokens. Its pages, its calls of the API and what only it needs live here;
//! another feature uses it only through the names this file exports.

pub mod api;
pub mod components;
mod labels;
pub mod methods;
pub mod pages;
pub mod routes;

pub use components::landing::arrive;
pub use components::reauth::{place_of, shown, Place, Reauth};
pub use components::two_factor_offer::{finish as finish_two_factor_offer, TwoFactorOffer};
pub use labels::register as register_labels;
pub use methods::{labels as sign_in_labels, AccountMethods, SignInDemo};
pub use pages::login::Login;
pub use pages::setup::SetupPage;
pub use pages::unanswered::UnansweredPage;
pub use routes::Route;

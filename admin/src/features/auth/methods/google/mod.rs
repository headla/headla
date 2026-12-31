//! The `google` sign-in method (admin half): the "Continue with Google" button of the sign-in page and, in the account page, the
//! card that links and unlinks the provider. The flow is shared (`features/auth/components/provider_*`); this is the kind.

use super::{MethodGallery, SignInView};
use crate::i18n::t;

headla_core::registry_entry! {
    /// The view of the Google method.
    Google: "google", order 20
}

impl SignInView for Google {
    fn gallery(&self) -> MethodGallery {
        MethodGallery::redirect(
            "google",
            t!("auth-methods-google-label"),
            t!("auth-methods-google-description"),
        )
    }
}

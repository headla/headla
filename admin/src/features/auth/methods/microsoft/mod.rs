//! The `microsoft` sign-in method (admin half): the "Continue with Microsoft" button of the sign-in page and, in the account page, the
//! card that links and unlinks the provider. The flow is shared (`features/auth/components/provider_*`); this is the kind.

use super::{MethodGallery, SignInView};
use crate::i18n::t;

headla_core::registry_entry! {
    /// The view of the Microsoft method.
    Microsoft: "microsoft", order 30
}

impl SignInView for Microsoft {
    fn gallery(&self) -> MethodGallery {
        MethodGallery::redirect(
            "microsoft",
            t!("auth-methods-microsoft-label"),
            t!("auth-methods-microsoft-description"),
        )
    }
}

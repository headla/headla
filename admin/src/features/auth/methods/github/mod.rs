//! The `github` sign-in method (admin half): the "Continue with GitHub" button of the sign-in page and, in the account page, the
//! card that links and unlinks the provider. The flow is shared (`features/auth/components/provider_*`); this is the kind.

use super::{MethodGallery, SignInView};
use crate::i18n::t;

headla_core::registry_entry! {
    /// The view of the GitHub method.
    GitHub: "github", order 40
}

impl SignInView for GitHub {
    fn gallery(&self) -> MethodGallery {
        MethodGallery::redirect(
            "github",
            t!("auth-methods-github-label"),
            t!("auth-methods-github-description"),
        )
    }
}

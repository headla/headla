//! The `oidc` sign-in method (admin half): the "Continue with OpenID Connect" button of the sign-in page and, in the account page, the
//! card that links and unlinks the provider. The flow is shared (`features/auth/components/provider_*`); this is the kind.

use super::{MethodGallery, SignInView};
use crate::i18n::t;

headla_core::registry_entry! {
    /// The view of the OpenID Connect method.
    OpenIdConnect: "oidc", order 50
}

impl SignInView for OpenIdConnect {
    fn gallery(&self) -> MethodGallery {
        MethodGallery::redirect(
            "oidc",
            t!("auth-methods-oidc-label"),
            t!("auth-methods-oidc-description"),
        )
    }
}

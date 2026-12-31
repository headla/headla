//! What a sign-in provider sends back to `GET /auth/{method}/callback`, as the OpenAPI document describes it (issue #562).

/// The query a provider sends the browser back with. Only a description: `auth::handlers::providers::callback` reads it.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CallbackQueryParams {
    /// The code the provider gives for a finished sign-in; Headla trades it for the person's account.
    pub code: Option<String>,
    /// The value Headla sent with the person when the sign-in began; it must come back unchanged.
    pub state: Option<String>,
    /// Set by the provider instead of `code` when the person cancelled or the sign-in failed.
    pub error: Option<String>,
}

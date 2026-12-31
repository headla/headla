//! The shapes of the API root (`GET /`) and of `GET /server/security-events` (review of #718, #829: the handlers build these,
//! so the document and the answer cannot drift apart). The server line and the health are in `settings`.

use serde::Serialize;
use std::collections::BTreeMap;

/// `GET /` for a program: what this API is, the project's name, and where to read on. A browser is sent to the admin.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct About {
    pub name: String,
    pub project: String,
    pub links: AboutLinks,
}

/// Where the root points. It keeps no list of routes: the OpenAPI document has them (issue #1374).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AboutLinks {
    /// The address of the project line of the server.
    pub info: String,
    /// The address of the OpenAPI document.
    pub openapi: String,
}

/// How many events of each kind (`login_failed`, `rate_limited`, …) this process logged, by the kind's name.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(transparent)]
pub struct EventCounts(pub BTreeMap<String, u64>);

impl<'a> FromIterator<(&'a str, u64)> for EventCounts {
    fn from_iter<I: IntoIterator<Item = (&'a str, u64)>>(counts: I) -> Self {
        EventCounts(
            counts
                .into_iter()
                .map(|(k, n)| (k.to_string(), n))
                .collect(),
        )
    }
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;

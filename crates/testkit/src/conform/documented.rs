//! The one check the request helpers of the API tests run on every answer they read (review of #718, #829): a JSON success
//! answer fits what the OpenAPI document describes for its route and status. `headla-testkit` cannot build the document (it
//! does not depend on `headla-api`), so each test crate keeps one `static` of this type with the function that builds it,
//! and every helper of that crate (`send`, `call`, a test's own `answer` reader) calls [`Documented::check`].

use super::route::answer_misfits;
use serde_json::Value;
use std::sync::OnceLock;

/// The OpenAPI document of a test binary, built once on first use, and the check against it.
#[derive(Debug)]
pub struct Documented {
    doc: OnceLock<Value>,
    build: fn() -> Value,
}

impl Documented {
    /// A document that `build` makes the first time it is needed.
    pub const fn new(build: fn() -> Value) -> Self {
        Documented {
            doc: OnceLock::new(),
            build,
        }
    }

    /// The document.
    pub fn doc(&self) -> &Value {
        self.doc.get_or_init(self.build)
    }

    /// Fail the test when the success answer `body` of `method uri`, sent as `content_type`, is JSON and does not fit its
    /// description. An error answer (a problem) and a body that is not JSON are not checked here.
    pub fn check(
        &self,
        method: &str,
        uri: &str,
        (status, content_type): (u16, &str),
        body: &Value,
    ) {
        if !(200..300).contains(&status) || !content_type.starts_with("application/json") {
            return;
        }
        let wrong = answer_misfits(self.doc(), method, uri, status, body);
        assert!(
            wrong.is_empty(),
            "the answer does not fit the OpenAPI document:\n{}",
            wrong.join("\n")
        );
    }
}

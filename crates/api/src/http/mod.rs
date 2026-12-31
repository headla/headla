//! The HTTP plumbing every domain uses: extractors (`extract`), middleware, the problem document
//! (`problem`), replies, cookies, the client address (`edge`), the shared state and the OpenAPI description.

pub mod cookie;
pub mod deprecated;
pub mod edge;
pub(crate) mod error;
pub mod extract;
pub mod holds;
pub mod middleware;
pub mod openapi;
pub mod prelude;
pub mod problem;
pub mod reply;
pub mod routes;
pub(crate) mod state;

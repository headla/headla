//! The request body of a route the last release had: a body removed, a body that was optional and is now required, a body
//! that accepts less, or a new required body.
//!
//! Release 0.1.0 described no `requestBody` on any operation (issue #717): a route it shows without a body was undescribed,
//! not without one, so a body described for the first time may be required there. Every later release describes every body
//! the routes read, so against such a release a required body on a route that had none is a new input and breaks clients
//! (issue #816). The exemption therefore follows the release document, not a version number.

use super::{compare_content, Route};
use crate::compat::policy::Breaking;
use crate::compat::schema::{resolve, Docs, Side};
use serde_json::Value;

/// Does the document describe a request body on any operation?
fn describes_bodies(doc: &Value) -> bool {
    let items = doc.get("paths").and_then(Value::as_object).into_iter();
    items.flatten().any(|(_, item)| {
        let ops = super::METHODS.iter().filter_map(|m| item.get(*m));
        ops.into_iter().any(|op| op.get("requestBody").is_some())
    })
}

/// Is this body (or the lack of one) marked required?
fn needed(body: Option<&Value>, doc: &Value) -> bool {
    body.is_some_and(|v| resolve(doc, v).get("required") == Some(&Value::Bool(true)))
}

/// What breaks between the body of `old` in the release and the body of `new` in this branch.
pub(super) fn compare(docs: Docs, (old, new): (&Route, &Route), at: &str, out: &mut Vec<Breaking>) {
    let (a, b) = (old.op.get("requestBody"), new.op.get("requestBody"));
    let required_now = needed(b, docs.new) && !needed(a, docs.old);
    match (a, b) {
        (Some(_), None) => out.push(Breaking::new(
            format!("{at}: the request body was removed"),
            None,
        )),
        (Some(x), Some(y)) => {
            if required_now {
                out.push(Breaking::new(
                    format!("{at}: the request body is now required"),
                    None,
                ));
            }
            compare_content(docs, (x, y), Side::Request, &format!("{at}: request"), out);
        }
        (None, Some(_)) if required_now && describes_bodies(docs.old) => out.push(Breaking::new(
            format!("{at}: a new required request body"),
            None,
        )),
        _ => {}
    }
}

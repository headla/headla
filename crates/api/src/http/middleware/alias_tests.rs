//! A request that could not be read through the old keys is answered before any route names its caller (issue #1631).
//!
//! The closest test is `the_event_of_a_refused_look_up_names_the_actor` in `crates/server/tests/security_events_business.rs`, which reads the
//! log. It cannot be extended for this: the merge gate runs only the tests of this crate for `middleware::alias`.

use super::super::Actor;
use super::*;
use axum::http::StatusCode;
use axum::middleware::from_fn;
use axum::routing::get;

/// Who the security event would name after a request of `caller` that could not be read.
async fn named(caller: Caller) -> Option<String> {
    let app: Router = Router::new()
        .route("/", get(|| async { "read" }))
        .layer(from_fn(refuse_unread));
    let actor = Actor::default();
    let mut req = Request::new(Body::empty());
    req.extensions_mut().insert(actor.clone());
    req.extensions_mut()
        .insert(Unread(CoreError::forbidden(), Some(caller)));
    let answer = app.oneshot(req).await.expect("an answer");
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    actor.get()
}

#[tokio::test]
async fn the_answer_to_an_unread_request_names_its_caller() {
    let person = Caller {
        user: Some("u1".into()),
        ..Caller::anon()
    };
    let token = Caller {
        token: Some("t1".into()),
        ..Caller::anon()
    };
    assert_eq!(named(person).await.as_deref(), Some("u1"));
    assert_eq!(named(token).await.as_deref(), Some("token:t1"));
    assert_eq!(named(Caller::anon()).await.as_deref(), Some("anonymous"));
}

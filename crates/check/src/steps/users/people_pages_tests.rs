//! What the step leaves behind when its time limit drops it half-way (issue #1656): no second server and no collection.
//!
//! The closest test is `the_clean_up_runs_when_the_limit_drops_the_work_and_sees_what_the_work_made` in `wait.rs`. It cannot be extended: it
//! knows nothing of what this step makes, and this one looks at the server and at what the clean-up asks the API to remove.

use super::*;
use axum::http::{Method, StatusCode, Uri};
use axum::Json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An API that has the collection of the step and one that is not its own, and keeps the paths it was asked to remove.
async fn api(removed: Arc<Mutex<Vec<String>>>) -> (String, Serving) {
    let answer = move |method: Method, uri: Uri| async move {
        let data = match (method.as_str(), uri.path()) {
            ("POST", "/auth/login") => json!({"access_token": "a token"}),
            ("GET", "/collections") => json!([{"collection": TASKS}, {"collection": "articles"}]),
            ("DELETE", path) => {
                removed.lock().unwrap().push(path.into());
                return (StatusCode::NO_CONTENT, Json(json!(null)));
            }
            _ => return (StatusCode::NOT_FOUND, Json(json!({}))),
        };
        (StatusCode::OK, Json(json!({ "data": data })))
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(answer);
    let serving = Serving::of(async move { axum::serve(listener, app).await.unwrap() });
    (base, serving)
}

#[tokio::test]
async fn a_step_dropped_by_its_limit_leaves_no_server_and_no_collection() {
    let removed = Arc::new(Mutex::new(vec![]));
    let (base, _api) = api(removed.clone()).await;
    let (second, serving) = api(Arc::default()).await;
    let address = second.trim_start_matches("http://");
    assert!(tokio::net::TcpStream::connect(address).await.is_ok());
    let hangs = async {
        let _serving = serving;
        std::future::pending::<Result<(), String>>().await
    };
    let (target, made) = (Target::Remote(base), Made::beside(OURS));
    let limit = Duration::from_millis(50);
    let done = crate::wait::then_clean(limit, hangs, kit::clean(&target, &made)).await;
    assert_eq!(done, Err("did not finish in 1 s".to_string()));
    assert_eq!(*removed.lock().unwrap(), [format!("/collections/{TASKS}")]);
    let gone = crate::wait::until("the second server to end", Duration::from_secs(5), || async {
        tokio::net::TcpStream::connect(address).await.err()
    });
    assert!(gone.await.is_ok());
}

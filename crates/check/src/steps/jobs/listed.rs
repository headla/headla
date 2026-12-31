//! The jobs of one name as the API lists them (issues #33, #434): an error answer (a 401, a 403, a 500)
//! is an error that names the status, never an empty list, so a wait on the queue cannot pass without
//! ever having read it.

use crate::target::{Request, Response, Target};
use serde_json::Value;

/// The jobs in one answer of `GET /jobs`, or why there are none to read.
pub(crate) fn jobs_in(r: &Response) -> Result<Vec<Value>, String> {
    if !(200..300).contains(&r.status) {
        return Err(format!("the job list answered {}", r.status));
    }
    r.data()
        .as_array()
        .cloned()
        .ok_or_else(|| "the job list answered with no list".to_string())
}

/// The jobs of one name, as the API lists them.
pub(crate) async fn jobs_of(t: &Target, admin: &str, name: &str) -> Result<Vec<Value>, String> {
    let r = t
        .call(Request::new("GET", &format!("/jobs?name={name}&limit=100")).token(Some(admin)))
        .await;
    jobs_in(&r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(status: u16, body: Value) -> Response {
        Response {
            status,
            cors: String::new(),
            content_type: "application/json".into(),
            text: body.to_string(),
            bytes: vec![],
            body: Some(body),
            headers: vec![],
        }
    }

    // The closest existing tests are `only_queued_and_running_jobs_count_as_unfinished` and its neighbour in
    // the old `workers.rs`: they covered the job states of a list already read, not how the list is read from
    // an answer, and that file is gone with `settled` (issue #434), so there is nothing left to extend.
    #[test]
    fn the_jobs_of_a_good_answer_are_read() {
        let r = answer(200, json!({"data": [{"state": "done"}]}));
        assert_eq!(jobs_in(&r), Ok(vec![json!({"state": "done"})]));
    }

    #[test]
    fn an_error_answer_is_an_error_not_an_empty_list() {
        for status in [401, 403, 500] {
            let r = answer(status, json!({"errors": [{"message": "no"}]}));
            assert_eq!(jobs_in(&r), Err(format!("the job list answered {status}")));
        }
    }

    #[test]
    fn a_good_answer_without_a_list_is_an_error() {
        let r = answer(200, json!({"data": null}));
        assert_eq!(jobs_in(&r), Err("the job list answered with no list".into()));
    }
}

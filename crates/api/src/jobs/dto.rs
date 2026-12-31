//! Job DTOs: a job as the API shows it, the counts and the list's filter.

use crate::http::error::ApiResult;
use headla_core::{JobFilter, JobInfo, JobStats, Query};
use headla_wire::jobs as wire;
use serde_json::Value;

/// The filters of `GET /jobs` as the OpenAPI document describes them. Only a description: [`job_filter`] reads them.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct JobQueryParams {
    /// Only the jobs in this state.
    #[param(inline)]
    pub state: Option<JobState>,
    /// Only the jobs of this kind, by its name.
    pub name: Option<String>,
}

/// One of the states of a job ([`headla_core::JOB_STATES`]).
#[derive(Debug)]
pub struct JobState;

impl utoipa::PartialSchema for JobState {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        crate::http::openapi::words(&headla_core::JOB_STATES, "The state of a job")
    }
}

impl utoipa::ToSchema for JobState {}

/// Jobs a page holds unless `limit` says otherwise.
const DEFAULT_PAGE: i64 = 25;

/// A job as the API shows it: the wire shape of `headla-wire`.
pub fn job_wire(j: &JobInfo) -> wire::Job {
    wire::Job {
        id: j.id.clone(),
        name: j.name.clone(),
        version: j.version,
        state: j.state.clone(),
        attempts: j.attempts,
        max_attempts: j.max_attempts,
        run_at: j.run_at.clone(),
        done_at: j.done_at.clone(),
        error: j.error.clone(),
        payload: j.payload.clone(),
    }
}

pub fn job_json(j: &JobInfo) -> Value {
    serde_json::to_value(job_wire(j)).unwrap_or(Value::Null)
}

pub fn stats_json(s: &JobStats) -> Value {
    let wire = wire::Stats {
        queued: s.queued,
        running: s.running,
        failed: s.failed,
        cancelled: s.cancelled,
        done_24h: s.done_24h,
        failed_24h: s.failed_24h,
        failure_percent: s.failure_percent(),
    };
    serde_json::to_value(wire).unwrap_or(Value::Null)
}

/// `state` and `name` from the query string, paging from the items query (`limit`, `page`, `offset`). `offset` wins;
/// `page` counts in pages of this list's limit, by the items list's rule ([`Query::effective_offset`]: from 1, 0 is
/// read as 1). An offset that does not fit the database's OFFSET is `INVALID_QUERY_PARAMETER` (issue #818).
pub fn job_filter(q: &Query, pairs: &[(String, String)]) -> ApiResult<JobFilter> {
    let find = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let limit = if find("limit").is_some() && q.limit > 0 {
        q.limit
    } else {
        q.max_limit.at_most(DEFAULT_PAGE)
    };
    let paging = Query {
        limit,
        page: q.page.filter(|_| find("offset").is_none()),
        offset: q.offset,
        ..Query::default()
    };
    Ok(JobFilter {
        state: find("state"),
        name: find("name"),
        limit,
        offset: paging.effective_offset()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::error::ApiError;
    use headla_core::ApiError as CoreError;
    use serde_json::json;

    use crate::http::extract::pairs;

    #[test]
    fn the_filter_reads_state_name_and_paging() {
        let p = pairs("state=failed&name=%20webhook.send%20&limit=10&page=2");
        let q = Query::parse(&p).unwrap_or_default();
        let f = job_filter(&q, &p).unwrap_or_default();
        assert_eq!(f.state.as_deref(), Some("failed"));
        assert_eq!(f.name.as_deref(), Some("webhook.send"));
        assert_eq!((f.limit, f.offset), (10, 10));
        let p = pairs("page=3");
        let f = job_filter(&Query::parse(&p).unwrap_or_default(), &p).unwrap_or_default();
        assert_eq!(
            (f.limit, f.offset),
            (DEFAULT_PAGE, 2 * DEFAULT_PAGE),
            "pages of the default size"
        );
        // Issue #808: the jobs list reads `page=0` as page 1, by the same rule as the items list.
        for page in ["0", "1"] {
            let p = pairs(&format!("limit=10&page={page}"));
            let f = job_filter(&Query::parse(&p).unwrap_or_default(), &p).unwrap_or_default();
            assert_eq!((f.limit, f.offset), (10, 0), "page={page}");
        }
        // `offset` wins over `page`.
        let p = pairs("limit=10&page=3&offset=5");
        let f = job_filter(&Query::parse(&p).unwrap_or_default(), &p).unwrap_or_default();
        assert_eq!((f.limit, f.offset), (10, 5), "offset wins");
    }

    /// Issue #818: a page or offset that does not fit the database's signed 64-bit OFFSET is refused with
    /// `INVALID_QUERY_PARAMETER`, never wrapped, panicked on or read past the end. With `limit=0` or `limit=-1` the
    /// parser lets any page through (no positive limit to count it in), but the jobs list counts it in pages of 25.
    #[test]
    fn a_page_or_offset_too_large_is_refused() {
        let refused = |query: &str, page: Option<usize>| {
            let p = pairs(query);
            let mut q = Query::parse(&p).unwrap_or_default();
            q.page = page.or(q.page);
            matches!(
                job_filter(&q, &p),
                Err(ApiError(CoreError::InvalidQuery(_)))
            )
        };
        assert!(refused("page=9223372036854775807&limit=0", None));
        assert!(refused("page=9223372036854775807&limit=-1", None));
        // The parser refuses such a page with a positive limit, so the query is built here.
        assert!(refused("limit=10&page=2", Some(usize::MAX)));
        // `offset` wins over `page`, so its own size is what counts.
        assert!(refused("offset=9223372036854775808&page=1&limit=10", None));
        let p = pairs(&format!("offset={}", i64::MAX));
        let last = job_filter(&Query::parse(&p).unwrap_or_default(), &p).map(|f| f.offset);
        assert_eq!(last.ok(), Some(i64::MAX), "the largest offset that fits");
    }

    #[test]
    fn an_empty_filter_gets_the_default_page_and_empty_values_are_none() {
        let p = pairs("state=&name=%20%20");
        let f = job_filter(&Query::parse(&p).unwrap_or_default(), &p).unwrap_or_default();
        assert_eq!(
            (f.state, f.name, f.limit, f.offset),
            (None, None, DEFAULT_PAGE, 0)
        );
    }

    #[test]
    fn a_job_shows_its_payload_and_error() {
        let job = JobInfo {
            id: "j1".into(),
            name: "x.y".into(),
            version: 2,
            state: "failed".into(),
            attempts: 3,
            max_attempts: 3,
            run_at: "t".into(),
            done_at: None,
            error: Some("boom".into()),
            payload: json!({"a": 1}),
        };
        let v = job_json(&job);
        assert_eq!(
            (
                v["state"].clone(),
                v["error"].clone(),
                v["payload"]["a"].clone()
            ),
            (json!("failed"), json!("boom"), json!(1))
        );
        assert_eq!(
            stats_json(&JobStats::default())["failure_percent"],
            Value::Null
        );
    }

    #[test]
    fn the_answers_are_the_recorded_ones() {
        let job = JobInfo {
            id: "j1".into(),
            name: "webhook.send".into(),
            version: 1,
            state: "failed".into(),
            attempts: 3,
            max_attempts: 5,
            run_at: "2026-11-25T10:00:00+00:00".into(),
            done_at: Some("2026-11-25T10:05:00+00:00".into()),
            error: Some("boom".into()),
            payload: json!({"url": "https://example.org"}),
        };
        let stats = JobStats {
            queued: 2,
            running: 1,
            failed: 3,
            cancelled: 4,
            done_24h: 7,
            failed_24h: 1,
        };
        assert_eq!(job_json(&job).to_string(), "{\"id\":\"j1\",\"name\":\"webhook.send\",\"version\":1,\"state\":\"failed\",\"attempts\":3,\"max_attempts\":5,\"run_at\":\"2026-11-25T10:00:00+00:00\",\"done_at\":\"2026-11-25T10:05:00+00:00\",\"error\":\"boom\",\"payload\":{\"url\":\"https://example.org\"}}");
        assert_eq!(stats_json(&stats).to_string(), "{\"queued\":2,\"running\":1,\"failed\":3,\"cancelled\":4,\"done_24h\":7,\"failed_24h\":1,\"failure_percent\":12.5}");
        assert_eq!(stats_json(&JobStats::default()).to_string(), "{\"queued\":0,\"running\":0,\"failed\":0,\"cancelled\":0,\"done_24h\":0,\"failed_24h\":0,\"failure_percent\":null}");
    }
}

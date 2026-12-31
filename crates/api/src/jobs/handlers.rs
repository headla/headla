//! `/jobs`: the background job queue as the Jobs page shows it: a filtered list,
//! the counts, one job, and the actions retry and cancel.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ItemQuery, RawQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::jobs::dto::{job_filter, job_json, stats_json};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::Router;
use serde_json::json;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route("/stats", get(stats))
        .route("/{id}", get(read))
        .route("/{id}/retry", post(retry))
        .route("/{id}/cancel", post(cancel))
}

#[utoipa::path(get, path = "/jobs", tag = "jobs", params(crate::http::openapi::PageParams, crate::jobs::dto::JobQueryParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Listed<headla_wire::jobs::Job>, description = "Jobs, newest first, filtered by `state` (queued, running, done, failed, cancelled) and `name`, paged with `limit` (25 when left out) and `page` or `offset`; `count.matching` is how many match")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Reply> {
    let (jobs, total) = s.services.jobs.list(job_filter(&q, &pairs)?, &acc).await?;
    let data: Vec<_> = jobs.iter().map(job_json).collect();
    Ok(Reply::WithCount(json!(data), json!({"matching": total})))
}

#[utoipa::path(get, path = "/jobs/stats", tag = "jobs", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::jobs::Stats>, description = "How many jobs are queued, running, failed and cancelled, and how many finished or failed in the last 24 hours")))]
pub async fn stats(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    Ok(Reply::data(stats_json(&s.services.jobs.stats(&acc).await?)))
}

#[utoipa::path(get, path = "/jobs/{id}", tag = "jobs", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::jobs::Job>, description = "One job with its payload, attempts and error"), (status = 404, description = "No such job")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    job_reply(&s.services.jobs.get(&id, &acc).await?)
}

#[utoipa::path(post, path = "/jobs/{id}/retry", tag = "jobs", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::jobs::Job>, description = "The job, queued again with all its runs"), (status = 409, description = "The job is not failed or cancelled")))]
pub async fn retry(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    job_reply(&s.services.jobs.retry(&id, &acc).await?)
}

#[utoipa::path(post, path = "/jobs/{id}/cancel", tag = "jobs", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::jobs::Job>, description = "The cancelled job"), (status = 409, description = "The job has started or is finished")))]
pub async fn cancel(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    job_reply(&s.services.jobs.cancel(&id, &acc).await?)
}

/// One job as the answer shows it.
fn job_reply(job: &headla_core::JobInfo) -> ApiResult<Reply> {
    Ok(Reply::data(job_json(job)))
}

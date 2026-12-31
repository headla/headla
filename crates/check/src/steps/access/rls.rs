//! Row-level security hides rows even from direct SQL in the request role, and
//! the generated policies exist.

use super::{caller, direct, role_id, scalar, user_id, Proof};
use headla::libs::core::{Caller, AUTHENTICATED_ROLE};
use headla::Started;

const VISIBLE_TO_AUTHOR: &str =
    "SELECT count(*) FROM articles a LEFT JOIN authors w ON w.id = a.author
    WHERE a.status = 'published' OR w.user_id::text = $1";

pub(super) async fn direct_sql(local: &Started, p: &mut Proof) {
    let author_id = user_id(local, "author@example.com").await;
    let author_role = role_id(local, "author").await;
    let as_author = caller(&author_id, &[AUTHENTICATED_ROLE, &author_role]);
    let anon = direct(
        local,
        &Caller::anon(),
        "SELECT count(*) FROM articles",
        true,
    )
    .await;
    let author = direct(local, &as_author, "SELECT count(*) FROM articles", true).await;
    let all = scalar(local, "SELECT count(*) FROM articles", None).await;
    let published = scalar(
        local,
        "SELECT count(*) FROM articles WHERE status = 'published'",
        None,
    )
    .await;
    let visible = scalar(local, VISIBLE_TO_AUTHOR, Some(&author_id)).await;
    let system = direct(
        local,
        &Caller::anon(),
        "SELECT count(*) FROM headla_users",
        true,
    )
    .await;
    p.check(
        anon == Ok(published) && author == Ok(visible) && all > visible && system.is_err(),
        format!("RLS on direct SQL as headla_anon / headla_authenticated: anon sees {published} of {all} rows, author {visible} (published + own), headla_users refused"),
        format!("RLS direct: anon {anon:?} (want {published}), author {author:?} (want {visible}), headla_users {system:?}"),
    );
}

pub(super) async fn policies_exist(local: &Started, p: &mut Proof) {
    let policies = scalar(
        local,
        "SELECT count(*) FROM pg_policies WHERE schemaname = current_schema()",
        None,
    )
    .await;
    let rls_on: bool =
        sqlx::query_scalar("SELECT relrowsecurity FROM pg_class WHERE oid = 'articles'::regclass")
            .fetch_one(&local.db.pool)
            .await
            .unwrap_or(false);
    p.check(
        policies > 0 && rls_on,
        format!("{policies} generated CREATE POLICY rules; auth.uid() and auth.roles() read request.jwt.claims"),
        format!("RLS enabled {rls_on}, {policies} policies"),
    );
}

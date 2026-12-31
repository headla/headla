//! Access-control proofs: casbin grants (deny beats allow), PostgreSQL
//! row-level security on direct SQL, CHECK expressions, column grants and
//! what anonymous callers see.


use crate::report::Report;
use crate::target::Target;
use headla::libs::core::Caller;
use headla::Started;
use sqlx::{AssertSqlSafe, Postgres};

/// Proofs that passed, and what failed.
#[derive(Default)]
pub(super) struct Proof {
    pub passed: Vec<String>,
    pub failed: Vec<String>,
}

impl Proof {
    pub fn check(&mut self, ok: bool, passed: String, failed: String) {
        if ok {
            self.passed.push(passed);
        } else {
            self.failed.push(failed);
        }
    }
}

/// The id of the role with this key (the demo roles are found by their keys, issue #282).
pub(super) async fn role_id(local: &Started, key: &str) -> String {
    sqlx::query_scalar::<Postgres, String>("SELECT id FROM headla_roles WHERE key = $1")
        .bind(key)
        .fetch_optional(&local.db.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub(super) async fn user_id(local: &Started, email: &str) -> String {
    sqlx::query_scalar::<Postgres, String>("SELECT id FROM headla_users WHERE email = $1")
        .bind(email)
        .fetch_optional(&local.db.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Fixed check SQL inside a request transaction (claims set, database role
/// switched); always rolled back. Returns a count, or the rows affected.
pub(super) async fn direct(
    local: &Started,
    caller: &Caller,
    sql: &'static str,
    count: bool,
) -> Result<i64, String> {
    let mut tx = local
        .db
        .request_tx(caller)
        .await
        .map_err(|e| e.to_string())?;
    let r = if count {
        sqlx::query_scalar::<Postgres, i64>(AssertSqlSafe(sql))
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| e.to_string())
    } else {
        sqlx::query(AssertSqlSafe(sql))
            .execute(&mut *tx)
            .await
            .map(|d| d.rows_affected() as i64)
            .map_err(|e| e.to_string())
    };
    let _ = tx.rollback().await;
    r
}

/// A count as the connection user, with an optional bound text parameter.
pub(super) async fn scalar(local: &Started, sql: &'static str, bind: Option<&str>) -> i64 {
    let mut q = sqlx::query_scalar::<Postgres, i64>(sql);
    if let Some(b) = bind {
        q = q.bind(b.to_string());
    }
    q.fetch_one(&local.db.pool).await.unwrap_or(-1)
}

pub(super) fn caller(user: &str, roles: &[&str]) -> Caller {
    Caller {
        user: Some(user.to_string()),
        roles: roles.iter().map(|r| r.to_string()).collect(),
        superuser: false,
        ip: None,
        request: None,
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    }
}

pub async fn check(t: &Target, local: &Started, r: &mut Report) {
    let admin = t.admin().await;
    let author = t.login("author@example.com", crate::password::demo()).await;
    let editor = t.login("editor@example.com", crate::password::demo()).await;
    let (Some(admin), Some(author), Some(_)) = (admin, author, editor) else {
        r.record(
            "access",
            false,
            "could not sign in as admin, editor and author",
        );
        return;
    };
    let mut p = Proof::default();
    deny::deny_beats_allow(t, local, &admin, &mut p).await;
    rls::direct_sql(local, &mut p).await;
    writes::check_blocks_foreign_rows(t, local, &admin, &author, &mut p).await;
    columns::column_grants(t, &admin, &mut p).await;
    columns::anon_sees_published(t, local, &mut p).await;
    rls::policies_exist(local, &mut p).await;
    let ok = p.failed.is_empty();
    r.record(
        "access",
        ok,
        if ok {
            p.passed.join("; ")
        } else {
            p.failed.join("; ")
        },
    );
}

/// The step of this file: the access-control proofs (it runs in the process of the server).
pub const STEPS: &[super::StepInfo] = &[super::StepInfo::local("access", 570)];


include!(concat!(env!("OUT_DIR"), "/steps_access.rs"));

//! The connections of callers who are not signed in (issue #1861; OWASP ASVS 5.0.0 V15.2.2). Everybody may send a visitor's queries, and as
//! many as they like, so visitors have a few connections of their own: when their slow queries hold all of these, other visitors wait, and
//! nobody else does. A pool of its own keeps count also of a query whose client went away: PostgreSQL goes on with it, and its connection
//! stays taken until it ends, which a count of the open requests would miss.
//!
//!
//! What signs a person in has connections beside those (issue #1924), so the slow queries of visitors keep nobody from signing in, and many
//! sign-ins at once keep nobody else waiting.
//!
//! The API says whose work it runs ([`for_caller`], [`caller_is`]), and [`Pools`] gives every statement of it a connection of its caller. A task
//! that such work starts (`tokio::spawn`) belongs to no caller, unless it says so itself
//! ([`for_same_caller`]).

use futures::future::BoxFuture;
use futures::stream::BoxStream;
use sqlx::postgres::{PgQueryResult, PgRow, PgStatement, PgTypeInfo};
use sqlx::{Describe, Either, Error, Execute, Executor, PgPool, Postgres, SqlStr};
use std::cell::Cell;
use std::future::Future;
use std::ops::Deref;
use std::time::Duration;

/// The connections of the visitors, beside those of everybody else ([`crate::POOL_SIZE`]). With [`SIGN_IN_POOL_SIZE`] they are half as many.
pub const VISITOR_POOL_SIZE: u32 = 2;

/// The connections kept for signing in. Their statements are short, so two serve many sign-ins; with one, a single renewal that waits for a
/// locked session would keep everybody else out.
pub const SIGN_IN_POOL_SIZE: u32 = 2;

/// How long one statement of a caller who is not signed in may take, unless the limit of every request is shorter.
pub const VISITOR_LIMIT: Duration = Duration::from_secs(10);

/// Whose work runs, which decides the connections it takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Whose {
    /// A signed-in caller's, or Headla's own.
    #[default]
    Person,
    /// A caller's who is not signed in.
    Visitor,
    /// It signs somebody in, whoever they turn out to be.
    SignIn,
}

tokio::task_local! {
    /// Whose work runs. Not set outside a request, which is Headla's own work.
    static WHOSE: Cell<Whose>;
}

/// Run `work` as that of `whose`, until [`caller_is`] says something else.
pub async fn for_caller<F: Future>(whose: Whose, work: F) -> F::Output {
    WHOSE.scope(Cell::new(whose), work).await
}

/// `work` as that of the caller whose work runs now: for a task (`tokio::spawn`), which else belongs to no caller.
pub fn for_same_caller<F: Future>(work: F) -> impl Future<Output = F::Output> {
    for_caller(whose_work(), work)
}

/// From now on the running work is that of a `visitor`, or of a person. A sign-in stays one, and work outside [`for_caller`] Headla's own.
pub fn caller_is(visitor: bool) {
    let known = if visitor {
        Whose::Visitor
    } else {
        Whose::Person
    };
    let _ = WHOSE.try_with(|now| {
        if now.get() != Whose::SignIn {
            now.set(known);
        }
    });
}

/// Whose work runs now?
pub(crate) fn whose_work() -> Whose {
    WHOSE.try_with(Cell::get).unwrap_or_default()
}

/// The connections of a project. It is used like one pool: whatever takes a connection of it gets one of the pool of the running work, so a
/// repository needs to know nothing of visitors.
#[derive(Clone, Debug)]
pub struct Pools {
    /// The connections of signed-in callers and of Headla's own work.
    pub others: PgPool,
    /// The connections of callers who are not signed in.
    pub visitors: PgPool,
    /// The connections kept for signing in.
    pub sign_in: PgPool,
}

impl Pools {
    /// Close every connection.
    pub async fn close(&self) {
        self.visitors.close().await;
        self.sign_in.close().await;
        self.others.close().await;
    }
}

impl Deref for Pools {
    type Target = PgPool;

    fn deref(&self) -> &PgPool {
        match whose_work() {
            Whose::Person => &self.others,
            Whose::Visitor => &self.visitors,
            Whose::SignIn => &self.sign_in,
        }
    }
}

/// `Deref` does not reach where a query takes "something that runs statements", so that is said here: the pool of the running work does.
impl<'p> Executor<'p> for &'p Pools {
    type Database = Postgres;

    fn fetch_many<'e, 'q: 'e, E>(
        self,
        query: E,
    ) -> BoxStream<'e, Result<Either<PgQueryResult, PgRow>, Error>>
    where
        'p: 'e,
        E: 'q + Execute<'q, Postgres>,
    {
        (**self).fetch_many(query)
    }

    fn fetch_optional<'e, 'q: 'e, E>(self, query: E) -> BoxFuture<'e, Result<Option<PgRow>, Error>>
    where
        'p: 'e,
        E: 'q + Execute<'q, Postgres>,
    {
        (**self).fetch_optional(query)
    }

    fn prepare_with<'e>(
        self,
        sql: SqlStr,
        parameters: &'e [PgTypeInfo],
    ) -> BoxFuture<'e, Result<PgStatement, Error>>
    where
        'p: 'e,
    {
        (**self).prepare_with(sql, parameters)
    }

    fn describe<'e>(self, sql: SqlStr) -> BoxFuture<'e, Result<Describe<Postgres>, Error>>
    where
        'p: 'e,
    {
        (**self).describe(sql)
    }
}

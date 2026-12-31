//! The registry: which handler runs which job. One queue carries every kind of
//! job; the envelope's name picks the handler.

use crate::job::{Envelope, Job, JobContext, JobError};
use futures::future::BoxFuture;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

type Handler =
    Arc<dyn Fn(Envelope, JobContext) -> BoxFuture<'static, Result<(), JobError>> + Send + Sync>;

struct Entry {
    max_attempts: u32,
    handler: Handler,
}

/// Handlers by job name.
#[derive(Default)]
pub struct Registry {
    entries: HashMap<&'static str, Entry>,
}

impl std::fmt::Debug for Registry {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry").finish_non_exhaustive()
    }
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// Run `handler` for jobs of type `J`. The handler owns what it needs (a
    /// service, a client) by capturing it.
    pub fn on<J, F, Fut>(mut self, handler: F) -> Registry
    where
        J: Job,
        F: Fn(J, JobContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), JobError>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        let run: Handler = Arc::new(move |env: Envelope, ctx: JobContext| {
            let handler = handler.clone();
            Box::pin(async move { handler(env.decode::<J>()?, ctx).await })
        });
        self.entries.insert(
            J::NAME,
            Entry {
                max_attempts: J::MAX_ATTEMPTS.max(1),
                handler: run,
            },
        );
        self
    }

    /// How many runs jobs of this name get; None when no handler is registered.
    pub fn max_attempts(&self, name: &str) -> Option<u32> {
        self.entries.get(name).map(|e| e.max_attempts)
    }

    /// The names that have a handler, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self.entries.keys().copied().collect();
        names.sort_unstable();
        names
    }

    /// Run the handler of `env`'s name. A name with no handler is fatal: this
    /// build can't run it, and waiting will not change that.
    pub async fn dispatch(&self, env: Envelope, ctx: JobContext) -> Result<(), JobError> {
        match self.entries.get(env.name.as_str()) {
            Some(entry) => (entry.handler)(env, ctx).await,
            None => Err(JobError::fatal(format!(
                "no handler is registered for job {}",
                env.name
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Serialize, Deserialize)]
    struct Add {
        n: u32,
    }
    impl Job for Add {
        const NAME: &'static str = "test.add";
        const MAX_ATTEMPTS: u32 = 3;
    }

    fn ctx() -> JobContext {
        JobContext {
            id: "j1".into(),
            attempt: 1,
            max_attempts: 3,
            worker: "w".into(),
        }
    }

    #[tokio::test]
    async fn a_job_reaches_the_handler_of_its_name_with_its_payload() {
        let total = Arc::new(AtomicU32::new(0));
        let sum = total.clone();
        let registry = Registry::new().on::<Add, _, _>(move |job, _| {
            let sum = sum.clone();
            async move {
                sum.fetch_add(job.n, Ordering::SeqCst);
                Ok(())
            }
        });
        let env = Envelope::of(&Add { n: 4 }).unwrap_or(Envelope {
            name: String::new(),
            version: 0,
            payload: serde_json::Value::Null,
        });
        assert_eq!(registry.dispatch(env, ctx()).await, Ok(()));
        assert_eq!(total.load(Ordering::SeqCst), 4);
        assert_eq!(registry.max_attempts("test.add"), Some(3));
        assert_eq!(registry.names(), vec!["test.add"]);
    }

    #[tokio::test]
    async fn a_job_without_a_handler_is_fatal_and_a_failing_handler_says_why() {
        let registry =
            Registry::new().on::<Add, _, _>(|_, _| async { Err(JobError::retry("down")) });
        let unknown = Envelope {
            name: "nobody.handles.this".into(),
            version: 1,
            payload: serde_json::Value::Null,
        };
        assert!(matches!(
            registry.dispatch(unknown, ctx()).await,
            Err(JobError::Fatal(_))
        ));
        let add = Envelope {
            name: "test.add".into(),
            version: 1,
            payload: serde_json::json!({"n": 1}),
        };
        assert_eq!(
            registry.dispatch(add, ctx()).await,
            Err(JobError::Retry("down".into()))
        );
        assert_eq!(registry.max_attempts("nope"), None);
    }
}

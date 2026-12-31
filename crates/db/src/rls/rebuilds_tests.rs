//! Which rebuild answers for which call (issue #1680). The closest tests are those of `crates/db/tests/policy_rebuilds.rs`, with real rebuilds;
//! they cannot be extended, because a real one does not tell how many ran.

use super::*;
use headla_core::ApiError;
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

/// Rebuilds that end when `go` lets them; the first one fails when `fails`, and the others answer their number.
#[derive(Clone)]
struct Run {
    rebuilds: Rebuilds,
    ran: Arc<AtomicU64>,
    go: Arc<Semaphore>,
    fails: bool,
}

impl Run {
    fn new(fails: bool) -> Run {
        Run {
            rebuilds: Rebuilds::default(),
            ran: Arc::default(),
            go: Arc::new(Semaphore::new(0)),
            fails,
        }
    }

    /// Ask for a rebuild and let it come as far as it can.
    async fn ask(&self) -> JoinHandle<ApiResult<Vec<String>>> {
        let run = self.clone();
        let asked = tokio::spawn(async move {
            let rebuild = || async {
                let number = run.ran.fetch_add(1, Ordering::SeqCst) + 1;
                run.go.acquire().await.unwrap().forget();
                match run.fails && number == 1 {
                    true => Err(ApiError::internal("no table")),
                    false => Ok(vec![number.to_string()]),
                }
            };
            run.rebuilds.share(rebuild).await
        });
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        asked
    }

    /// The answers when a first rebuild runs while three more are asked for, then that of one asked for afterwards; and how many ran.
    async fn answers(&self) -> (Vec<ApiResult<Vec<String>>>, u64) {
        let mut asked = vec![];
        for _ in 0..4 {
            asked.push(self.ask().await);
        }
        assert_eq!(self.ran.load(Ordering::SeqCst), 1, "one at a time");
        self.go.add_permits(9);
        let mut answers = vec![];
        for one in asked {
            answers.push(one.await.unwrap());
        }
        answers.push(self.ask().await.await.unwrap());
        (answers, self.ran.load(Ordering::SeqCst))
    }
}

fn skipped(number: u64) -> ApiResult<Vec<String>> {
    Ok(vec![number.to_string()])
}

#[tokio::test]
async fn one_rebuild_answers_for_all_that_were_asked_for_before_it_began() {
    let (answers, ran) = Run::new(false).answers().await;
    let want = [1, 2, 2, 2, 3].map(skipped);
    assert_eq!(
        answers, want,
        "not the one under way, which can have read before"
    );
    assert_eq!(ran, 3);
}

#[tokio::test]
async fn a_rebuild_that_failed_answers_for_nobody_else() {
    let (answers, ran) = Run::new(true).answers().await;
    assert!(answers[0].is_err());
    assert_eq!(answers[1..], [2, 2, 2, 3].map(skipped));
    assert_eq!(ran, 3);
}

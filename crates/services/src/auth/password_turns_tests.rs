//! Only a few passwords are hashed at the same time (issue #1492; OWASP ASVS 5.0.0 V15.2.2).
//!
//! The closest tests are those of `files/turns_tests.rs`, which take the turns of pictures by hand: no work runs in them, no
//! turn is waited for with a limit, and none of them signs in, so they cannot be extended with these cases.

use super::*;
use crate::auth::reauth::{Need, Proof, Reauth};
use crate::auth::twofactor::support::{enrolled, forget_step, now_code, with_ann, PASSWORD};
use crate::testing::{from, with_people};
use headla_db::Purpose;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use tokio::time::{timeout, Instant};

pub(super) const BUSY: ApiError = ApiError::Busy(10);
/// More tries than any counter of a person lets through.
pub(super) const TRIES: u32 = PER_EMAIL.free + 3;

pub(super) fn turns(n: usize) -> Arc<Semaphore> {
    Arc::new(Semaphore::new(n))
}

/// What `call` answers while other work holds every turn. The clock is the test's own, so the wait takes no time.
async fn while_full<T>(call: impl Future<Output = T>) -> T {
    let turns = turns(1);
    let _held = turns.clone().acquire_owned().await;
    tokio::time::pause();
    let answer = OWN_TURNS.scope(turns, call).await;
    tokio::time::resume();
    answer
}

#[test]
fn as_many_passwords_as_cores_and_at_most_eight() {
    let allowed = [0, 1, 2, 7, 8, 9, 64].map(at_once);
    assert_eq!(allowed, [1, 1, 2, 7, 8, 8, 8]);
}

#[tokio::test]
async fn the_server_has_no_more_turns_than_that() {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let all = u32::try_from(cores.min(8)).expect("a small number");
    // With fewer turns this would wait for ever, and the other tests behind it.
    let held = timeout(LONGEST_WAIT / 2, TURNS.clone().acquire_many_owned(all)).await;
    assert!(matches!(held, Ok(Ok(_))), "fewer than {all} turns");
    assert_eq!(TURNS.available_permits(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn many_checks_at_once_never_run_more_than_the_limit_together() {
    let turns = turns(3);
    let (running, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let checks = (0..24).map(|_| {
        let (running, most) = (running.clone(), most.clone());
        in_turn_of(&turns, move || {
            most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            running.fetch_sub(1, Ordering::SeqCst);
        })
    });
    let answers = futures::future::join_all(checks).await;
    assert!(answers.iter().all(Result::is_ok), "{answers:?}");
    assert_eq!(most.load(Ordering::SeqCst), 3);
    assert_eq!(turns.available_permits(), 3, "every turn is free again");
}

#[tokio::test]
async fn work_that_waits_ten_seconds_for_its_turn_is_told_that_the_server_is_busy() {
    let hash = hash_password("one").await.expect("a hash");
    while_full(async {
        let started = Instant::now();
        assert_eq!(hash_password("one").await, Err(BUSY));
        assert_eq!(started.elapsed().as_secs(), 10);
        assert_eq!(verify_password("one", &hash).await, Err(BUSY));
        assert_eq!(started.elapsed().as_secs(), 20);
    })
    .await;
}

#[tokio::test]
async fn work_that_panics_is_a_fault_and_frees_its_turn() {
    let turns = turns(1);
    let failed = in_turn_of(&turns, || panic!("on purpose")).await;
    assert!(matches!(failed, Err::<(), _>(ApiError::Internal(_))));
    assert_eq!(turns.available_permits(), 1);
}

#[tokio::test]
async fn a_request_that_is_given_up_frees_its_turn_only_when_its_work_ends() {
    let turns = turns(1);
    let (started, begun) = mpsc::channel();
    let (finish, finished) = mpsc::channel::<()>();
    let request = in_turn_of(&turns, move || {
        let _ = started.send(());
        let _ = finished.recv_timeout(Duration::from_secs(30));
    });
    let given_up = timeout(Duration::from_millis(50), request).await;
    assert!(given_up.is_err(), "the work still runs");
    let begun = tokio::task::spawn_blocking(move || begun.recv_timeout(Duration::from_secs(30)));
    assert_eq!(begun.await.expect("a thread"), Ok(()));
    assert_eq!(turns.available_permits(), 0, "the work holds the turn");
    finish.send(()).expect("the work waits");
    let next = timeout(Duration::from_secs(30), turns.acquire()).await;
    assert!(matches!(next, Ok(Ok(_))), "the turn is free again");
}

#[tokio::test]
async fn a_sign_in_that_waits_too_long_answers_alike_for_every_email_and_counts_nowhere() {
    let ann = "ann@example.com";
    let (s, f) = with_people(PASSWORD, &[("u1", ann, "active")]).await;
    while_full(async {
        for i in 0..TRIES {
            for (email, password) in [(ann, "not it"), ("nobody@example.com", "not it")] {
                let answer = s.auth.login(email, password, from("1.2.3.4")).await;
                assert_eq!(answer.err(), Some(BUSY), "{email}, try {i}");
            }
        }
    })
    .await;
    let written = f.log.lock().map(|l| l.len());
    assert_eq!(written.ok(), Some(0), "no failed sign-in is recorded");
    // The next wrong passwords are the first ones that count, for the person and for the address.
    for email in [ann, "nobody@example.com"] {
        for i in 1..PER_EMAIL.free {
            let wrong = s.auth.login(email, "not it", from("1.2.3.4")).await;
            assert_eq!(
                wrong.err(),
                Some(ApiError::InvalidCredentials),
                "{email} {i}"
            );
        }
    }
    assert!(s.auth.login(ann, PASSWORD, from("1.2.3.4")).await.is_ok());
}

#[tokio::test]
async fn the_proofs_of_a_signed_in_person_that_wait_too_long_count_nowhere() {
    let (s, f) = with_ann(false).await;
    let me = crate::auth::twofactor::support::ann(&s).await;
    let (secret, codes) = enrolled(&s, &me).await;
    forget_step(&f);
    let reauth = Reauth::new(f.users.clone(), s.auth.verifier.clone(), s.auth.limiter());
    let user = f.users.users.lock().map(|u| u[0].clone()).expect("Ann");
    let code = now_code(&secret);
    let proof = |code| Proof {
        password: PASSWORD,
        code,
    };
    while_full(async {
        for i in 0..TRIES {
            let changed = s
                .auth
                .change_password(&me, PASSWORD, "a different one 42")
                .await;
            assert_eq!(changed.err(), Some(BUSY), "change, try {i}");
            for need in [Need::PasswordAndCode, Need::PasswordOrCode] {
                let proven = reauth.confirm(&me, proof(&code), need).await;
                assert_eq!(proven.err(), Some(BUSY), "{need:?}, try {i}");
            }
            let renewed = s.two_factor.new_codes(&me, PASSWORD, &code).await;
            assert_eq!(renewed.err(), Some(BUSY), "new codes, try {i}");
        }
        let recovery = s.auth.verifier.accept(&user, &codes[0]).await;
        assert_eq!(recovery, Err(BUSY), "a recovery code");
    })
    .await;
    // Nothing is locked and nothing is used up.
    assert_eq!(s.auth.verifier.accept(&user, &codes[0]).await, Ok(true));
    let proven = reauth
        .confirm(&me, proof(&code), Need::PasswordAndCode)
        .await;
    assert!(proven.is_ok(), "{:?}", proven.err());
    forget_step(&f);
    let renewed = s.two_factor.new_codes(&me, PASSWORD, &code).await;
    assert_eq!(renewed.map(|codes| codes.len()), Ok(10));
}

#[tokio::test]
async fn a_new_password_that_waits_too_long_uses_no_link_and_no_ticket_up() {
    let people = [
        ("u1", "ann@example.com", "active"),
        ("u2", "pat@example.com", "active"),
    ];
    let (s, f) = with_people(PASSWORD, &people).await;
    f.users.change("u2", |u| u.password_hash.clear());
    let asked = s.auth.request_reset("ann@example.com", from("1.2.3.4"));
    assert_eq!(asked.await, Ok(()));
    let link = f.outbox.last_link("reset").expect("a link");
    let secret = link.rsplit("token=").next().unwrap_or_default();
    let ticket = s.auth.one_time.ticket("u2", Purpose::Fresh, "github");
    let ticket = ticket.await.expect("a ticket");
    let pat = Caller {
        user: Some("u2".into()),
        ..Caller::anon()
    };
    let reset = || {
        s.auth
            .set_password(secret, "brand new pass 2", from("1.2.3.4"))
    };
    let added = || s.auth.add_password(&pat, &ticket, "brand new pass 2");
    // Tickets that prove nothing: none, one that never was, one of somebody else and one for something else (issue #1607).
    let of_ann = s.auth.one_time.ticket("u1", Purpose::Fresh, "github");
    let of_ann = of_ann.await.expect("a ticket");
    let pending = s.auth.one_time.ticket("u2", Purpose::Pending, "github|0");
    let pending = pending.await.expect("a ticket");
    while_full(async {
        assert_eq!(reset().await, Err(BUSY));
        assert_eq!(added().await, Err(BUSY));
        for bad in ["", "made up", &of_ann, &pending] {
            let refused = s.auth.add_password(&pat, bad, "brand new pass 2").await;
            let no_turn = matches!(refused, Err(ApiError::ForbiddenBecause(_)));
            assert!(no_turn, "{bad}: refused before any hash, not {refused:?}");
        }
    })
    .await;
    assert_eq!(reset().await, Ok(()));
    assert_eq!(added().await, Ok(()));
}

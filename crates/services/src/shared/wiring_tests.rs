//! A service that `lib.rs` does not name (issue #297): it is built the first time it is asked for, from the context, the
//! repositories and the keys of the other services, once; a service can ask for another one while it is built.
//!
//! Closest existing tests: `crate::debug_tests` builds no services, and the tests next to each domain (for example
//! `files/files_tests.rs`) check what a service does, not how it is wired, so none of them sets up this case.

use super::{Wired, Wiring};
use crate::testing::services;
use headla_core::Snapshot;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

static BUILT: AtomicUsize = AtomicUsize::new(0);

/// A service that counts how often it is built and keeps the address of the project.
struct Counted {
    public_url: String,
}

impl Wired for Counted {
    fn wire(with: &Wiring<'_>) -> Self {
        BUILT.fetch_add(1, Ordering::SeqCst);
        Counted {
            public_url: with.ctx.public_url.clone(),
        }
    }
}

/// A service that is built from another one.
struct Leaning {
    under: Arc<Counted>,
}

impl Wired for Leaning {
    fn wire(with: &Wiring<'_>) -> Self {
        Leaning {
            under: with.services.get::<Counted>(),
        }
    }
}

#[test]
fn a_service_is_built_once_from_the_context_and_the_one_built_is_shared() {
    let (s, _) = services(Snapshot::default());
    let before = BUILT.load(Ordering::SeqCst);
    let one = s.get::<Counted>();
    let two = s.get::<Counted>();
    assert!(Arc::ptr_eq(&one, &two), "a second service was built");
    assert_eq!(BUILT.load(Ordering::SeqCst), before + 1);
    assert_eq!(one.public_url, "http://127.0.0.1:8800");
    // A service built from another one gets the same one, and asking for it while it is built does not wait for itself.
    let leaning = s.get::<Leaning>();
    assert!(Arc::ptr_eq(&leaning.under, &one));
    assert_eq!(BUILT.load(Ordering::SeqCst), before + 1);
}

/// A service of its own, so this test does not count the builds of `Counted` while the other test does.
struct Plain;

impl Wired for Plain {
    fn wire(_: &Wiring<'_>) -> Self {
        Plain
    }
}

#[test]
fn two_sets_of_services_do_not_share_what_they_built() {
    let (a, _) = services(Snapshot::default());
    let (b, _) = services(Snapshot::default());
    assert!(!Arc::ptr_eq(&a.get::<Plain>(), &b.get::<Plain>()));
    assert!(Arc::ptr_eq(&a.get::<Plain>(), &a.get::<Plain>()));
}

static SLOW_BUILT: AtomicUsize = AtomicUsize::new(0);

/// A service that takes long to build, so that every first request arrives before it is ready.
struct Slow;

impl Wired for Slow {
    fn wire(_: &Wiring<'_>) -> Self {
        SLOW_BUILT.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(200));
        Slow
    }
}

// Closest test: `a_service_is_built_once_from_the_context_and_the_one_built_is_shared`. Its calls come one after another and
// its service is ready at once; this case needs a slow service and threads that ask for it at the same moment.
#[test]
fn first_requests_at_the_same_time_build_the_service_once() {
    const CALLS: usize = 8;
    let (s, _) = services(Snapshot::default());
    let start = std::sync::Barrier::new(CALLS);
    let got: Vec<Arc<Slow>> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..CALLS)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    s.get::<Slow>()
                })
            })
            .collect();
        calls.into_iter().filter_map(|c| c.join().ok()).collect()
    });
    assert_eq!(got.len(), CALLS);
    assert_eq!(SLOW_BUILT.load(Ordering::SeqCst), 1);
    assert!(got.iter().all(|one| Arc::ptr_eq(one, &got[0])));
}

/// A service that keeps what its wiring says about itself in a log line.
struct Shown(String);

impl Wired for Shown {
    fn wire(with: &Wiring<'_>) -> Self {
        Shown(format!("{with:?}"))
    }
}

// Closest test: `a_service_is_built_once_from_the_context_and_the_one_built_is_shared`. It cannot be extended because its
// service keeps the address of the project; this one checks that the wiring, which holds the keys, shows only its name.
#[test]
fn the_wiring_shows_its_name_and_no_key() {
    let (s, _) = services(Snapshot::default());
    assert_eq!(s.get::<Shown>().0, "Wiring { .. }");
}

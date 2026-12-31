//! What callers can hold of the server (issue #1859; OWASP ASVS 5.0.0 V15.2.2): how large a body may be by who sends it, how much memory all
//! bodies take together, how many requests of one address are open at once, and how many connections. How long a client may hold a
//! connection is in [`crate::http::edge`]; uploads have a room of their own (`headla_services::files`).

use headla_services::{Room, Slots};
use std::sync::Arc;
use std::time::Duration;

/// Largest body of a request that a visitor may send and that needs only a few fields: signing in, setting a password, the first-run setup.
pub const MAX_FEW_FIELDS_BYTES: usize = 64 * 1024;
/// Largest body of any other request of a caller who is not signed in. One who is has [`crate::http::middleware::MAX_BODY_BYTES`].
pub const MAX_VISITOR_BODY_BYTES: usize = 1024 * 1024;

/// The memory for the bodies of signed-in callers that are no uploads, and as much again for those of visitors: a flood of visitors fills only
/// their own room, and whoever is signed in still saves. The renewal of a session comes from nobody known yet: it is a [`SMALL`] body.
const ROOM: usize = 64 * 1024 * 1024;
/// A body that says it is no larger than this takes no room: signing in and renewing a session go on when the room is full. What the open requests
/// of one address hold this way is less than half a megabyte.
pub const SMALL: usize = 4 * 1024;
/// One caller holds at most the whole room divided by this, which is room for a body of the largest size and more.
const CALLERS: usize = 4;
/// How long a request waits for room, as an upload does.
const PATIENCE: Duration = Duration::from_secs(5);

/// The requests of one client address that may be open at once.
pub const MOST_OPEN_REQUESTS: usize = 100;

/// What is held now. A server has the numbers above; a test gives smaller ones.
#[derive(Debug, Clone)]
pub struct Holds {
    /// The room of signed-in callers.
    pub bodies: Arc<Room>,
    /// The room of everybody else.
    pub visitor_bodies: Arc<Room>,
    pub requests: Arc<Slots>,
    /// The connections that are open at once; None for as many as the system leaves room for (`connections/capacity.rs` of the server).
    /// A TLS listener takes clients before the server does, so it gets this number when it starts.
    pub connections: Option<usize>,
}

impl Holds {
    /// Room for bodies of `size` bytes together, of which one caller has `each`, and in which a request waits for `patience`.
    pub fn room(size: usize, each: usize, patience: Duration) -> Arc<Room> {
        let full = "Too many large requests are being read. Try again in a moment.";
        Arc::new(Room::new((size, each), patience, full))
    }
}

impl Default for Holds {
    fn default() -> Holds {
        Holds {
            bodies: Holds::room(ROOM, ROOM / CALLERS, PATIENCE),
            visitor_bodies: Holds::room(ROOM, ROOM / CALLERS, PATIENCE),
            requests: Arc::new(Slots::new(MOST_OPEN_REQUESTS)),
            connections: None,
        }
    }
}

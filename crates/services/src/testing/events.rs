//! Events of the bus as a test reads them: with a time limit, since a change that was refused announces nothing.

use headla_events::{Event, Subscription};
use std::sync::Arc;
use std::time::Duration;

/// Long enough for an event that was published before the test asks for it, on a busy machine too.
const LIMIT: Duration = Duration::from_secs(5);

/// The next event, or none when nothing was announced: the test then fails instead of waiting for ever (issue #1149).
pub async fn next_event(events: &mut Subscription) -> Option<Arc<Event>> {
    let next = tokio::time::timeout(LIMIT, events.next()).await;
    next.ok().flatten()
}

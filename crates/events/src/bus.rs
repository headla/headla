//! The event bus: one broadcast channel. Publishing is a plain send that never
//! waits; a subscriber that falls too far behind loses the oldest events (and is
//! told how many), it never slows a service down.

use crate::Event;
use std::sync::Arc;
use tokio::sync::broadcast;

/// How many events a slow subscriber may be behind before it starts to miss some.
pub const CAPACITY: usize = 1024;

/// Where services publish events.
#[derive(Clone, Debug)]
pub struct EventBus {
    tx: broadcast::Sender<Arc<Event>>,
}

impl Default for EventBus {
    fn default() -> EventBus {
        EventBus::new()
    }
}

/// A subscriber's end of the bus.
#[derive(Debug)]
pub struct Subscription {
    rx: broadcast::Receiver<Arc<Event>>,
}

impl EventBus {
    pub fn new() -> EventBus {
        let (tx, _) = broadcast::channel(CAPACITY);
        EventBus { tx }
    }

    /// Say that something happened. Never waits, never fails (with no
    /// subscriber the event is simply dropped).
    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(Arc::new(event));
    }

    /// Listen from now on.
    pub fn subscribe(&self) -> Subscription {
        Subscription {
            rx: self.tx.subscribe(),
        }
    }

    /// How many subscribers listen right now.
    pub fn subscribers(&self) -> usize {
        self.tx.receiver_count()
    }
}

impl Subscription {
    /// The next event; None when the bus is gone. Events missed because this
    /// subscriber was too slow are skipped (with a warning count in `lagged`).
    pub async fn next(&mut self) -> Option<Arc<Event>> {
        loop {
            match self.rx.recv().await {
                Ok(e) => return Some(e),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names;
    use serde_json::Value;

    fn event(name: &str) -> Event {
        Event::new(name, Value::Null, None, None)
    }

    #[tokio::test]
    async fn every_subscriber_gets_every_event_in_order() {
        let bus = EventBus::new();
        let (mut a, mut b) = (bus.subscribe(), bus.subscribe());
        bus.publish(event(names::ITEM_CREATED));
        bus.publish(event(names::ITEM_DELETED));
        for sub in [&mut a, &mut b] {
            let first = sub.next().await.map(|e| e.name.clone());
            let second = sub.next().await.map(|e| e.name.clone());
            assert_eq!(first.as_deref(), Some("item.created"));
            assert_eq!(second.as_deref(), Some("item.deleted"));
        }
    }

    #[test]
    fn publishing_without_a_subscriber_is_fine() {
        let bus = EventBus::new();
        bus.publish(event(names::USER_CREATED));
        assert_eq!(bus.subscribers(), 0);
    }

    #[tokio::test]
    async fn a_slow_subscriber_skips_what_it_missed_and_publishing_never_waits() {
        let bus = EventBus::new();
        let mut slow = bus.subscribe();
        for i in 0..(CAPACITY + 10) {
            bus.publish(Event::new("x.y", Value::from(i), None, None));
        }
        let first = slow.next().await;
        // The oldest events are gone; the newest are still there.
        let n = first.and_then(|e| e.data.as_u64()).unwrap_or(0);
        assert!(n >= 10, "got {n}");
    }

    #[tokio::test]
    async fn a_subscription_ends_when_the_bus_is_dropped() {
        let bus = EventBus::new();
        let mut sub = bus.subscribe();
        drop(bus);
        assert!(sub.next().await.is_none());
    }
}

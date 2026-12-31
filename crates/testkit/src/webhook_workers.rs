//! The workers of a test environment that send webhooks: the delivery jobs of `headla-services` and the outbox relay that
//! follows the rules of the automations domain.

use crate::Env;
use headla_jobs::{start, Backoff, Registry, Relay, RunConfig, Workers};
use headla_services::Services;
use std::sync::Arc;
use std::time::Duration;

impl Env {
    /// Workers that send the webhooks of `services` (which also start jobs on the item events, as the server does): the outbox relay
    /// follows the rules of the automations domain, and a failed delivery is tried again after a short wait.
    pub fn webhook_workers(&self, services: &Services) -> Workers {
        services
            .ctx
            .start_jobs_on(&headla_services::automations::events());
        let cfg = RunConfig {
            concurrency: 2,
            backoff: Backoff {
                base: Duration::from_millis(100),
                max: Duration::from_millis(400),
            },
            poll: Duration::from_millis(50),
            grace: Duration::from_secs(5),
        };
        let registry = self.mailer.register(Registry::new());
        let registry = services
            .webhooks
            .deliverer()
            .register(registry, self.queue.clone());
        let mut workers = start(&self.queue, Arc::new(registry), vec![], &cfg);
        let rules = headla_services::automations::rules();
        workers.relay(Relay::new(self.repos.outbox.clone(), rules), cfg.poll);
        workers
    }
}

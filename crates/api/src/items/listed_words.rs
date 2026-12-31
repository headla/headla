//! The words of the body that sets a change for a time (issue #1242). `headla-wire` does not know the actions of `headla-core`, so it
//! describes `action` as text, and this hook of the OpenAPI document lists the actions the handler takes.

use crate::http::openapi::{describe, words};
use headla_core::items::revisions::ScheduleAction;
use utoipa::openapi::OpenApi;
use utoipa::Modify;

/// The OpenAPI hook that writes the actions into the body of a new schedule.
#[derive(Debug)]
pub struct ScheduleWords;

impl Modify for ScheduleWords {
    fn modify(&self, doc: &mut OpenApi) {
        let actions = ScheduleAction::ALL.map(ScheduleAction::as_str);
        let text = "What happens then: `publish` makes the draft live, `change` sets the fields of `changes`";
        describe(doc, "NewSchedule", "action", words(&actions, text));
    }
}

//! The OpenAPI description assembled from the controllers' annotations
//! and served at `/server/openapi` (issue #1374; it names the major version only, never the build: OWASP ASVS 5.0.0 V13.4). The deprecated routes are marked from the table in `deprecated.rs`; the token
//! scheme, the error answers every route shares and the rule for request bodies are added by `complete.rs`, and the ID of each
//! operation comes from `operation_id.rs`; the shapes routes
//! share are in `schemas.rs`, and the answers a handler puts together from several shapes in `answers.rs`.

pub mod answers;
mod complete;
mod envelope;
mod operation_id;
pub mod schemas;

pub use crate::http::extract::{
    CursorParams, ExportQueryParams, ItemQueryParams, PageParams, SortParams,
};
pub use envelope::{Data, List, Listed};
pub use schemas::{
    describe, words, BatchUpdate, FieldProblem, ItemData, ItemList, ItemsInput, ItemsListed, Keys,
    Object, Problem,
};

use crate::access::{access_policies, handlers as roles};
use crate::activity::handlers as activity;
use crate::auth::handlers::methods;
use crate::auth::handlers::sign_in as auth;
use crate::auth::handlers::{account, email, identities, provider_settings, setup, tokens};
use crate::automations::handlers as webhooks;
use crate::files::handlers as files;
use crate::files::{export as files_export, revisions as file_versions};
use crate::http::deprecated::Describe;
use crate::items::export as items_export;
use crate::items::file_paths::FilePaths;
use crate::items::handlers as items;
use crate::items::listed_words::ScheduleWords;
use crate::items::revisions as versions;
use crate::jobs::handlers as jobs;
use crate::model::handlers as schema;
use crate::model::listed_words::RegistryWords;
use crate::search::handlers as search;
use crate::settings::handlers as settings;
use crate::system::handlers as server;
use crate::users::handlers as users;
use complete::Complete;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "Headla API", version = env!("CARGO_PKG_VERSION_MAJOR")),
    modifiers(&FilePaths, &Describe, &Complete, &RegistryWords, &ScheduleWords),
    components(schemas(Problem, FieldProblem)),
    paths(
        server::root,
        server::ping,
        server::health,
        server::security_events,
        server::info,
        server::openapi,
        settings::read,
        settings::update,
        settings::send_test,
        setup::status,
        setup::complete,
        tokens::list,
        tokens::create,
        tokens::revoke,
        jobs::list,
        jobs::stats,
        jobs::read,
        jobs::retry,
        jobs::cancel,
        search::everywhere,
        webhooks::list,
        webhooks::create,
        webhooks::read,
        webhooks::update,
        webhooks::remove,
        webhooks::renew_secret,
        webhooks::send_test,
        webhooks::deliveries,
        activity::list,
        auth::login,
        auth::refresh,
        auth::logout,
        auth::forgot,
        methods::list,
        methods::start,
        methods::callback_get,
        methods::callback_post,
        methods::enrol,
        identities::list,
        identities::link,
        identities::fresh,
        identities::unlink,
        identities::add_password,
        identities::pending,
        provider_settings::list,
        provider_settings::save,
        auth::set_password,
        account::change_password,
        account::sessions,
        account::end_one,
        account::end_all,
        account::status,
        account::setup,
        account::enable,
        account::disable,
        account::new_codes,
        email::change,
        email::confirm,
        files::upload,
        files::list,
        files::read,
        files::update,
        files::delete,
        files::asset,
        files_export::export,
        file_versions::list,
        file_versions::read,
        file_versions::restore,
        items::list,
        items::read,
        items::create,
        items::update,
        items::update_many,
        items::delete,
        items::delete_many,
        items_export::export,
        versions::list,
        versions::read,
        versions::restore,
        versions::draft,
        versions::save_draft,
        versions::discard_draft,
        versions::publish,
        versions::schedules,
        versions::schedule,
        versions::cancel,
        schema::collections::list,
        schema::collections::read,
        schema::collections::create,
        schema::collections::reorder,
        schema::collections::update,
        schema::collections::delete,
        schema::fields::list,
        schema::fields::of_collection,
        schema::fields::read,
        schema::fields::create,
        schema::fields::reorder,
        schema::fields::update,
        schema::fields::delete,
        schema::indexes::list,
        schema::indexes::create,
        schema::indexes::remove,
        schema::rename::collection,
        schema::rename::field,
        schema::list_relations,
        schema::create_relation,
        schema::convert_relation,
        schema::model_export,
        schema::model_import,
        users::me,
        users::update_me,
        crate::users::preferences::read,
        crate::users::preferences::change,
        crate::users::abilities::read,
        users::list,
        users::read,
        users::create,
        users::update,
        users::delete,
        users::invite,
        users::resend_invite,
        users::sessions,
        users::end_session,
        users::end_all_sessions,
        users::reset_two_factor,
        users::unlock,
        roles::list,
        roles::read,
        roles::create,
        roles::update,
        roles::remove,
        roles::grants,
        roles::set_grant,
        roles::delete_grant,
        roles::row_policies,
        roles::create_policy,
        roles::update_policy,
        roles::delete_policy,
        access_policies::list,
        access_policies::create,
        access_policies::read,
        access_policies::update,
        access_policies::remove,
        access_policies::attach,
        access_policies::detach,
    )
)]
#[derive(Debug)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_is_described() {
        let doc = ApiDoc::openapi();
        assert!(doc.paths.paths.contains_key("/items/{collection}"));
        assert!(doc.paths.paths.contains_key("/settings"));
        // The number of paths is not written here: `tests/openapi.golden.json` is the whole document, so a route that is added or lost is a
        // difference there (and two issues that each add a route do not edit one number, issue #295).
        assert!(doc.paths.paths.contains_key("/webhooks/{id}/deliveries"));
        assert!(doc.paths.paths.len() >= 78);
    }
}

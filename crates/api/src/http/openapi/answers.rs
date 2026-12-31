//! The answers of system routes that a handler puts together from several `headla-wire` shapes, or from a few values, instead
//! of sending one shape (issue #718): the OpenAPI document names these so that every route outside items and files names its
//! answer. An answer that is either a shape or the SQL a preview would run is a choice of the two.
//!
//! Like `schemas.rs`, these types are only descriptions: no handler builds them. `crates/api/tests/system_answers.rs` checks
//! the answers the handlers really send against what the document says. An answer of one fixed shape is a `headla-wire` shape
//! that its handler builds (`About`, `EventCounts`, `MadeRelation`, `ModelExport`; review of #718, #829), not a type here.

use headla_wire::auth::AccessToken;
use headla_wire::model::{Collection, Field, Index, MadeRelation, SqlPreview};
use headla_wire::providers::Redirect;
use headla_wire::users::User;
use utoipa::ToSchema;

/// The answer of a change of a user: the person as they are now, with the fields the caller may read; when the caller changed their own
/// roles, also `session`: the new tokens of their session, or `"ended"` when renewing it failed (#748). When the change is saved and
/// reading the person again failed, only their id and `session` are there (#829).
// One shape since issue #1142: every field but the id can be left out, so "only the id" is this shape and no form of its own.
#[derive(Debug, ToSchema)]
pub struct ChangedUser {
    #[serde(flatten)]
    pub user: User,
    #[schema(nullable = false)]
    pub session: Option<TokensOrEnded>,
}

/// `"ended"`: the change is saved, renewing the caller's session failed, and they sign in again (#748).
#[derive(Debug, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Ended {
    Ended,
}

/// The caller's session after a saved change: the new tokens, or `"ended"`.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum TokensOrEnded {
    Renewed(AccessToken),
    Ended(Ended),
}

/// `{"session": "ended"}`: the answer of a saved change whose renewal of the caller's session failed.
#[derive(Debug, ToSchema)]
pub struct SessionEnded {
    pub session: Ended,
}

/// Two-factor sign-in turned on (#781): the recovery codes, shown once, and `session`, the new tokens of the caller's session
/// (every other session of theirs ended), or `"ended"` when renewing it failed.
#[derive(Debug, ToSchema)]
pub struct CodesAndSession {
    pub recovery_codes: Vec<String>,
    pub session: TokensOrEnded,
}

/// The answer of a saved change that renews the caller's session: the new tokens, or `{"session": "ended"}`.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum RenewedOrEnded {
    Renewed(AccessToken),
    Ended(SessionEnded),
}

/// What a model import made, or with `preview=true` the SQL it would run (issue #459); both with the collections it leaves.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum ImportedOrSql {
    Made(headla_wire::model_import::ModelImported),
    Preview(headla_wire::model_import::ModelImportPreview),
}

/// A new collection, or with `preview=true` the SQL that would make it.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum CollectionOrSql {
    Made(Box<Collection>),
    Preview(SqlPreview),
}

/// A new field, or with `preview=true` the SQL that would make it.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum FieldOrSql {
    Made(Box<Field>),
    Preview(SqlPreview),
}

/// A new index, or with `preview=true` the SQL that would make it.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum IndexOrSql {
    Made(Index),
    Preview(SqlPreview),
}

/// A relation that was made or converted, or with `preview=true` the SQL that would do it.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum RelationOrSql {
    Made(MadeRelation),
    Preview(SqlPreview),
}

/// The answer of a start of a sign-in: the tokens of a method that signs in at once, or the address of the provider to send
/// the person to.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
pub enum SignedInOrSent {
    SignedIn(AccessToken),
    Sent(Redirect),
}

//! What every line of `object_ids.table` stands on: a collection `notes`, whose row policies leave each person their own notes and each API
//! token those of its team, collections `vault` and `vault_page` that nobody but the administrator may use, and a stranger who owns things too.

use crate::common::api::ok;
use crate::common::uploads::held;
use crate::matrix::callers::{signed, Account};
use crate::matrix::{Kit, PASSWORD};
use headla_core::queue_name;
use headla_services::files::storage::Storage;
use headla_testkit::Env;
use serde_json::{json, Value};

/// The team whose notes and files a token of the role reaches.
pub const TEAM: &str = "ours";

pub struct World {
    /// The id of the role of both people and of the token.
    pub role: String,
    /// The other person: their id, and their account, signed in.
    pub stranger: (String, Account),
    /// The secret of the API token.
    pub token: String,
}

/// The fields of a note the role holds rights to: all but `secret`.
const OPEN: [&str; 7] = [
    "id", "title", "team", "owner", "about", "replies", "picture",
];

impl World {
    pub async fn new(kit: &Kit<'_>) -> World {
        collections(kit).await;
        let role = kit.made("/roles", json!({"name": "Keeper"})).await;
        for privilege in ["select", "insert", "update", "delete"] {
            for (collection, columns) in [("notes", json!(OPEN)), ("files", Value::Null)] {
                let mut grant = json!({"role": role, "collection": collection, "privilege": privilege, "effect": "allow"});
                // A right to delete is one to the whole row.
                if privilege != "delete" && !columns.is_null() {
                    grant["columns"] = columns;
                }
                kit.made("/permissions", grant).await;
            }
        }
        for privilege in ["select", "update"] {
            let grant = json!({"role": role, "collection": "site_settings", "privilege": privilege, "effect": "allow"});
            kit.made("/permissions", grant).await;
        }
        let uid = json!({"_eq": {"_fn": "auth.uid"}});
        let notes = json!({"_or": [{"owner": uid}, {"team": {"_eq": TEAM}}]});
        let files = json!({"_or": [{"uploaded_by": uid}, {"title": {"_eq": TEAM}}]});
        for privilege in ["select", "update", "delete"] {
            for (collection, using) in [("notes", &notes), ("files", &files)] {
                let policy = json!({"role": role, "collection": collection, "privilege": privilege, "name": "own", "using": using});
                kit.made("/policies", policy).await;
            }
        }
        let email = "stranger@example.com";
        let id = kit.person(email, Some(&role)).await;
        let stranger = (id, signed(kit, email, PASSWORD).await);
        let token = json!({"name": "Keeper", "role": role});
        let token = kit.answer("/tokens", token).await["secret"].clone();
        let token = token.as_str().unwrap_or_default().to_string();
        World {
            role,
            stranger,
            token,
        }
    }
}

async fn collections(kit: &Kit<'_>) {
    let text = |name: &str| json!({"field": name, "type": "string"});
    let owner = json!({"field": "owner", "type": "uuid"});
    let fields = json!([text("title"), text("team"), text("secret"), owner]);
    kit.answer(
        "/collections",
        json!({"collection": "notes", "fields": fields}),
    )
    .await;
    // Its keys are numbers, so a key of the notes is none of the vault.
    let vault =
        json!({"collection": "vault", "meta": {"id_type": "number"}, "fields": [text("title")]});
    kit.answer("/collections", vault).await;
    kit.answer("/items/vault", json!({"title": "Theirs"})).await;
    let single =
        json!({"collection": "vault_page", "meta": {"is_single": true}, "fields": [text("title")]});
    kit.answer("/collections", single).await;
    let about = json!({"kind": "o2m", "collection": "notes", "related": "notes", "field": "about", "alias": "replies"});
    ok(&kit.s, "POST", "/relations", &kit.admin, about).await;
    let picture =
        json!({"kind": "m2o", "collection": "notes", "related": "files", "field": "picture"});
    ok(&kit.s, "POST", "/relations", &kit.admin, picture).await;
}

/// A fingerprint of every table of the project, of its jobs, which are in a table all projects share, and of the bytes in `store`. Left out
/// are the marks a request leaves whatever it answers: when a session, a token or a person was last seen, and the count of refused requests.
pub async fn fingerprint(env: &Env, store: &dyn Storage) -> Vec<(String, String)> {
    let sql = "SELECT table_name::text, md5(query_to_xml(format(
             'SELECT to_jsonb(t) - ARRAY[''last_active'', ''last_used'', ''last_access''] AS r FROM %I.%I t ORDER BY 1',
             table_schema, table_name), true, false, '')::text)
         FROM information_schema.tables
         WHERE table_schema = $1 AND table_type = 'BASE TABLE' AND table_name <> 'headla_security_events'
         ORDER BY 1";
    let read = sqlx::query_as(sql).bind(&env.schema);
    let mut tables: Vec<(String, String)> = read.fetch_all(&env.db.pool).await.unwrap();
    let sql =
        "SELECT 'apalis.jobs', md5(coalesce(string_agg(to_jsonb(j)::text, ',' ORDER BY id), ''))
         FROM apalis.jobs j WHERE job_type = $1";
    let jobs = sqlx::query_as(sql).bind(queue_name(Some(&env.schema)));
    tables.push(jobs.fetch_one(&env.db.pool).await.unwrap());
    let mut files = String::new();
    for key in held(store).await {
        files += &format!("{key} {:?} ", store.get(&key, u64::MAX).await.unwrap());
    }
    tables.push(("stored files".into(), files));
    tables
}

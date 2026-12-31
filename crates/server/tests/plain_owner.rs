//! A project on a new PostgreSQL server whose database user is no superuser and has made the database roles of Headla itself (issue
//! #1537): it is set up, people sign in, and a visitor, a signed-in person, an API token and an administrator each get the rows of their
//! own database role. The user is made with the SQL of `docs/connections.md`, so the rights that page names are enough (issue #1504).
//!
//! A new file: the closest tests are `setup_creates_the_first_superuser_who_can_sign_in` in `setup.rs` and
//! `a_person_without_grants_reads_what_the_public_reads` in `public_role.rs`. Both run on the shared server as the superuser of
//! `DATABASE_URL`, who may switch to every role whoever made it, so neither can fail when the plain user may not.

mod common;

use common::api::{ok, person_in_new_role, texts};
use common::{access_token, send, Services};
use headla::{start, Config, Started};
use headla_core::ANON_ROLE;
use headla_testroot::cluster::Cluster;
use serde_json::{json, Value};

const EMAIL: &str = "root@example.com";
const PASSWORD: &str = "a good one 12345";

/// Start Headla in the default schema of the database at `url`, as `headla serve` does.
async fn started(url: &str) -> Started {
    let cfg = Config {
        database_url: url.into(),
        database_ca_file: None,
        pg_schema: None,
        ..Config::for_check(std::process::id(), "plainowner", false).unwrap()
    };
    start(&cfg).await.unwrap_or_else(|e| panic!("{e}"))
}

/// Set the project up and sign in; the administrator's access token.
async fn set_up(s: &Services) -> String {
    let body = json!({"project_name": "Corner Shop", "email": EMAIL, "password": PASSWORD});
    let done = send(s, "POST", "/setup", None, body).await;
    assert_eq!(done.status, 200, "{}", done.body);
    access_token(s, EMAIL, PASSWORD).await
}

/// Let `role` see the notes with the status `status`.
async fn may_see(s: &Services, admin: &str, role: &Value, status: &str) {
    let rule = json!({"role": role, "collection": "notes", "privilege": "select", "name": status, "using": {"status": {"_eq": status}}});
    ok(s, "POST", "/policies", admin, rule).await;
    let grant =
        json!({"role": role, "collection": "notes", "privilege": "select", "effect": "allow"});
    ok(s, "POST", "/permissions", admin, grant).await;
}

/// The status of every note the bearer of `token` sees, in order.
async fn seen(s: &Services, token: Option<&str>) -> Vec<String> {
    let uri = "/items/notes?fields=status&sort=status";
    let list = send(s, "GET", uri, token, Value::Null).await;
    assert_eq!(list.status, 200, "{}", list.body);
    texts(&list.body["data"], |note| note["status"].as_str())
}

/// The id of the role `name`.
async fn role_id(s: &Services, admin: &str, name: &str) -> Value {
    let roles = ok(s, "GET", "/roles", admin, Value::Null).await;
    let found = roles.as_array().into_iter().flatten();
    let mut ids = found.filter(|r| r["name"] == name).map(|r| r["id"].clone());
    ids.next().unwrap_or_else(|| panic!("no {name}: {roles}"))
}

#[tokio::test]
async fn each_kind_of_caller_gets_the_rows_of_their_database_role() {
    let Some((_cluster, url)) = Cluster::owned_by_a_plain_user("requests") else {
        return;
    };
    let first = started(&url).await;
    let admin = set_up(&first.services).await;
    let notes = json!({"collection": "notes", "fields": [{"field": "status", "type": "string"}]});
    ok(&first.services, "POST", "/collections", &admin, notes).await;
    for status in ["draft", "published", "secret"] {
        let note = json!({ "status": status });
        ok(&first.services, "POST", "/items/notes", &admin, note).await;
    }
    let person = person_in_new_role(&first.services, &admin, "Writers").await;
    let writers = role_id(&first.services, &admin, "Writers").await;
    let token = json!({"name": "Website", "role": writers});
    let token = ok(&first.services, "POST", "/tokens", &admin, token).await;
    may_see(&first.services, &admin, &json!(ANON_ROLE), "published").await;
    may_see(&first.services, &admin, &writers, "draft").await;
    first.db.pool.close().await;

    let second = started(&url).await;
    let s = &second.services;
    assert_eq!(seen(s, None).await, ["published"]);
    // A signed-in person also reads what a visitor reads.
    assert_eq!(seen(s, Some(&person)).await, ["draft", "published"]);
    assert_eq!(
        seen(s, token["secret"].as_str()).await,
        ["draft", "published"]
    );
    let all = ["draft", "published", "secret"];
    assert_eq!(seen(s, Some(&admin)).await, all);
    s.ctx.cache.clear_prefix().await;
    second.db.pool.close().await;
    let files = headla::config::folder_of_a_check(&format!("plainowner_{}", std::process::id()));
    std::fs::remove_dir_all(files.unwrap()).unwrap();
}

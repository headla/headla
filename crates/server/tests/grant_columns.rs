//! Issue #1095, through the real router and PostgreSQL: a column list on a system area is saved only where the area enforces it, and
//! a list an earlier build stored is read as before.
//!
//! Closest existing test: `the_public_role_cannot_hold_a_deny` in `public_role.rs`, which is about the public role; the unit tests of
//! `crates/access/src/rules/grants.rs` hold the rule for every area. These hold the answers of the API and what is stored.

mod common;

use common::api::{as_admin, ok};
use common::{access_token, code, send, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

/// A grant to read `area`, limited to `columns`, for `role`.
fn grant(role: &Value, area: &str, columns: Value) -> Value {
    json!({"role": role, "collection": area, "privilege": "select", "effect": "allow", "columns": columns})
}

/// The grants of `role` as the API lists them: the area and its columns, by area.
async fn listed(s: &Services, admin: &str, role: &Value) -> Vec<(Value, Value)> {
    let all = ok(s, "GET", "/permissions", admin, Value::Null).await;
    let mut own: Vec<(Value, Value)> = all
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["role"] == *role)
        .map(|g| (g["collection"].clone(), g["columns"].clone()))
        .collect();
    own.sort_by_key(|(area, _)| area.to_string());
    own
}

#[tokio::test]
async fn a_column_list_is_stored_only_where_the_area_enforces_it() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = ok(&s, "POST", "/roles", &admin, json!({"name": "Readers"})).await["id"].clone();
        for (area, column) in [
            ("headla:roles", "name"),
            ("headla:users", "password_hash"),
            ("headla:settings", "nope"),
        ] {
            let r = send(
                &s,
                "POST",
                "/permissions",
                Some(&admin),
                grant(&role, area, json!([column])),
            )
            .await;
            assert_eq!(
                (r.status, code(&r)),
                (400, json!("INVALID_BODY")),
                "{area}: {}",
                r.body
            );
        }
        assert_eq!(
            listed(&s, &admin, &role).await,
            [],
            "nothing refused is stored"
        );
        ok(
            &s,
            "POST",
            "/permissions",
            &admin,
            grant(&role, "headla:users", Value::Null),
        )
        .await;
        ok(
            &s,
            "POST",
            "/permissions",
            &admin,
            grant(&role, "headla:settings", json!(["smtp_host"])),
        )
        .await;
        let want = [
            (json!("headla:settings"), json!(["smtp_host"])),
            (json!("headla:users"), Value::Null),
        ];
        assert_eq!(listed(&s, &admin, &role).await, want);
    })
    .await;
}

#[tokio::test]
async fn a_column_list_stored_earlier_is_read_as_before() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = ok(&s, "POST", "/roles", &admin, json!({"name": "Readers"})).await["id"].clone();
        let (email, pw) = ("reader-1095@example.com", "a person who reads people 1095");
        ok(&s, "POST", "/users", &admin, json!({"email": email, "password": pw, "roles": [role]})).await;
        for (area, column) in [("headla:users", "first_name"), ("headla:settings", "smtp_host")] {
            sqlx::query("INSERT INTO headla_grants (role_id, collection, privilege, effect, columns) VALUES ($1, $2, 'select', 'allow', $3)")
                .bind(role.as_str())
                .bind(area)
                .bind(vec![column, "an_old_name"])
                .execute(&env.db.pool)
                .await
                .unwrap();
        }
        // Saving another grant reads the stored ones again, and rewrites none of them.
        ok(&s, "POST", "/permissions", &admin, grant(&role, "headla:jobs", Value::Null)).await;
        let want = [
            (json!("headla:jobs"), Value::Null),
            (json!("headla:settings"), json!(["smtp_host", "an_old_name"])),
            (json!("headla:users"), json!(["first_name", "an_old_name"])),
        ];
        assert_eq!(listed(&s, &admin, &role).await, want);
        // Each list limits what is shown, whatever old name it holds. Changed with issue #1142: until then the one on people limited nothing.
        let reader = access_token(&s, email, pw).await;
        let people = ok(&s, "GET", "/users", &reader, Value::Null).await;
        assert!(people[0]["first_name"].is_string() && people[0].get("email").is_none(), "{people}");
        let settings = ok(&s, "GET", "/settings", &reader, Value::Null).await;
        let shown = |f: &str| settings.get(f).is_some();
        assert_eq!((shown("project_name"), shown("smtp_host"), shown("smtp_port")), (true, true, false), "{settings}");
    })
    .await;
}

// Closest existing test: `a_column_list_stored_earlier_is_read_as_before`, which reads with a list on `select`; this one is about the
// actions a list on the settings has to stop (issue #1140). `only_administrators_change_providers_and_no_superuser_role_is_given_at_sign_up`
// in `provider_factors.rs` asks as a person with no grant at all.
#[tokio::test]
async fn a_grant_limited_to_some_settings_reaches_nothing_beside_them() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = ok(&s, "POST", "/roles", &admin, json!({"name": "Namers"})).await["id"].clone();
        let (email, pw) = ("namer-1140@example.com", "a person who names projects 1140");
        ok(&s, "POST", "/users", &admin, json!({"email": email, "password": pw, "roles": [role]})).await;
        let on = |privilege: &str, columns: Value| json!({"role": role, "collection": "headla:settings", "privilege": privilege, "effect": "allow", "columns": columns});
        for privilege in ["insert", "delete"] {
            let r = send(&s, "POST", "/permissions", Some(&admin), on(privilege, json!(["project_name"]))).await;
            assert_eq!((r.status, code(&r)), (400, json!("INVALID_BODY")), "{privilege}: {}", r.body);
        }
        assert_eq!(listed(&s, &admin, &role).await, [], "nothing refused is stored");
        for privilege in ["select", "update"] {
            ok(&s, "POST", "/permissions", &admin, on(privilege, json!(["project_name"]))).await;
        }
        let namer = access_token(&s, email, pw).await;
        ok(&s, "PATCH", "/settings", &namer, json!({"project_name": "Renamed"})).await;
        let before = ok(&s, "GET", "/auth/providers", &admin, Value::Null).await;
        let beside = [
            ("GET", "/auth/providers", Value::Null),
            ("PUT", "/auth/providers/google", json!({"client_id": "mine", "trust_mfa": true})),
            ("POST", "/settings/mail/test", json!({})),
            ("GET", "/server/security-events", Value::Null),
        ];
        for (verb, uri, body) in &beside {
            let r = send(&s, verb, uri, Some(&namer), body.clone()).await;
            assert_eq!((r.status, code(&r)), (403, json!("PERMISSION_DENIED")), "{verb} {uri}: {}", r.body);
        }
        assert_eq!(ok(&s, "GET", "/auth/providers", &admin, Value::Null).await, before);
        // Issue #1374: the version is not one of the settings the grant names.
        let info = ok(&s, "GET", "/server/info", &namer, Value::Null).await;
        assert_eq!((&info["project"]["project_name"], &info["version"]), (&json!("Renamed"), &Value::Null));
        // The same person with the whole grant: nothing is refused for want of the right, but a provider is an administrator's (issue #1850).
        for privilege in ["select", "update"] {
            ok(&s, "POST", "/permissions", &admin, on(privilege, Value::Null)).await;
        }
        for (verb, uri, body) in beside {
            let r = send(&s, verb, uri, Some(&namer), body).await;
            assert_eq!(r.status == 403, verb == "PUT", "{verb} {uri}: {}", r.body);
        }
        assert!(ok(&s, "GET", "/server/info", &namer, Value::Null).await["version"].is_string());
    })
    .await;
}

// Closest existing test: `a_grant_limited_to_some_settings_reaches_nothing_beside_them`, which is about the settings and near 50 lines;
// this one holds the answers of the API to a person who may change some fields of people (issue #1141). The rule for every field is in
// `crates/services/src/users/field_rules_tests.rs`.
#[tokio::test]
async fn a_help_desk_changes_the_fields_of_people_its_grant_names() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = ok(&s, "POST", "/roles", &admin, json!({"name": "Help desk"})).await["id"].clone();
        let (email, pw) = ("desk-1141@example.com", "a person who helps people 1141");
        ok(&s, "POST", "/users", &admin, json!({"email": email, "password": pw, "roles": [role]})).await;
        let new = json!({"email": "helped-1141@example.com", "password": "a person who is helped 1141"});
        let helped = ok(&s, "POST", "/users", &admin, new).await["id"].clone();
        let uri = format!("/users/{}", helped.as_str().unwrap());
        // Without a grant one's own roles are refused by name too, and the same roles are no change (issue #2033).
        let own = access_token(&s, "helped-1141@example.com", "a person who is helped 1141").await;
        for at in ["/users/me", uri.as_str()] {
            let r = send(&s, "PATCH", at, Some(&own), json!({"first_name": "No", "roles": [role]})).await;
            assert_eq!((r.status, code(&r)), (403, json!("PERMISSION_DENIED")), "{at}: {}", r.body);
            assert!(r.body.to_string().contains("field \\\"roles\\\""), "{at}: {}", r.body);
            let kept = ok(&s, "GET", &uri, &admin, Value::Null).await;
            assert_eq!((&kept["first_name"], &kept["roles"]), (&json!(""), &json!([])), "{at}");
            ok(&s, "PATCH", at, &own, json!({"roles": []})).await;
        }
        let on = |privilege: &str, columns: Value| json!({"role": role, "collection": "headla:users", "privilege": privilege, "effect": "allow", "columns": columns});
        ok(&s, "POST", "/permissions", &admin, on("select", Value::Null)).await;
        ok(&s, "POST", "/permissions", &admin, on("insert", json!(["email"]))).await;
        ok(&s, "POST", "/permissions", &admin, on("update", json!(["first_name", "last_name", "status"]))).await;
        let desk = access_token(&s, email, pw).await;
        let changed = ok(&s, "PATCH", &uri, &desk, json!({"first_name": "Hal", "status": "suspended"})).await;
        assert_eq!((&changed["first_name"], &changed["status"]), (&json!("Hal"), &json!("suspended")));
        let person = json!({"email": "made-1141@example.com", "password": "a person who is made 1141"});
        for (verb, at, body, field) in [
            ("PATCH", uri.as_str(), json!({"roles": [role]}), "roles"),
            ("PATCH", uri.as_str(), json!({"first_name": "No", "password": "another long password 1141"}), "password"),
            ("POST", "/users", person, "password"),
            ("POST", "/users/invite", json!({"email": "asked-1141@example.com", "roles": [role]}), "roles"),
        ] {
            let r = send(&s, verb, at, Some(&desk), body).await;
            assert_eq!((r.status, code(&r)), (403, json!("PERMISSION_DENIED")), "{verb} {at}: {}", r.body);
            assert!(r.body.to_string().contains(&format!("field \\\"{field}\\\"")), "{verb} {at}: {}", r.body);
        }
        assert_eq!(ok(&s, "GET", &uri, &admin, Value::Null).await, changed, "nothing refused is applied");
    })
    .await;
}

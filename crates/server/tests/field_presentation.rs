//! Controls and formats through the API (issue #1): the fields endpoint sends `control`,
//! `control_options`, `format` and `format_options` (the defaults of the type when nothing is set,
//! options complete), saving checks them and refuses what is invalid with the name of the part, a
//! change survives a reload, and a value written to the field is checked against its control.

mod common;

use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn field_of(s: &Services, admin: &str, coll: &str, field: &str) -> Value {
    let a = send(
        s,
        "GET",
        &format!("/fields/{coll}/{field}"),
        Some(admin),
        Value::Null,
    )
    .await;
    assert_eq!(a.status, 200, "{:?}", a.body);
    a.body["data"].clone()
}

#[tokio::test]
async fn the_fields_endpoint_sends_the_control_and_the_format_with_defaults_from_the_type() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // A text field the demo sets nothing on (the title of an article has its own placeholder since issue #341).
        let plain = field_of(&s, &admin, "site_settings", "tagline").await;
        assert_eq!(plain["meta"]["control"], "text");
        assert_eq!(plain["meta"]["format"], "plain");
        assert_eq!(
            plain["meta"]["control_options"],
            json!({"placeholder": "", "max_length": null})
        );
        let title = field_of(&s, &admin, "articles", "title").await;
        assert_eq!(
            title["meta"]["control_options"],
            json!({"placeholder": "Article title", "max_length": null})
        );
        let featured = field_of(&s, &admin, "articles", "featured").await;
        assert_eq!(
            (
                featured["meta"]["control"].as_str(),
                featured["meta"]["format"].as_str()
            ),
            (Some("toggle"), Some("yes-no"))
        );
        let author = field_of(&s, &admin, "articles", "author").await;
        assert_eq!(
            (
                author["meta"]["control"].as_str(),
                author["meta"]["format"].as_str()
            ),
            (Some("relation"), Some("related-item-title"))
        );
        let status = field_of(&s, &admin, "articles", "status").await;
        assert_eq!(
            status["meta"]["control"], "dropdown",
            "the demo's status has colours"
        );
        assert_eq!(status["meta"]["format"], "badge");
        assert_eq!(
            status["meta"]["control_options"]["colors"]["published"],
            "green"
        );
        assert_eq!(
            status["meta"]["format_options"]["colors"]["archived"],
            "orange"
        );
    })
    .await;
}

#[tokio::test]
async fn saving_checks_the_control_and_the_format_and_a_change_survives_a_reload() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let patch = |body: Value| {
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, "PATCH", "/fields/articles/views", Some(&admin), body).await }
        };
        let ok = patch(json!({"meta": {"control": "slider", "control_options": {"min": 0, "max": 1000, "step": 10}, "format": "number-with-unit", "format_options": {"unit": "views"}}})).await;
        assert_eq!(ok.status, 200, "{:?}", ok.body);
        let again = field_of(&s, &admin, "articles", "views").await;
        assert_eq!(again["meta"]["control"], "slider");
        assert_eq!(again["meta"]["control_options"], json!({"min": 0.0, "max": 1000.0, "step": 10.0}));
        assert_eq!(again["meta"]["format_options"], json!({"unit": "views", "position": "after", "decimals": null}));
        for (body, field) in [
            (json!({"meta": {"control": "markdown"}}), "control"),
            (json!({"meta": {"control": "image"}}), "control"),
            (json!({"meta": {"control": "slider", "control_options": {"max": -1}}}), "control_options"),
            (json!({"meta": {"control": "slider", "control_options": {"colour": "red"}}}), "control_options"),
            (json!({"meta": {"format": "yes-no"}}), "format"),
            (json!({"meta": {"format": "number-with-unit", "format_options": {"decimals": 99}}}), "format_options"),
        ] {
            let bad = patch(body.clone()).await;
            assert_eq!(bad.status, 400, "{body} {:?}", bad.body);
            assert_eq!(bad.body["code"], "VALIDATION_FAILED", "{body}");
            assert_eq!(bad.body["errors"][0]["field"], field, "{body}");
        }
        let kept = field_of(&s, &admin, "articles", "views").await;
        assert_eq!(kept["meta"]["control"], "slider", "a refused change changes nothing");
        // Null goes back to the control and the format of the type.
        let reset = patch(json!({"meta": {"control": null, "format": null}})).await;
        assert_eq!(reset.status, 200, "{:?}", reset.body);
        let back = field_of(&s, &admin, "articles", "views").await;
        assert_eq!((back["meta"]["control"].as_str(), back["meta"]["format"].as_str()), (Some("number"), Some("plain")));
        // Choices alone, added and taken away, change both too, and the options with them (issue #1540).
        let text = field_of(&s, &admin, "site_settings", "tagline").await["meta"].clone();
        let badge = json!({"control": "dropdown", "control_options": {"colors": {}}, "format": "badge", "format_options": {"colors": {}}});
        for (choices, want) in [(json!(["a"]), &badge), (json!([]), &text)] {
            let body = json!({"meta": {"options": {"choices": choices}}});
            let saved = send(&s, "PATCH", "/fields/site_settings/tagline", Some(&admin), body).await;
            assert_eq!(saved.status, 200, "{choices} {:?}", saved.body);
            let meta = field_of(&s, &admin, "site_settings", "tagline").await["meta"].clone();
            for part in ["control", "control_options", "format", "format_options"] {
                assert_eq!(meta[part], want[part], "{choices} {part}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn a_new_field_with_a_control_is_checked_and_its_values_follow_the_control() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let make = |name: &str, kind: &str, meta: Value| {
            let (s, admin, name, kind) = (s.clone(), admin.clone(), name.to_string(), kind.to_string());
            async move {
                send(&s, "POST", "/fields/articles", Some(&admin), json!({"field": name, "type": kind, "meta": meta})).await
            }
        };
        assert_eq!(make("rating", "integer", json!({"control": "slider", "control_options": {"min": 1, "max": 5}})).await.status, 200);
        assert_eq!(make("accent", "string", json!({"control": "color"})).await.status, 200);
        assert_eq!(make("topics", "json", json!({"control": "tags", "control_options": {"lowercase": true, "max_tags": 3}})).await.status, 200);
        assert_eq!(make("channels", "json", json!({"control": "checkboxes", "options": {"choices": ["web", "mail", "print"]}})).await.status, 200);
        let bad = make("oops", "boolean", json!({"control": "tags"})).await;
        assert_eq!((bad.status, bad.body["errors"][0]["field"].as_str()), (400, Some("control")));
        let no_choices = make("pick", "string", json!({"control": "radio"})).await;
        assert_eq!(no_choices.status, 400, "{:?}", no_choices.body);
        let write = |body: Value| {
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, "POST", "/items/articles", Some(&admin), body).await }
        };
        // The slug is unique for each article and a slug (the articles' slug field has the slug control since issue #278), so a counter and not the JSON.
        let count = std::sync::atomic::AtomicUsize::new(0);
        let base = |extra: Value| {
            let n = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut v = json!({"title": "T", "slug": format!("slug-{n}"), "status": "draft"});
            for (k, x) in extra.as_object().cloned().unwrap_or_default() {
                v[k] = x;
            }
            v
        };
        let good = write(base(json!({"rating": 3, "accent": "#0E9F8E", "topics": [" Rust ", "rust", "Web"], "channels": ["web", "web", "mail"]}))).await;
        assert_eq!(good.status, 200, "{:?}", good.body);
        assert_eq!(good.body["data"]["topics"], json!(["rust", "web"]), "tags are trimmed, lower-cased and unique");
        assert_eq!(good.body["data"]["channels"], json!(["web", "mail"]));
        for (extra, what) in [
            (json!({"rating": 6}), "rating"),
            (json!({"accent": "teal"}), "accent"),
            (json!({"topics": "rust"}), "topics"),
            (json!({"topics": ["a", "b", "c", "d"]}), "topics"),
            (json!({"channels": ["fax"]}), "channels"),
        ] {
            let a = write(base(extra.clone())).await;
            assert_eq!(a.status, 400, "{extra} {:?}", a.body);
            assert_eq!(a.body["errors"][0]["field"], what, "{extra}");
        }
    })
    .await;
}

/// The values of the choices of a field as the fields endpoint reads them back (none when it has none).
async fn choice_values(s: &Services, admin: &str, field: &str) -> Vec<Value> {
    let f = field_of(s, admin, "articles", field).await;
    assert_eq!(f["field"], field, "{f}");
    let list = f["meta"]["options"]["choices"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    list.iter().map(|c| c["value"].clone()).collect()
}

// Closest test: `a_new_field_with_a_control_is_checked_and_its_values_follow_the_control` above,
// which held these checks until issue #1057; it is at the 50-line function limit, so they stand alone.
#[tokio::test]
async fn options_without_choices_keep_the_stored_choices_and_a_new_field_gets_none() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let call = |method: &'static str, path: &'static str, body: Value| {
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, method, path, Some(&admin), body).await.status }
        };
        let channels = json!({"field": "channels", "type": "json",
            "meta": {"control": "checkboxes", "options": {"choices": ["web", "mail", "print"]},
                "format": "badge", "format_options": {"colors": {"web": "green", "mail": "red"}}}});
        assert_eq!(call("POST", "/fields/articles", channels).await, 200);
        // A new field whose options leave out `choices` has no choices when it is read back (issue #999).
        let letters = json!({"field": "letters", "type": "string", "meta": {"options": {}}});
        assert_eq!(call("POST", "/fields/articles", letters).await, 200);
        assert_eq!(
            choice_values(&s, &admin, "letters").await,
            Vec::<Value>::new()
        );
        // A change whose options leave out `choices` keeps the stored ones; a body with `choices` still sets them.
        let path = "/fields/articles/channels";
        assert_eq!(
            call("PATCH", path, json!({"meta": {"options": {}}})).await,
            200
        );
        let kept = choice_values(&s, &admin, "channels").await;
        assert_eq!(kept, [json!("web"), json!("mail"), json!("print")]);
        let change = json!({"meta": {"options": {"choices": ["web", "fax"]}}});
        assert_eq!(call("PATCH", path, change).await, 200);
        let set = choice_values(&s, &admin, "channels").await;
        assert_eq!(set, [json!("web"), json!("fax")]);
        // The colour of a choice that is gone goes with it (issue #1783).
        let meta = field_of(&s, &admin, "articles", "channels").await["meta"].clone();
        assert_eq!(meta["format_options"], json!({"colors": {"web": "green"}}));
    })
    .await;
}

#[tokio::test]
async fn rich_text_is_sanitised_before_it_is_stored() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let field = json!({"field": "notes", "type": "text", "meta": {"control": "rich-text"}});
        assert_eq!(send(&s, "POST", "/fields/articles", Some(&admin), field).await.status, 200);
        let dirty = "<p onclick=\"alert(1)\">Hi <strong>there</strong></p><script>alert(2)</script><a href=\"javascript:alert(3)\">x</a><img src=x onerror=alert(4)>";
        let item = json!({"title": "R", "slug": "rich-1", "status": "draft", "notes": dirty});
        let made = send(&s, "POST", "/items/articles", Some(&admin), item).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let stored = made.body["data"]["notes"].as_str().unwrap_or_default().to_string();
        assert_eq!(
            stored, "<p>Hi <strong>there</strong></p><a rel=\"noopener noreferrer\">x</a>",
            "only the allowed markup stays, and a link with an address that can run script has none: {stored}"
        );
        let id = made.body["data"]["id"].as_i64().unwrap_or(0);
        let read = send(&s, "GET", &format!("/items/articles/{id}"), Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"]["notes"], stored.as_str(), "and that is what is read back");
    })
    .await;
}

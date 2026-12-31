//! A write links only to an item the caller may read (issue #1445; OWASP ASVS 5.0.0 V8.2.2), against real PostgreSQL: the key of a hidden item
//! and one that does not exist get the same refusal on every way to write a link column, and nothing is saved.
//!
//! New file: the closest is `relation_fields.rs`, whose `row_level_security_and_grants_apply_to_every_row_read_or_written_through_a_field`
//! holds this for the links of a list; it has no link column that a person writes, and with these tests it would be over 300 lines.

mod collections_common;
mod links_world;
mod presets_common;

use collections_common::text_file;
use headla_core::items::revisions::{Revision, UNTOLD_REASON};
use headla_core::model::recipes::RelationRequest;
use headla_core::model::rename::Change;
use headla_core::{ApiError, ApiResult, Caller, Field, FieldType, Key};
use headla_services::RenameRequest;
use headla_testkit::{with_env, AUTHOR_PW};
use links_world::{no_tag, refusal, world, World, MISSING};
use presets_common::{allow, limit, plant, read};
use serde_json::{json, Value};

impl World<'_> {
    /// Every way to write `key` into a link column is refused in the same words, and nothing is saved.
    async fn is_refused_everywhere(&self, key: &Value) {
        let version = self.version_with("posts", self.post, key).await;
        let before = self.stored().await;
        let lead = json!({"title": "New", "lead": key});
        let topic = json!({"text": "New", "topic": key});
        let changed = json!({"id": self.comment, "topic": key});
        let link = json!({"posts_id": self.post, "tags_id": key});
        for (coll, data, field) in [
            ("posts", lead.clone(), "lead"),
            (
                "posts",
                json!({"title": "New", "comments": [topic]}),
                "topic",
            ),
            ("posts_tags", link, "tags_id"),
        ] {
            let made = self.create(coll, data.clone()).await;
            assert_eq!(refusal(made), no_tag(key, field), "create {coll}: {data}");
        }
        for (data, field) in [
            (lead.clone(), "lead"),
            (json!({"comments": {"create": [topic]}}), "topic"),
            (json!({"comments": {"update": [changed]}}), "topic"),
        ] {
            let done = self.update("posts", self.post, data.clone()).await;
            assert_eq!(refusal(done), no_tag(key, field), "update: {data}");
        }
        let done = self.published(lead.clone()).await;
        assert_eq!(refusal(done), no_tag(key, "lead"), "a published draft");
        let failed = ("failed".to_string(), no_tag(key, "lead").2);
        assert_eq!(self.scheduled(lead).await, failed, "a scheduled change");
        let done = self.restored(version).await;
        assert_eq!(refusal(done), no_tag(key, "lead"), "a version put back");
        assert_eq!(self.stored().await, before, "{key}: nothing is saved");
    }
}

#[tokio::test]
async fn a_hidden_item_and_a_missing_one_are_refused_alike_on_every_way_to_link_them() {
    with_env(true, |env| async move {
        let w = world(&env).await;
        let hidden = w.hidden[0].to_value();
        w.is_refused_everywhere(&hidden).await;
        w.is_refused_everywhere(&json!(MISSING)).await;
        // The formulas and rules of the collection change nothing.
        let never = json!([{"action": "required", "when": "title == \"never\""}]);
        w.rule_of_the_lead(never).await;
        w.is_refused_everywhere(&hidden).await;
        // An item the caller may read is linked.
        let post = w.create("posts", json!({"title": "New", "lead": w.open}));
        assert_eq!(w.lead_of(post.await.unwrap()).await, w.open.to_value());
        w.published(json!({ "lead": w.open })).await.unwrap();
        assert_eq!(w.lead_of(w.post).await, w.open.to_value());
        // Who may read no tag at all links none.
        w.published(json!({ "lead": null })).await.unwrap();
        let (roles, sys) = (&env.services.roles, Caller::system(None));
        let deny = roles.set_grant("editor", "tags", "select", Some("deny"), None, &sys);
        deny.await.unwrap();
        w.is_refused_everywhere(&w.open.to_value()).await;
    })
    .await;
}

// Closest test: the one above, whose items hold no hidden link before the write.
#[tokio::test]
async fn a_link_that_stays_as_it_is_saves_although_the_caller_may_not_read_the_item() {
    for ruled in [false, true] {
        with_env(true, |env| async move {
            let w = world(&env).await;
            if ruled {
                let never = json!([{"action": "required", "when": "title == \"never\""}]);
                w.rule_of_the_lead(never).await;
            }
            let [held, other] = w.hidden.map(Key::to_value);
            let (items, sys) = (&env.services.items, Caller::system(None));
            for (coll, id, data) in [
                ("posts", w.post, json!({ "lead": held })),
                (
                    "comments",
                    w.comment,
                    json!({"topic": held, "post": w.post}),
                ),
            ] {
                items.update(coll, id, &data, &sys).await.unwrap();
            }
            let comment = |topic: &Value| json!({"id": w.comment, "text": "Same", "topic": topic});
            let form = json!({"title": "Same", "lead": held, "comments": [comment(&held)]});
            w.update("posts", w.post, form).await.unwrap();
            let same = json!({"title": "Same", "lead": held});
            w.published(same.clone()).await.unwrap();
            assert_eq!(w.scheduled(same).await.0, "done");
            assert_eq!(w.lead_of(w.post).await, held);
            let title = read(&env, "posts", w.post, "title,comments.text").await;
            assert_eq!(
                title,
                json!({"title": "Same", "comments": [{"text": "Same"}]})
            );
            // The version in which the post got that link: its title comes back, the link stays.
            let revisions = &env.services.revisions;
            let all = revisions.list("posts", w.post, (50, 0), &sys).await;
            let linked = |r: &&Revision| r.data["title"] == "Post" && r.data["lead"] == held;
            let version = all.unwrap().iter().find(linked).unwrap().version;
            w.restored(version).await.unwrap();
            let post = read(&env, "posts", w.post, "title,lead").await;
            assert_eq!(post, json!({"title": "Post", "lead": held}));
            // Another hidden item is a change.
            let before = w.stored().await;
            for (data, field) in [
                (json!({"title": "Other", "lead": other}), "lead"),
                (json!({ "comments": [comment(&other)] }), "topic"),
            ] {
                let done = w.update("posts", w.post, data).await;
                assert_eq!(refusal(done), no_tag(&other, field));
            }
            assert_eq!(w.stored().await, before);
        })
        .await;
    }
}

// Closest test: `a_link_has_the_preset_of_the_row_that_holds_it` in `presets_links.rs`; its presets fill a text, never a link.
#[tokio::test]
async fn a_link_that_a_preset_fills_in_is_not_the_callers_choice() {
    with_env(true, |env| async move {
        let w = world(&env).await;
        let filled = w.hidden[0].to_value();
        let preset = async |key: &Value| {
            plant(&env, "editor", ("posts", "insert"), json!({ "lead": key })).await;
        };
        preset(&filled).await;
        let post = w.create("posts", json!({"title": "New"})).await.unwrap();
        assert_eq!(w.lead_of(post).await, filled);
        let chosen = w.create("posts", json!({"title": "New", "lead": filled}));
        assert_eq!(refusal(chosen.await), no_tag(&filled, "lead"));
        // The preset names an item that is gone: no text of the database reaches the answer.
        preset(&json!(MISSING)).await;
        let gone = w.create("posts", json!({"title": "New"})).await;
        let gone: ApiError = gone.unwrap_err();
        assert_eq!(gone.code(), "UNKNOWN_REFERENCE");
        let said = gone.public_message();
        assert_eq!(said, "A link points to an item that does not exist.");
    })
    .await;
}

// Closest test: the first one above, where every tag is there before the write.
#[tokio::test]
async fn an_item_that_the_same_save_makes_before_the_link_can_be_linked() {
    with_env(true, |env| async move {
        let w = world(&env).await;
        w.with_codes().await;
        let [own, next, none] = [(); 3].map(|()| Key::random().to_value());
        let body = |made: &Value, linked: &Value| {
            json!({"title": "New", "codes": {"create": [{"id": made, "name": "own"}]},
                   "remarks": [{"text": "about it", "code": linked}]})
        };
        let post = w.create("posts", body(&own, &own)).await.unwrap();
        let got = read(&env, "posts", post, "codes.name,remarks.code").await;
        assert_eq!(got["remarks"][0]["code"], own);
        assert_eq!(got["codes"], json!([{"name": "own"}]));
        let other = w.create("posts", body(&next, &none)).await;
        let (code, field, said) = refusal(other);
        assert_eq!((code, field.as_str()), ("UNKNOWN_REFERENCE", "code"));
        assert!(said.ends_with("in \"codes\" to link."), "{said}");
    })
    .await;
}

/// `done` is refused for a link in a field the caller may not read: the answer names neither the field nor the key, and the log the field only.
fn is_refused_without_a_name<T: std::fmt::Debug>(done: ApiResult<T>, what: &str) {
    let refused = done.unwrap_err();
    let reason = refused.unseen_reason().unwrap_or_default().to_string();
    assert!(reason.contains("\"lead\""), "{what}: {reason}");
    let general = ("UNKNOWN_REFERENCE", String::new(), NO_NAME.to_string());
    assert_eq!(refusal(Err::<T, _>(refused)), general, "{what}");
}

const NO_NAME: &str =
    "This item can't be saved: a value that your role may not see is a link to nothing. Ask an administrator.";

// Issue #1524. Closest test: the first one above, whose editor reads the link column, so each refusal may name it.
#[tokio::test]
async fn a_saved_link_in_a_field_the_caller_may_not_read_is_refused_without_its_name_and_key() {
    with_env(true, |env| async move {
        let w = world(&env).await;
        let sys = Caller::system(None);
        let on_files = RelationRequest {
            collection: "files".into(),
            related: "tags".into(),
            field: Some("lead".into()),
            ..Default::default()
        };
        let made = env.services.schema.create_relation("m2o", &on_files, &sys);
        made.await.unwrap();
        let file = text_file(&env, "plain words").await;
        let file = file.number().unwrap();
        allow(&env, "editor", &["files"]).await;
        for coll in ["posts", "files"] {
            limit(&env, "editor", (coll, "select"), Some(&["id", "title"])).await;
        }
        for key in [w.hidden[0].to_value(), json!(MISSING)] {
            let version = w.version_with("posts", w.post, &key).await;
            let of_file = w.version_with("files", file.into(), &key).await;
            let before = w.stored().await;
            is_refused_without_a_name(w.restored(version).await, "a version");
            let back = env.services.files.restore(file, of_file, &w.editor).await;
            is_refused_without_a_name(back, "a version of a file");
            let lead = json!({ "lead": key });
            is_refused_without_a_name(w.published(lead.clone()).await, "a draft");
            let failed = ("failed".to_string(), NO_NAME.to_string());
            assert_eq!(w.scheduled(lead.clone()).await, failed);
            // Who sends the link names the field and the key themselves.
            let sent = w.update("posts", w.post, lead).await;
            assert_eq!(refusal(sent), no_tag(&key, "lead"));
            assert_eq!(w.stored().await, before, "{key}: nothing is saved");
        }
    })
    .await;
}

// Issue #1568. Closest test: the one above, whose editor may not read the link, so the reason is a general one from the start. It cannot be
// extended: here the person who set the change reads the link, and it is another person who may not.
#[tokio::test]
async fn the_reason_of_a_failed_schedule_is_told_only_to_who_may_read_its_fields() {
    with_env(true, |env| async move {
        let w = world(&env).await;
        allow(&env, "author", &["posts"]).await;
        let may_read = async |columns: &[&str]| {
            limit(&env, "author", ("posts", "select"), Some(columns)).await;
        };
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let told = async |who: &Caller| {
            let all = env.services.revisions.schedules("posts", w.post, who).await;
            all.unwrap().remove(0).error.unwrap()
        };
        let key = w.hidden[0].to_value();
        let full = no_tag(&key, "lead").2;
        let failed = ("failed".to_string(), full.clone());
        assert_eq!(w.scheduled(json!({ "lead": key })).await, failed);
        may_read(&["title"]).await;
        let general = "This change could not be made, for a reason about a value that your role may not see. Ask an administrator.";
        assert_eq!(told(&author).await, general);
        may_read(&["title", "lead"]).await;
        assert_eq!(told(&author).await, full);
        // The reason follows its field to a new key: who reads the field still gets it, and nobody else does.
        let renamed = Change::Field {
            collection: "posts".into(),
            old: "lead".into(),
            new: "main".into(),
        };
        let (at_once, sys) = (RenameRequest { alias_days: 0 }, Caller::system(None));
        let done = env.services.schema.rename(renamed, at_once, &sys).await;
        done.unwrap();
        assert_eq!(told(&author).await, full);
        may_read(&["title"]).await;
        assert_eq!(told(&author).await, general);
        assert_eq!(told(&w.editor).await, full);
        // A field made later under the same key is another field: who reads it is not told what the reason said of the old one (issue #1641).
        let schema = &env.services.schema;
        schema.delete_field("posts", "main", &sys).await.unwrap();
        let again = Field::new("main", FieldType::String);
        schema.create_field("posts", again, &sys).await.unwrap();
        may_read(&["title", "main"]).await;
        assert_eq!(told(&author).await, UNTOLD_REASON);
        assert_eq!(told(&w.editor).await, UNTOLD_REASON);
    })
    .await;
}

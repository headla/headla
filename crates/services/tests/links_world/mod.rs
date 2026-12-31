//! The world of the tests about links to items the caller may not read (issues #1445 and #1524): a blog, an editor who sees no tag called
//! "secret", and each way that editor writes a link.

use super::collections_common::{blog, collection_of};
use super::presets_common::{allow, read};
use headla_core::items::revisions::NewSchedule;
use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiResult, Caller, Key};
use headla_services::FieldPatch;
use headla_testkit::{Env, EDITOR_PW};
use serde_json::{json, Value};

/// A key that no tag has.
pub const MISSING: i64 = 987_654;

/// The blog of `relation_fields.rs`, where a post also has a `lead` tag and a comment a `topic` tag (both many-to-one). The editor may do
/// everything there, but sees no tag called "secret".
pub struct World<'a> {
    pub env: &'a Env,
    pub editor: Caller,
    /// A tag the editor reads, and two it does not.
    pub open: Key,
    pub hidden: [Key; 2],
    pub post: Key,
    pub comment: Key,
}

pub async fn world(env: &Env) -> World<'_> {
    let sys = Caller::system(None);
    blog(env, &sys).await;
    for (collection, field) in [("posts", "lead"), ("comments", "topic")] {
        let request = RelationRequest {
            collection: collection.into(),
            related: "tags".into(),
            field: Some(field.into()),
            ..Default::default()
        };
        let made = env.services.schema.create_relation("m2o", &request, &sys);
        made.await.unwrap();
    }
    allow(env, "editor", &["posts", "comments", "tags", "posts_tags"]).await;
    let see = json!({"role": "editor", "collection": "tags", "privilege": "select", "name": "no secrets",
                     "using": {"name": {"_neq": "secret"}}});
    let roles = &env.services.roles;
    roles.save_row_policy(None, &see, &sys).await.unwrap();
    let made = async |coll: &str, data: Value| {
        let made = env.services.items.create(coll, &data, &sys).await;
        made.unwrap()
    };
    World {
        env,
        editor: env.caller("editor@example.com", EDITOR_PW).await.unwrap(),
        open: made("tags", json!({"name": "news"})).await,
        hidden: [
            made("tags", json!({"name": "secret"})).await,
            made("tags", json!({"name": "secret"})).await,
        ],
        post: made("posts", json!({"title": "Post"})).await,
        comment: made("comments", json!({"text": "Comment"})).await,
    }
}

/// The refusal of a write that names `key` in the link `field`: its code, its field and what it says, in full.
pub fn no_tag(key: &Value, field: &str) -> (&'static str, String, String) {
    let said = format!("There is no item {key} in \"tags\" to link.");
    ("UNKNOWN_REFERENCE", field.into(), said)
}

pub fn refusal<T: std::fmt::Debug>(done: ApiResult<T>) -> (&'static str, String, String) {
    let refused = done.unwrap_err();
    assert_eq!(refused.status(), 400, "{refused:?}");
    let fields: Vec<String> = (refused.field_errors().into_iter())
        .map(|e| e.field)
        .collect();
    (refused.code(), fields.join(","), refused.public_message())
}

impl World<'_> {
    pub async fn create(&self, coll: &str, data: Value) -> ApiResult<Key> {
        let items = &self.env.services.items;
        items.create(coll, &data, &self.editor).await
    }

    pub async fn update(&self, coll: &str, id: Key, data: Value) -> ApiResult<()> {
        let items = &self.env.services.items;
        items.update(coll, id, &data, &self.editor).await
    }

    /// Everything the collections hold.
    pub async fn stored(&self) -> Vec<String> {
        let sql = "SELECT to_jsonb(p)::text FROM posts p UNION ALL SELECT to_jsonb(c)::text FROM comments c
             UNION ALL SELECT to_jsonb(t)::text FROM tags t UNION ALL SELECT to_jsonb(j)::text FROM posts_tags j ORDER BY 1";
        let rows = sqlx::query_scalar(sql).fetch_all(&self.env.db.pool);
        rows.await.unwrap()
    }

    /// Save the draft `data` of the post and publish it, as the editor.
    pub async fn published(&self, data: Value) -> ApiResult<()> {
        let revisions = &self.env.services.revisions;
        let saved = revisions.save_draft("posts", self.post, &data, &self.editor);
        saved.await.unwrap();
        let done = self.env.publish_draft("posts", self.post, &self.editor);
        done.await
    }

    /// Schedule the change `data` of the post as the editor and run it: the state it ends in, and the reason.
    pub async fn scheduled(&self, data: Value) -> (String, String) {
        let revisions = &self.env.services.revisions;
        let new = NewSchedule {
            run_at: "2030-06-01T00:00:00Z".into(),
            action: "change".into(),
            changes: Some(data),
            draft_version: None,
        };
        let set = revisions.schedule("posts", self.post, &new, &self.editor);
        let id = set.await.unwrap().id;
        sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 minute' WHERE state = 'pending'")
            .execute(&self.env.db.pool)
            .await
            .unwrap();
        assert_eq!(revisions.run_due().await.unwrap(), 1);
        let all = revisions.schedules("posts", self.post, &self.editor).await;
        let run = all.unwrap().into_iter().find(|s| s.id == id).unwrap();
        (run.state, run.error.unwrap_or_default())
    }

    /// The version of the item `id` of `coll` in which its lead was `key`; the lead is empty again after it, and a key that no tag has is that
    /// of a tag that was there then.
    pub async fn version_with(&self, coll: &str, id: Key, key: &Value) -> i32 {
        let (services, sys) = (&self.env.services, Caller::system(None));
        let items = &services.items;
        let gone = key == MISSING;
        if gone {
            let tag = json!({"id": key, "name": "gone"});
            items.create("tags", &tag, &sys).await.unwrap();
        }
        let lead = json!({ "lead": key });
        items.update(coll, id, &lead, &sys).await.unwrap();
        let newest = services.revisions.list(coll, id, (1, 0), &sys).await;
        let version = newest.unwrap()[0].version;
        let none = json!({ "lead": null });
        items.update(coll, id, &none, &sys).await.unwrap();
        if gone {
            let tag = Key::Number(MISSING);
            items.delete("tags", tag, &sys).await.unwrap();
        }
        version
    }

    /// Put the version `version` of the post back, as the editor.
    pub async fn restored(&self, version: i32) -> ApiResult<()> {
        let revisions = &self.env.services.revisions;
        let done = revisions.restore("posts", self.post, version, &self.editor);
        done.await
    }

    pub async fn lead_of(&self, post: Key) -> Value {
        read(self.env, "posts", post, "lead").await["lead"].clone()
    }

    /// `codes`, a collection with UUID keys, which the editor gives itself (a number key it may not, issue #1851): a post has a list of them and
    /// a comment one `code`. After its `codes` a post has `remarks`, a second list of comments. The editor may do everything there.
    pub async fn with_codes(&self) {
        let (schema, sys) = (&self.env.services.schema, Caller::system(None));
        let codes = collection_of("codes", "uuid4", "name", false);
        schema.create_collection(codes, &sys).await.unwrap();
        for (kind, [from, to], field, alias) in [
            ("m2m", ["posts", "codes"], None, Some("codes")),
            ("m2o", ["comments", "codes"], Some("code"), None),
            (
                "o2m",
                ["posts", "comments"],
                Some("remark_of"),
                Some("remarks"),
            ),
        ] {
            let request = RelationRequest {
                collection: from.into(),
                related: to.into(),
                field: field.map(String::from),
                alias: alias.map(String::from),
                ..Default::default()
            };
            schema.create_relation(kind, &request, &sys).await.unwrap();
        }
        allow(self.env, "editor", &["codes", "posts_codes"]).await;
    }

    /// Give the field `lead` the rules `rules`.
    pub async fn rule_of_the_lead(&self, rules: Value) {
        let (schema, sys) = (&self.env.services.schema, Caller::system(None));
        let patch = FieldPatch {
            rules: Some(rules),
            ..Default::default()
        };
        let changed = schema.update_field("posts", "lead", &patch, &sys);
        changed.await.unwrap();
    }
}

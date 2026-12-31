//! Test fixture for a one-to-one over the in-memory fakes: users, each with at most one profile. `profiles.user` holds the
//! key (an `o2o`), `users.profile` shows the one profile (an `o2o-inverse`).

use crate::testing::{role, services, Fakes};
use crate::Services;
use headla_core::model::relations;
use headla_core::model::types::string;
use headla_core::*;

fn collection(name: &str, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: name.into(),
        fields: all,
        ..Default::default()
    }
}

/// The data model: `users` (name, profile), `profiles` (bio, user); the grants are `grants`.
pub fn snap(grants: Vec<Grant>) -> Snapshot {
    let mut user = relations::kind("o2o")
        .map(|k| k.define("user", "users"))
        .unwrap_or_default_field();
    user.required = false;
    let mut profile = relations::kind("o2o-inverse")
        .map(|k| k.define("profile", "profiles"))
        .unwrap_or_default_field();
    profile.related_field = Some("user".into());
    Snapshot {
        collections: vec![
            collection("users", vec![Field::new("name", string::TYPE), profile]),
            collection("profiles", vec![Field::new("bio", string::TYPE), user]),
        ],
        roles: vec![role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    }
}

trait OrDefault {
    fn unwrap_or_default_field(self) -> Field;
}

impl OrDefault for Option<Field> {
    fn unwrap_or_default_field(self) -> Field {
        self.unwrap_or_else(|| Field::new("missing", string::TYPE))
    }
}

/// Services over fakes with two users (1 Ada, 2 Bo) and three profiles: profile 1 belongs to Ada, 2 to nobody, 3 to nobody.
pub async fn world(grants: Vec<Grant>) -> (Services, Fakes) {
    let (s, f) = services(snap(grants));
    let sys = Caller::system(None);
    let items = &s.items;
    for name in ["Ada", "Bo"] {
        items
            .create("users", &serde_json::json!({ "name": name }), &sys)
            .await
            .ok();
    }
    items
        .create(
            "profiles",
            &serde_json::json!({"bio": "ada bio", "user": 1}),
            &sys,
        )
        .await
        .ok();
    for bio in ["spare one", "spare two"] {
        items
            .create("profiles", &serde_json::json!({ "bio": bio }), &sys)
            .await
            .ok();
    }
    f.items
        .link_reads
        .lock()
        .map(|mut r| r.clear())
        .unwrap_or_default();
    f.items
        .target_reads
        .lock()
        .map(|mut r| r.clear())
        .unwrap_or_default();
    f.items
        .batches
        .lock()
        .map(|mut n| *n = 0)
        .unwrap_or_default();
    (s, f)
}

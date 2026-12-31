//! Demo collections: authors, articles and the single-item site settings.

use crate::model::{CollectionPatch, NewCollection};
use crate::Services;
use headla_core::model::types;
use headla_core::*;
use serde_json::json;

fn field(name: &str, t: FieldType, set: impl FnOnce(&mut Field)) -> Field {
    let mut f = Field::new(name, t);
    set(&mut f);
    f
}

/// A hidden, read-only timestamp Headla fills in (`date-created` / `date-updated`).
fn stamp(name: &str, kind: &str) -> Field {
    field(name, types::date_time::TYPE, |f| {
        f.kind = Some(kind.into());
        f.readonly = true;
        f.set_hidden(true);
    })
}

fn authors() -> NewCollection {
    NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "authors".into(),
        is_single: false,
        icon: "users".into(),
        color: "#6741D9".into(),
        description: "People who write articles".into(),
        fields: vec![
            field("name", types::string::TYPE, |f| f.required = true),
            field("email", types::string::TYPE, |f| f.unique = true),
            Field::new("bio", types::text::TYPE),
            field("user_id", types::uuid::TYPE, |f| {
                f.set_hidden(true);
                // Named "User" (not "User ID") where an owner is picked from it (issue #245).
                f.label = Some("User".into());
                f.help_text = "The signed-in user who writes as this author".into();
                // It points at the users, so it is chosen by name or email and never typed as an id, and only a person's id is saved
                // in it (issue #393).
                f.related_collection = Some(headla_core::users::link::USERS.into());
            }),
            stamp("date_created", "date-created"),
        ],
    }
}

fn articles() -> NewCollection {
    let fields = vec![
        // Every empty field of a new article says what goes in it (issue #341); the defaults of the type are read on the tagline of the site.
        field("title", types::string::TYPE, |f| {
            f.required = true;
            f.control_options = json!({"placeholder": "Article title"});
        }),
        field("slug", types::string::TYPE, |f| {
            f.unique = true;
            // Always a slug, made from the title until it is typed by hand (issue #278).
            f.control = Some("slug".into());
            f.control_options = json!({"follows": "title", "placeholder": "made-from-the-title"});
        }),
        field("status", types::string::TYPE, |f| {
            f.required = true;
            f.choices = vec!["published".into(), "draft".into(), "archived".into()];
            f.default_value = json!("draft");
            // A dropdown and a badge with a colour for each state (the words stay: colour is never alone).
            let colors = json!({"published": "green", "draft": "grey", "archived": "orange"});
            f.control = Some("dropdown".into());
            f.control_options = json!({"colors": colors});
            f.format = Some("badge".into());
            f.format_options = json!({"colors": colors});
        }),
        // The author is a detail of the article, like its status (issue #495).
        field("author", types::m2o::TYPE, |f| {
            f.related_collection = Some("authors".into());
            // A new article starts with its writer: the author whose `user_id` is the signed-in person (issue #317).
            f.control_options = json!({"default_to_me": true});
        }),
        field("body", types::text::TYPE, |f| {
            f.control = Some("markdown".into());
            f.control_options = json!({"placeholder": "Start writing the article here."});
            // An article is found by the words of its text too (issue #293).
            f.full_text = true;
        }),
        field("views", types::integer::TYPE, |f| {
            f.default_value = json!(0);
            // A counter is not typed in on the writing form (issue #317).
            f.readonly = true;
        }),
        field("featured", types::boolean::TYPE, |f| {
            f.default_value = json!(false)
        }),
        field("published_on", types::date_time::TYPE, |f| {
            f.format = Some("relative-date".into());
            // Filled in with the time when the status becomes published (issue #317).
            f.control_options = json!({"set_when_field": "status", "set_when_value": "published"});
        }),
        field("tags", types::json::TYPE, |f| {
            f.control = Some("tags".into());
            f.control_options = json!({"suggestions": ["guide", "news", "api"], "lowercase": true});
        }),
        stamp("date_created", "date-created"),
        stamp("date_updated", "date-updated"),
    ];
    NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "articles".into(),
        is_single: false,
        icon: "file-text".into(),
        color: "#1971C2".into(),
        description: "Blog posts and news".into(),
        fields,
    }
}

fn site_settings() -> NewCollection {
    NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "site_settings".into(),
        is_single: true,
        icon: "globe".into(),
        color: "#E8590C".into(),
        description: "Global settings for the website".into(),
        fields: vec![
            field("site_name", types::string::TYPE, |f| {
                f.required = true;
                f.default_value = json!("My Site");
            }),
            Field::new("tagline", types::string::TYPE),
            Field::new("contact_email", types::string::TYPE),
            field("maintenance_mode", types::boolean::TYPE, |f| {
                f.default_value = json!(false)
            }),
        ],
    }
}

/// The field that names an item, and what one item and several are called (issue #316).
fn titled(field: &str, one: &str, many: &str) -> CollectionPatch {
    CollectionPatch {
        title_field: Some(Some(field.into())),
        singular: Some(one.into()),
        plural: Some(many.into()),
        ..Default::default()
    }
}

pub(super) async fn create(s: &Services, sys: &Caller) -> ApiResult<()> {
    s.schema.create_collection(authors(), sys).await?;
    s.schema
        .update_collection("authors", &titled("name", "Author", "Authors"), sys)
        .await?;
    s.schema.create_collection(articles(), sys).await?;
    // The cover picture, made after the rest so it comes last in the form and in the table: a link to the media library, chosen with the
    // image control, filling a row like the body does (issue #1379).
    let cover = field("cover", types::m2o::TYPE, |f| {
        f.related_collection = Some("files".into());
        f.control = Some("image".into());
        f.width = Some(Width::Full);
    });
    s.schema.create_field("articles", cover, sys).await?;
    s.schema
        .update_collection("articles", &titled("title", "Article", "Articles"), sys)
        .await?;
    s.schema.create_collection(site_settings(), sys).await?;
    // The demo's label is data: the admin shows it in its own language (issue #1324).
    let names = CollectionPatch {
        label: Some("Site settings".into()),
        singular: Some("Setting".into()),
        plural: Some("Settings".into()),
        ..Default::default()
    };
    s.schema
        .update_collection("site_settings", &names, sys)
        .await
}

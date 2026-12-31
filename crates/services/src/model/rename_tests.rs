//! Renaming a key through the schema service (issue #2): who may, what is checked, what is shown before, and what is recorded.

use super::Request;
use crate::testing::{actions, services, Log};
use headla_core::model::aliases::Translated;
use headla_core::model::rename::Change;
use headla_core::*;

fn snap() -> Snapshot {
    let mut articles = Collection {
        collection: "articles".into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    articles.label = Some("Posts".into());
    let people = Collection {
        collection: "people".into(),
        fields: vec![Field::primary_key()],
        ..Default::default()
    };
    Snapshot {
        collections: vec![articles, people],
        ..Default::default()
    }
}

fn collection(old: &str, new: &str) -> Change {
    Change::Collection {
        old: old.into(),
        new: new.into(),
    }
}

/// The field rename of these tests: `articles.title` becomes `articles.headline`.
fn title_to_headline() -> Change {
    Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "headline".into(),
    }
}

/// The second rename made is the field rename, with its own collection and old key then new; its log entry holds the same keys (issue #425).
fn the_field_rename_is_recorded(made: &[Change], log: &Log) {
    assert_eq!(made.get(1), Some(&title_to_headline()));
    let second = log.lock().ok().and_then(|l| l.get(1).cloned());
    assert_eq!(
        second.map(|a| (a.before, a.after)),
        Some((
            Some(serde_json::json!({"key": "title"})),
            Some(serde_json::json!({"key": "headline"}))
        ))
    );
}

fn request(days: u32) -> Request {
    Request { alias_days: days }
}

#[tokio::test]
async fn a_rename_is_made_logged_and_the_caches_are_cleared() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let impact = s
        .schema
        .rename(collection("articles", "posts"), request(30), &sys)
        .await;
    assert!(impact.is_ok(), "{impact:?}");
    // A rename is its own action (issue #225), so the activity list finds renames without opening entries.
    assert_eq!(actions(&f.log), vec!["rename collections posts"]);
    let entry = f.log.lock().ok().and_then(|l| l.first().cloned());
    assert_eq!(
        entry.map(|a| (a.before, a.after)),
        Some((
            Some(serde_json::json!({"key": "articles"})),
            Some(serde_json::json!({"key": "posts"}))
        ))
    );
    s.schema
        .rename(title_to_headline(), request(0), &sys)
        .await
        .unwrap_or_else(|e| panic!("the field rename failed: {e:?}"));
    assert_eq!(
        actions(&f.log),
        vec![
            "rename collections posts",
            "rename fields articles.headline"
        ]
    );
    let made = f
        .schema
        .renames
        .lock()
        .map(|r| r.clone())
        .unwrap_or_default();
    assert_eq!(made.len(), 2);
    assert_eq!(made[0], collection("articles", "posts"));
    the_field_rename_is_recorded(&made, &f.log);
    // The policies are made again inside the transaction of the rename; nothing is left to rebuild.
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(0));
}

#[tokio::test]
async fn a_rename_needs_the_schema_permission_and_a_good_name() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    for (who, change, days) in [
        (Caller::anon(), collection("articles", "posts"), 0),
        (sys.clone(), collection("articles", "people"), 0),
        (sys.clone(), collection("articles", "Posts"), 0),
        (sys.clone(), collection("articles", "users"), 0),
        (sys.clone(), collection("nothing", "posts"), 0),
        (sys.clone(), collection("articles", "posts"), 366),
    ] {
        let done = s.schema.rename(change.clone(), request(days), &who).await;
        assert!(done.is_err(), "{change:?} {days}");
    }
    assert!(
        actions(&f.log).is_empty(),
        "a refused rename changes nothing"
    );
}

#[tokio::test]
async fn the_preview_changes_nothing_and_says_what_follows() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let change = Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "headline".into(),
    };
    let impact = s.schema.rename_impact(change.clone(), &sys).await;
    assert!(impact.is_ok(), "{impact:?}");
    assert!(actions(&f.log).is_empty());
    let clash = Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "id".into(),
    };
    assert!(s.schema.rename_impact(clash, &sys).await.is_err());
    assert!(s
        .schema
        .rename_impact(change, &Caller::anon())
        .await
        .is_err());
}

/// Closest test: `a_rename_is_made_logged_and_the_caches_are_cleared` (it does not look at the end of the period); the end
/// of the old key's period is `alias_days` whole days after the clock (the rename reads the wall clock, so the test brackets
/// it), and a full year is still allowed (365, not 366).
#[tokio::test]
async fn the_old_key_works_for_exactly_the_days_asked() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let before = i64::try_from(crate::shared::clock::now_secs()).unwrap_or(0);
    for (change, days) in [
        (collection("articles", "posts"), 30),
        (collection("people", "users2"), 365),
        (title_to_headline(), 0),
    ] {
        s.schema
            .rename(change, request(days), &sys)
            .await
            .unwrap_or_else(|e| panic!("{days} days: {e:?}"));
    }
    let after = i64::try_from(crate::shared::clock::now_secs()).unwrap_or(0);
    let untils = f
        .schema
        .untils
        .lock()
        .map(|u| u.clone())
        .unwrap_or_default();
    assert_eq!(untils.len(), 3);
    for (until, days) in untils.iter().zip([30, 365, 0]) {
        match (until, days) {
            (None, 0) => {}
            (Some(u), d) if d > 0 => {
                let span = i64::from(d) * 86_400;
                assert!((before + span..=after + span).contains(u), "{d} days: {u}");
            }
            other => panic!("{other:?}"),
        }
    }
}

/// An old key of a field of `articles` that works for ever.
fn alias(old: &str, new: &str) -> KeyAlias {
    KeyAlias {
        kind: AliasKind::Field,
        collection: "articles".into(),
        old_key: old.into(),
        new_key: new.into(),
        expires: i64::MAX,
        created: 0,
    }
}

/// What the log says of a caller who may not use `articles.headline`.
const NO_HEADLINE: &str = "You don't have permission to use field \"headline\" in \"articles\".";

/// The query of a list of items in the order of `sort`.
fn sorted_by(sort: &str) -> Vec<(String, String)> {
    vec![("sort".to_string(), sort.to_string())]
}

// No earlier test of this crate asks for the old keys; `the_old_key_of_a_hidden_field_answers_as_a_missing_one` (`headla`) does through HTTP.
/// Issue #1429: an old key is read for a caller who may use the field; for anyone else the log can say what was kept from them.
#[tokio::test]
async fn an_old_key_is_read_for_who_may_use_the_field_and_withheld_from_others() {
    let mut snap = snap();
    snap.aliases = vec![alias("title", "headline"), alias("text", "body")];
    let mut grant = Grant::whole(ANON_ROLE, "articles", "select", "allow");
    grant.columns = Some(vec!["body".into()]);
    snap.grants = vec![grant];
    let (s, _) = services(snap.clone());
    let old = s.schema.old_keys().await.unwrap().expect("two old keys");
    let sorted = |t: &Option<Translated>| {
        t.as_ref()
            .and_then(|t| Some(t.query.as_ref()?[0].1.clone()))
    };
    let refusal = NO_HEADLINE;
    let (admin, anon) = (Caller::system(None), Caller::anon());
    for (who, sent, want, withheld) in [
        (&admin, "title,text", Some("headline,body"), None),
        (&anon, "title,text", Some("title,body"), Some(refusal)),
        (&anon, "title", None, Some(refusal)),
        (&anon, "text", Some("body"), None),
        (&anon, "nope", None, None),
    ] {
        let q = sorted_by(sent);
        let parts = ("GET", "/items/articles", Some(q.as_slice()), None);
        assert_eq!(old.named(parts), sent != "nope", "{sent}");
        let read = old.read(parts, who);
        assert_eq!(sorted(&read.now).as_deref(), want, "{sent}");
        let withheld: Vec<_> = withheld
            .map(|w: &str| ("title".into(), w.into()))
            .into_iter()
            .collect();
        assert_eq!(read.withheld, withheld, "{sent}");
    }
    // The refusal of a collection says so itself, so its old key is not one the log has to explain.
    let mut posts = alias("posts", "articles");
    (posts.kind, posts.collection) = (AliasKind::Collection, String::new());
    snap.aliases = vec![posts];
    snap.grants.clear();
    let (s, _) = services(snap);
    let old = s.schema.old_keys().await.unwrap().expect("an old key");
    let parts = ("GET", "/items/posts", None, None);
    let read = old.read(parts, &anon);
    assert_eq!((old.named(parts), read.now), (true, None));
    assert_eq!(read.withheld, vec![]);
}

// Closest test: `an_old_key_is_read_for_who_may_use_the_field_and_withheld_from_others`, at the length limit of a function; there a request
// uses an old key in one part only.
/// Issue #1604: one part of a request may use an old key and another may not, so the log has to explain the second.
#[tokio::test]
async fn an_old_key_withheld_in_one_part_is_named_although_another_part_used_it() {
    let mut snap = snap();
    snap.aliases = vec![alias("title", "headline")];
    let mut may_fill = Grant::whole(ANON_ROLE, "articles", "insert", "allow");
    may_fill.columns = Some(vec!["headline".into()]);
    snap.grants = vec![may_fill];
    let (s, _) = services(snap);
    let old = s.schema.old_keys().await.unwrap().expect("an old key");
    let (q, body) = (sorted_by("title"), serde_json::json!({"title": "x"}));
    let parts = ("POST", "/items/articles", Some(q.as_slice()), Some(&body));
    let read = old.read(parts, &Caller::anon());
    let sent = read.now.and_then(|t| Some((t.query?, t.body?)));
    let filled = serde_json::json!({"headline": "x"});
    assert_eq!(sent, Some((q.clone(), filled)));
    assert_eq!(read.withheld, vec![("title".into(), NO_HEADLINE.into())]);
}

/// Issue #1460: only a `PATCH` of a single-item collection may be the write that makes its item. The closest test is the one above; it is at
/// the size limit of a function.
#[tokio::test]
async fn only_a_patch_of_a_single_item_collection_may_make_its_item() {
    let mut snap = snap();
    snap.aliases = vec![KeyAlias {
        kind: AliasKind::Collection,
        collection: String::new(),
        ..alias("posts", "articles")
    }];
    for (is_single, method, path, want) in [
        (true, "PATCH", "/items/posts", Some("articles")),
        (false, "PATCH", "/items/posts", None),
        (true, "POST", "/items/posts", None),
        (true, "PATCH", "/items/posts/1", None),
        (true, "PATCH", "/fields/posts", None),
        (true, "PATCH", "/items/articles", None),
    ] {
        snap.collections[0].is_single = is_single;
        let (s, _) = services(snap.clone());
        let old = s.schema.old_keys().await.unwrap().expect("an old key");
        let found = old.single((method, path, None, None));
        assert_eq!(found.as_deref(), want, "{is_single} {method} {path}");
    }
}

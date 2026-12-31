//! Demo grants and row policies: anon reads published articles and authors
//! without email; editors write all content and every file; authors write their own articles
//! and change only the files they uploaded (issue #578); a delete grant on files would reach only their own files too (issue #742).

use super::DemoRoles;
use headla_core::*;
use serde_json::{json, Value};

const ALL: [&str; 4] = ["select", "insert", "update", "delete"];

fn allow(role: &str, coll: &str, privileges: &[&str], columns: Option<&[&str]>) -> Vec<Grant> {
    privileges
        .iter()
        .map(|p| Grant {
            id: 0,
            role_id: role.into(),
            collection: coll.into(),
            privilege: p.to_string(),
            effect: "allow".into(),
            columns: columns.map(|c| c.iter().map(|s| s.to_string()).collect()),
            presets: None,
        })
        .collect()
}

pub(super) fn grants(roles: &DemoRoles) -> Vec<Grant> {
    let public_author: &[&str] = &["id", "name", "bio"];
    [
        allow(ANON_ROLE, "articles", &["select"], None),
        allow(ANON_ROLE, "authors", &["select"], Some(public_author)),
        allow(ANON_ROLE, "site_settings", &["select"], None),
        allow(
            AUTHENTICATED_ROLE,
            "authors",
            &["select"],
            Some(public_author),
        ),
        allow(AUTHENTICATED_ROLE, "site_settings", &["select"], None),
        allow(&roles.editor, "articles", &ALL, None),
        allow(&roles.editor, "authors", &ALL, None),
        allow(&roles.editor, "site_settings", &["select", "update"], None),
        allow(
            &roles.author,
            "articles",
            &["select", "insert", "update"],
            None,
        ),
        allow(&roles.author, "authors", &["select"], None),
        allow(&roles.editor, "files", &ALL, None),
        allow(
            &roles.author,
            "files",
            &["select", "insert", "update"],
            None,
        ),
    ]
    .concat()
}

/// One row policy of `role` on a collection for one privilege.
fn rule(
    role: &str,
    (collection, privilege): (&str, &str),
    name: &str,
    using: Option<Value>,
    check: Option<Value>,
) -> RowPolicy {
    RowPolicy {
        id: 0,
        role_id: role.into(),
        collection: collection.into(),
        privilege: privilege.into(),
        name: name.into(),
        using_expr: using,
        check_expr: check,
    }
}

pub(super) fn row_policies(roles: &DemoRoles) -> Vec<RowPolicy> {
    let own = json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}});
    let published = json!({"status": {"_eq": "published"}});
    let mut all = vec![
        rule(
            ANON_ROLE,
            ("articles", "select"),
            "published only",
            Some(published.clone()),
            None,
        ),
        rule(
            &roles.author,
            ("articles", "select"),
            "published or own",
            Some(json!({"_or": [published, own.clone()]})),
            None,
        ),
        rule(
            &roles.author,
            ("articles", "insert"),
            "own articles",
            None,
            Some(own.clone()),
        ),
        rule(
            &roles.author,
            ("articles", "update"),
            "own articles",
            Some(own.clone()),
            Some(own),
        ),
    ];
    all.extend(own_files(&roles.author));
    all
}

/// The author changes only the files the author uploaded (issue #578); every file is still read. The author role has no delete grant on
/// files today, and a delete grant added later reaches only the author's own files too (issue #742). The server writes `uploaded_by`
/// itself, so the check of a change always holds for one's own file.
fn own_files(role: &str) -> [RowPolicy; 2] {
    let uploaded = json!({"uploaded_by": {"_eq": {"_fn": "auth.uid"}}});
    [
        rule(
            role,
            ("files", "update"),
            "own files",
            Some(uploaded.clone()),
            Some(uploaded.clone()),
        ),
        rule(role, ("files", "delete"), "own files", Some(uploaded), None),
    ]
}

// New tests: no test reads the demo grants and policies without a database; the closest, `only_own_files_change`
// (crates/server/tests/files_refused.rs), sees only what the author is refused, not a delete grant that is not there yet.
#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> DemoRoles {
        DemoRoles {
            editor: "editor".into(),
            author: "author".into(),
        }
    }

    /// The author's row policies on files for one privilege.
    fn on_files<'a>(policies: &'a [RowPolicy], privilege: &str) -> Vec<&'a RowPolicy> {
        policies
            .iter()
            .filter(|p| {
                p.role_id == "author" && p.collection == "files" && p.privilege == privilege
            })
            .collect()
    }

    /// Issue #742: each privilege of the author that reaches a file that is already there is limited to the author's own files,
    /// whether the author holds it today or a grant adds it later. Issue #803: the two others are open on purpose, and the test says
    /// why, so a change to either one fails here. Reading stays open (every file may be used in an article, issue #578). Adding
    /// carries no condition because a new file is always the uploader's own: the server writes `uploaded_by` itself (a "user-created"
    /// field a request cannot write).
    #[test]
    fn every_grant_of_the_author_on_files_carries_the_own_files_condition() {
        let roles = demo();
        let own = json!({"uploaded_by": {"_eq": {"_fn": "auth.uid"}}});
        let policies = row_policies(&roles);
        let held: Vec<String> = grants(&roles)
            .into_iter()
            .filter(|g| g.role_id == "author" && g.collection == "files")
            .map(|g| g.privilege)
            .collect();
        assert_eq!(held, ["select", "insert", "update"]);
        for privilege in ALL {
            let found = on_files(&policies, privilege);
            match privilege {
                "select" => assert_eq!(found.len(), 0, "every file is read"),
                "insert" => assert_eq!(found.len(), 0, "the server writes the uploader"),
                _ => {
                    assert_eq!(found.len(), 1, "{privilege}");
                    assert_eq!(found[0].using_expr.as_ref(), Some(&own), "{privilege}");
                    assert_eq!(found[0].name, "own files", "{privilege}");
                }
            }
        }
        let fields = crate::files::definition::fields();
        let uploader = fields.iter().find(|f| f.field == "uploaded_by");
        assert_eq!(
            uploader.map(|f| (f.kind.as_deref(), f.readonly)),
            Some((Some("user-created"), true)),
            "a new file records who uploaded it, whatever the request says"
        );
    }
}

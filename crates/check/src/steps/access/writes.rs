//! CHECK expressions block writing someone else's row, through the API and by direct SQL.

use super::{caller, direct, user_id, Proof};
use crate::target::{Request, Response, Target};
use headla::Started;
use serde_json::{json, Value};

const FOREIGN_INSERT: &str =
    "INSERT INTO articles (status, title, slug, author) VALUES ('draft', 'x', 'direct-x', 2)";

/// The author's attempts through the API.
struct Attempts {
    foreign: Response,
    foreign_update: Response,
    hidden_update: Response,
    own: Response,
    hand_over: Response,
}

async fn as_author(
    t: &Target,
    method: &'static str,
    path: &str,
    tok: &str,
    body: Value,
) -> Response {
    t.call(Request::new(method, path).token(Some(tok)).body(body))
        .await
}

async fn attempts(t: &Target, tok: &str) -> Attempts {
    let foreign = json!({"title": "Not mine", "slug": "not-mine", "author": 2});
    let foreign = as_author(t, "POST", "/items/articles", tok, foreign).await;
    let foreign_update = as_author(
        t,
        "PATCH",
        "/items/articles/2",
        tok,
        json!({"title": "Taken over"}),
    )
    .await;
    // Article 3 is another author's draft, which the author does not read.
    let hidden_update = as_author(t, "PATCH", "/items/articles/3", tok, json!({"title": "Taken over"})).await;
    let own = json!({"title": "Mine", "slug": "mine-check", "author": 1});
    let own = as_author(t, "POST", "/items/articles", tok, own).await;
    let own_id = own.data()["id"].as_i64().unwrap_or(0);
    let path = format!("/items/articles/{own_id}");
    let hand_over = as_author(t, "PATCH", &path, tok, json!({"author": 3})).await;
    Attempts {
        foreign,
        foreign_update,
        hidden_update,
        own,
        hand_over,
    }
}

pub(super) async fn check_blocks_foreign_rows(
    t: &Target,
    local: &Started,
    admin: &str,
    author: &str,
    p: &mut Proof,
) {
    let a = attempts(t, author).await;
    let author_id = user_id(local, "author@example.com").await;
    let author_role = super::role_id(local, "author").await;
    let as_db = caller(&author_id, &[headla::libs::core::AUTHENTICATED_ROLE, &author_role]);
    let direct_insert = direct(local, &as_db, FOREIGN_INSERT, false).await;
    let refused = direct_insert
        .as_ref()
        .err()
        .map(|e| e.contains("row-level security"))
        .unwrap_or(false);
    p.check(
        a.foreign.status == 403
            && a.foreign.text.contains("row policies")
            && a.foreign_update.status == 403
            && a.foreign_update.text.contains("only articles that are yours")
            && a.hidden_update.status == 404
            && a.own.status == 200
            && a.hand_over.status == 403
            && a.hand_over.text.contains("only in a way that keeps them yours")
            && !a.hand_over.text.contains("only articles that are yours")
            && refused,
        "CHECK blocks someone else's row (author: insert for another author 403, update another's published article 403 with the reason, update another's draft 404 (hidden, like a missing one; issue #578), hand own article to another author 403 saying the change must keep it the author's, not that it is not theirs (issue #799), direct INSERT rejected; own article 200)".into(),
        format!(
            "CHECK: foreign insert {}, foreign update {}, hidden update {}, own {}, hand over {} {}, direct {direct_insert:?}",
            a.foreign.status, a.foreign_update.status, a.hidden_update.status, a.own.status, a.hand_over.status, a.hand_over.text
        ),
    );
    if let Some(id) = a.own.data()["id"].as_i64() {
        let path = format!("/items/articles/{id}");
        let _ = t
            .call(Request::new("DELETE", &path).token(Some(admin)))
            .await;
    }
}

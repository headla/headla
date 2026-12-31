//! A password is written only while what it was checked against is still stored, and a new password or address ends the open password
//! links of the person (issue #1294). The closest test is `a_save_writes_only_the_fields_it_names` in `role_change.rs`, which reads the
//! fields after saves that are never refused; it knows no link and no activity list, and its file has no room for another case.

mod common;
#[path = "common/schema.rs"]
mod schema;
#[path = "common/waiting.rs"]
mod waiting;

use headla_core::{ApiError, ApiResult, Audit, Caller, User, INVITE_ACCEPTED};
use headla_db::{
    Basis, Checked, Db, OneTimeRepository, PersonChange, PgOneTimeRepository, PgUserRepository,
    Purpose, Raise, UserRepository,
};
use waiting::until_waiting;

const ADDRESS: &str = "ann@example.com";
const PURPOSES: [Purpose; 5] = [
    Purpose::Invite,
    Purpose::Reset,
    Purpose::EmailChange,
    Purpose::Fresh,
    Purpose::Pending,
];

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "users", "u1")
}

/// A schema of its own named after `test` with Ann (`u1`, the password hash `old`) and Bea (`u2`, none); None when the tests that need a
/// database are skipped.
async fn project(test: &str) -> Option<(Db, PgUserRepository)> {
    let db = schema::schema(test).await?;
    let users = PgUserRepository { db: db.clone() };
    for (id, email, hash) in [("u1", ADDRESS, "old"), ("u2", "bea@example.com", "")] {
        let person = User {
            id: id.into(),
            email: email.into(),
            password_hash: hash.into(),
            status: "active".into(),
            ..Default::default()
        };
        let made = users.insert(&person, &[], audit("create")).await;
        made.expect("the person");
    }
    Some((db, users))
}

/// Both people, every link and the activity list.
async fn stored(db: &Db) -> String {
    sqlx::query_scalar(
        "SELECT concat_ws(' | ', (SELECT jsonb_agg(to_jsonb(u) ORDER BY id) FROM headla_users u),
            (SELECT jsonb_agg(to_jsonb(t) ORDER BY token_hash) FROM headla_one_time_tokens t),
            (SELECT jsonb_agg(action ORDER BY id) FROM headla_activity))",
    )
    .fetch_one(&db.pool)
    .await
    .expect("what is stored")
}

/// Give both people an open link of every purpose.
async fn open_links(db: &Db) {
    let links = PgOneTimeRepository { db: db.clone() };
    for person in ["u1", "u2"] {
        for purpose in PURPOSES {
            let digest = uuid(db).await;
            let made = links.issue(&digest, person, purpose, 600).await;
            made.expect("the link");
        }
    }
}

async fn uuid(db: &Db) -> String {
    let made = sqlx::query_scalar("SELECT gen_random_uuid()::text");
    made.fetch_one(&db.pool).await.expect("an id")
}

/// The purposes of the open links of the person `id`, sorted.
async fn open(db: &Db, id: &str) -> Vec<String> {
    let sql = "SELECT purpose FROM headla_one_time_tokens WHERE user_id = $1 AND used IS NULL ORDER BY purpose";
    let open = sqlx::query_scalar(sql).bind(id).fetch_all(&db.pool).await;
    open.expect("the open links")
}

#[tokio::test]
async fn a_password_is_written_only_while_its_basis_is_stored() {
    let Some((db, users)) = project("password_basis").await else {
        return;
    };
    open_links(&db).await;
    let new = |id: &'static str| PersonChange {
        password_hash: Some("new"),
        ..PersonChange::of(id)
    };
    let before = stored(&db).await;
    let mut refused = vec![];
    for (id, basis) in [
        ("u1", Basis::Address("moved@example.com")),
        ("u1", Basis::Password("older")),
        ("u1", Basis::NoPassword),
        ("u2", Basis::Password("old")),
        ("nobody", Basis::NoPassword),
    ] {
        let change = new(id);
        let saved = users.update_if(&change, basis, Raise::EndAll, audit("refused"));
        refused.push((id, basis, saved.await, stored(&db).await == before));
    }
    // Each of these is true of what the one before it left.
    let mut written = vec![];
    for (id, basis, hash) in [
        ("u1", Basis::Address(ADDRESS), "new"),
        ("u1", Basis::Password("new"), "newer"),
        ("u2", Basis::NoPassword, "first"),
    ] {
        let change = PersonChange {
            password_hash: Some(hash),
            ..PersonChange::of(id)
        };
        let saved = users.update_if(&change, basis, Raise::EndAll, audit("saved"));
        let version = saved.await.map(|s| s.map(|s| s.version));
        let person = users.get(id).await.expect("a read").expect("the person");
        written.push((version, person.password_hash));
    }
    db.drop_schema().await;
    for (id, basis, answer, unchanged) in refused {
        assert_eq!((answer, unchanged), (Ok(None), true), "{id} {basis:?}");
    }
    let written_as = |version, hash: &str| (Ok(Some(version)), hash.to_string());
    let expected = [
        written_as(1, "new"),
        written_as(2, "newer"),
        written_as(1, "first"),
    ];
    assert_eq!(written, expected);
}

#[tokio::test]
async fn a_new_password_or_address_ends_the_open_password_links_of_the_person() {
    let Some((db, users)) = project("password_links").await else {
        return;
    };
    let u1 = || PersonChange::of("u1");
    macro_rules! set {
        ($field:ident: $value:expr) => {
            PersonChange {
                $field: Some($value),
                ..u1()
            }
        };
    }
    let mut found = vec![];
    for change in [
        set!(first_name: "Anna"),
        set!(status: "suspended"),
        // The stored values again are no new ones.
        set!(email: ADDRESS),
        set!(password_hash: "old"),
        set!(email: "moved@example.com"),
        set!(password_hash: "new"),
    ] {
        open_links(&db).await;
        let saved = users.update(&change, None, Raise::No, audit("update"));
        saved.await.expect("the save");
        found.push((open(&db, "u1").await, open(&db, "u2").await.len()));
    }
    let nobody = PersonChange::of("nobody");
    let nobody = users.update(&nobody, None, Raise::No, audit("update"));
    let nobody = nobody.await;
    db.drop_schema().await;
    let all = ["email_change", "fresh", "invite", "pending", "reset"].map(String::from);
    let left = ["email_change", "fresh", "pending"].map(String::from);
    for (i, (ann, bea)) in found.into_iter().enumerate() {
        let expected = if i < 4 { all.to_vec() } else { left.to_vec() };
        assert_eq!(ann, expected, "save {i}");
        assert_eq!(bea, PURPOSES.len(), "save {i}: the links of someone else");
    }
    assert_eq!(nobody, Err(ApiError::forbidden()));
}

/// Issue #1409. The closest test is `an_account_is_changed_only_against_the_roles_it_was_checked_against` in `role_change.rs`, which
/// refuses for the roles; here the status refuses, whoever sends the invite, and its file has no room for another case.
#[tokio::test]
async fn an_invite_is_sent_again_only_to_someone_who_is_invited() {
    let Some((db, users)) = project("invite_again").await else {
        return;
    };
    let mut found = vec![];
    for (id, status, checked) in [
        ("u1", "active", Checked::AnyRoles),
        ("u1", "active", Checked::Roles(vec![])),
        ("u1", "suspended", Checked::AnyRoles),
        ("nobody", "invited", Checked::AnyRoles),
        ("u1", "invited", Checked::AnyRoles),
    ] {
        let set = sqlx::query("UPDATE headla_users SET status = $1").bind(status);
        set.execute(&db.pool).await.expect("the status");
        let before = stored(&db).await;
        let sent = users.send_invite_again(id, &checked, audit("invite")).await;
        found.push((sent, stored(&db).await == before));
    }
    db.drop_schema().await;
    let accepted = || Err(ApiError::conflict(INVITE_ACCEPTED));
    let nobody = Err(ApiError::forbidden());
    let expected = [
        (accepted(), true),
        (accepted(), true),
        (accepted(), true),
        (nobody, true),
        (Ok(()), false),
    ];
    assert_eq!(found, expected);
}

/// Store a link of `purpose` for Ann and make the save `change` of her while the transaction of the link is still open: the answers of
/// both. The link is held at its own row, because an open transaction has stored the same digest for Bea and is rolled back later.
async fn save_beside_link(
    db: &Db,
    purpose: Purpose,
    change: PersonChange<'static>,
) -> (ApiResult<()>, ApiResult<()>) {
    let mut gate = db.begin().await.expect("a transaction");
    let same = "INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, expires) VALUES ('digest', 'u2', 'reset', now())";
    let held = sqlx::query(same).execute(&mut *gate).await;
    held.expect("the same digest");
    let links = PgOneTimeRepository { db: db.clone() };
    let link = tokio::spawn(async move { links.issue("digest", "u1", purpose, 600).await });
    until_waiting(&mut gate, 1, || link.is_finished()).await;
    let users = PgUserRepository { db: db.clone() };
    let save = async move {
        users
            .update(&change, None, Raise::No, audit("update"))
            .await
    };
    let save = tokio::spawn(save);
    until_waiting(&mut gate, 2, || save.is_finished()).await;
    gate.rollback().await.expect("the gate opens");
    let (link, save) = (link.await.expect("the link"), save.await.expect("the save"));
    (link, save.map(|_| ()))
}

/// Issue #1390. The closest test is `a_new_password_or_address_ends_the_open_password_links_of_the_person`, whose links are all
/// committed before the save; here the link is not, so the test needs two transactions at once and a third one that holds them.
#[tokio::test]
async fn a_save_ends_the_password_link_that_is_being_stored_beside_it() {
    let Some((db, _)) = project("password_link_beside").await else {
        return;
    };
    let password = PersonChange {
        password_hash: Some("new"),
        ..PersonChange::of("u1")
    };
    let address = PersonChange {
        email: Some("moved@example.com"),
        ..PersonChange::of("u1")
    };
    let mut found = vec![];
    for (purpose, change) in [(Purpose::Reset, password), (Purpose::Invite, address)] {
        let answers = save_beside_link(&db, purpose, change).await;
        found.push((purpose, answers, open(&db, "u1").await));
        let clear = sqlx::query("DELETE FROM headla_one_time_tokens");
        clear.execute(&db.pool).await.expect("no link is left");
    }
    db.drop_schema().await;
    for (purpose, answers, open) in found {
        assert_eq!(answers, (Ok(()), Ok(())), "{purpose:?}");
        assert_eq!(open, Vec::<String>::new(), "{purpose:?}: still open");
    }
}

/// Issue #1506. The closest test is `a_password_is_written_only_while_its_basis_is_stored`, whose writes are new passwords, which end links
/// and raise the version; a renewal leaves everything else as it is.
#[tokio::test]
async fn a_renewed_hash_changes_nothing_else_and_gives_way_to_a_new_password() {
    let Some((db, users)) = project("hash_renewal").await else {
        return;
    };
    open_links(&db).await;
    let run = |sql| sqlx::query(sql).execute(&db.pool);
    let failed = run("UPDATE headla_users SET failed_sign_ins = 3, locked_until = now()");
    failed.await.expect("failed sign-ins");
    let before = stored(&db).await;
    let hash = |new| before.replace(r#""password_hash": "old""#, new);
    let renewed = users.renew_password_hash("u1", "old", "same").await;
    let after = stored(&db).await;
    let mut gate = db.begin().await.expect("a transaction");
    let change = sqlx::query("UPDATE headla_users SET password_hash = 'new' WHERE id = 'u1'");
    change.execute(&mut *gate).await.expect("a new password");
    let late = async move { users.renew_password_hash("u1", "same", "late").await };
    let late = tokio::spawn(late);
    until_waiting(&mut gate, 1, || late.is_finished()).await;
    gate.commit().await.expect("the new password is stored");
    let late = (late.await.expect("an answer"), stored(&db).await);
    db.drop_schema().await;
    assert_eq!(
        (renewed, after),
        (Ok(true), hash(r#""password_hash": "same""#))
    );
    assert_eq!(late, (Ok(false), hash(r#""password_hash": "new""#)));
}

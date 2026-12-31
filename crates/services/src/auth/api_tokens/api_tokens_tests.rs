//! ApiTokenService with fake repositories: making, listing and revoking tokens,
//! what a token may do, and that the secret is never stored.

use super::*;
use crate::testing::{actions, grant, role, services, user};
use crate::Services;

fn snap() -> Snapshot {
    let mut notes = Collection {
        collection: "notes".into(),
        ..Default::default()
    };
    notes.fields = vec![Field::primary_key(), Field::new("title", FieldType::String)];
    Snapshot {
        collections: vec![notes],
        roles: vec![
            role("admin", true),
            role("reader", false),
            role("manager", false),
        ],
        grants: vec![
            grant("reader", "notes", "select", "allow"),
            grant("manager", "headla:tokens", "select", "allow"),
            grant("manager", "headla:tokens", "insert", "allow"),
            grant("manager", "headla:tokens", "delete", "allow"),
            grant("manager", "notes", "select", "allow"),
        ],
        user_roles: vec![UserRole {
            user_id: "m".into(),
            role_id: "manager".into(),
        }],
        ..Default::default()
    }
}

fn root() -> Caller {
    Caller::system(None)
}

fn manager() -> Caller {
    Caller {
        user: Some("m".into()),
        roles: vec!["manager".into(), AUTHENTICATED_ROLE.into()],
        superuser: false,
        ip: None,
        request: None,
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    }
}

async fn make(s: &Services, role: &str) -> NewToken {
    match s.api_tokens.create("CI", role, None, &root()).await {
        Ok(t) => t,
        Err(e) => panic!("could not make a token: {e}"),
    }
}

#[tokio::test]
async fn the_secret_is_shown_once_and_only_its_digest_is_stored() {
    let (s, f) = services(snap());
    let t = make(&s, "reader").await;
    assert!(t.secret.starts_with("hla_") && t.secret.len() == 4 + 64);
    assert_eq!(t.token.prefix, &t.secret[..8]);
    // `{:?}` of the new token never writes its secret (issue #91), in either form.
    for shown in [format!("{t:?}"), format!("{t:#?}")] {
        assert!(
            !shown.contains(&t.secret),
            "the secret was printed: {shown}"
        );
    }
    let stored = f
        .api_tokens
        .tokens
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].hash, token_digest(&t.secret));
    assert_ne!(stored[0].hash, t.secret);
    // The list and the activity entry never carry the secret.
    let listed = s.api_tokens.list(&root()).await.unwrap_or_default();
    let text = format!(
        "{listed:?} {:?}",
        f.log.lock().map(|l| l.clone()).unwrap_or_default()
    );
    assert!(!text.contains(&t.secret));
    assert_eq!(
        actions(&f.log),
        vec![format!("create api_tokens {}", t.token.id)]
    );
}

#[tokio::test]
async fn a_token_is_checked_before_it_is_made() {
    let (s, _f) = services(snap());
    let sys = root();
    let bad_name = s.api_tokens.create("  ", "reader", None, &sys).await;
    assert!(matches!(bad_name, Err(ApiError::Invalid(_))));
    let bad_role = s.api_tokens.create("CI", "ghost", None, &sys).await;
    assert!(matches!(bad_role, Err(ApiError::Invalid(_))));
    let past = s
        .api_tokens
        .create("CI", "reader", Some("2001-01-01T00:00:00Z"), &sys)
        .await;
    assert!(matches!(past, Err(ApiError::Invalid(_))));
    let junk = s
        .api_tokens
        .create("CI", "reader", Some("soon"), &sys)
        .await;
    assert!(matches!(junk, Err(ApiError::Invalid(_))));
    let later = s
        .api_tokens
        .create("CI", "reader", Some("2999-01-01T00:00:00+06:30"), &sys)
        .await;
    assert_eq!(
        later.ok().and_then(|t| t.token.expires).as_deref(),
        Some("2998-12-31T17:30:00Z")
    );
}

#[tokio::test]
async fn managing_tokens_needs_grants_and_a_token_never_grants_more_than_its_maker_has() {
    let (s, f) = services(snap());
    // The maker is a real person: a token works only while its maker is there (issue #803).
    f.users.add(user("m", "m@example.com"), &["manager"]);
    let nobody = Caller::anon();
    assert!(matches!(
        s.api_tokens.list(&nobody).await,
        Err(ApiError::Forbidden)
    ));
    let m = manager();
    assert!(s.api_tokens.list(&m).await.is_ok());
    let own = s.api_tokens.create("mine", "manager", None, &m).await;
    // Issue #742: a request with the token is recorded under the person who made it, and is still no person itself.
    let secret = own.as_ref().map(|t| t.secret.clone()).unwrap_or_default();
    let with_it = s.auth.authenticate(Some(&secret), None).await;
    assert_eq!(
        with_it
            .as_ref()
            .ok()
            .map(|c| (c.user.clone(), c.token_person.clone())),
        Some((None, Some("m".into())))
    );
    assert!(own.is_ok());
    let more = s.api_tokens.create("sneaky", "admin", None, &m).await;
    assert!(
        matches!(more, Err(ApiError::Invalid(_))),
        "no token for a role the maker lacks"
    );
    // A request made with a token can't make more tokens.
    let by_token = Caller {
        token: Some("t1".into()),
        user: None,
        ..m
    };
    let nested = s
        .api_tokens
        .create("again", "manager", None, &by_token)
        .await;
    assert!(matches!(nested, Err(ApiError::Forbidden)));
}

#[tokio::test]
async fn a_token_works_under_its_role_until_it_is_revoked_or_expires() {
    let (s, f) = services(snap());
    let t = make(&s, "reader").await;
    let who = s
        .auth
        .authenticate(Some(&t.secret), Some("5.5.5.5".into()))
        .await;
    let Ok(who) = who else {
        panic!("token refused")
    };
    assert_eq!(who.user, None);
    assert_eq!(who.roles, vec!["reader".to_string()]);
    assert_eq!(who.token.as_deref(), Some(t.token.id.as_str()));
    assert_eq!(who.token_person, None, "made by no person (issue #742)");
    assert!(!who.superuser);
    // It reads what its role may read, and nothing else.
    let a = s.ctx.access().await.ok();
    assert_eq!(
        a.as_ref().map(|a| a.can(&who, "notes", "select")),
        Some(true)
    );
    assert_eq!(
        a.as_ref().map(|a| a.can(&who, "notes", "insert")),
        Some(false)
    );
    assert_eq!(
        f.api_tokens.touched.lock().map(|l| l.len()).unwrap_or(0),
        1,
        "last use is recorded"
    );
    // Another secret is refused.
    let other = s.auth.authenticate(Some("hla_0000"), None).await;
    assert!(matches!(other, Err(ApiError::InvalidToken)));
    // Expired.
    f.api_tokens.set_status(&t.token.id, "expired");
    let expired = s.auth.authenticate(Some(&t.secret), None).await;
    assert!(matches!(expired, Err(ApiError::TokenExpired)));
    // Revoked.
    f.api_tokens.set_status(&t.token.id, "active");
    assert!(s.api_tokens.revoke(&t.token.id, &root()).await.is_ok());
    let revoked = s.auth.authenticate(Some(&t.secret), None).await;
    assert!(matches!(revoked, Err(ApiError::InvalidToken)));
    let again = s.api_tokens.revoke(&t.token.id, &root()).await;
    assert!(matches!(again, Err(ApiError::NotFound(_))));
    let listed = s.api_tokens.list(&root()).await.unwrap_or_default();
    assert_eq!(listed.first().map(|t| t.status.as_str()), Some("revoked"));
}

#[tokio::test]
async fn a_token_of_a_deleted_role_is_refused() {
    let (s, f) = services(snap());
    let t = make(&s, "reader").await;
    if let Ok(mut all) = f.api_tokens.tokens.lock() {
        all[0].token.role = "gone".into();
    }
    let r = s.auth.authenticate(Some(&t.secret), None).await;
    assert!(matches!(r, Err(ApiError::InvalidToken)));
}

#[tokio::test]
async fn a_superuser_token_has_every_right() {
    let (s, _f) = services(snap());
    let t = make(&s, "admin").await;
    let who = s.auth.authenticate(Some(&t.secret), None).await.ok();
    assert_eq!(who.map(|c| c.superuser), Some(true));
}

/// Whether `secret` is still taken as a token: Some(the person its writes are recorded under), or None when it is refused.
async fn recorded_under(s: &Services, secret: &str) -> Option<Option<String>> {
    let who = s.auth.authenticate(Some(secret), None).await;
    match who {
        Ok(c) => Some(c.token_person),
        Err(ApiError::InvalidToken) => None,
        Err(e) => panic!("refused with another error: {e}"),
    }
}

// New test: the closest, `managing_tokens_needs_grants_and_a_token_never_grants_more_than_its_maker_has`, makes a token as "m" too,
// but it is about making tokens and is already near the 50-line limit of a function; this one follows the token after it is made.
/// Issue #803: a token works only while the person who made it is still there, active, and holds the token's role (or is a
/// superuser, who may make a token for any role), so its writes
/// are never recorded under a person who no longer exists or no longer holds that role.
#[tokio::test]
async fn a_token_stops_when_its_maker_is_removed_suspended_or_loses_its_role() {
    let (s, f) = services(snap());
    f.users.add(user("m", "m@example.com"), &["manager"]);
    let Ok(t) = s
        .api_tokens
        .create("mine", "manager", None, &manager())
        .await
    else {
        panic!("could not make a token")
    };
    assert_eq!(recorded_under(&s, &t.secret).await, Some(Some("m".into())));
    let set_status = |status: &str| {
        if let Ok(mut all) = f.users.users.lock() {
            all.iter_mut().for_each(|u| u.status = status.into());
        }
    };
    set_status("suspended");
    assert_eq!(recorded_under(&s, &t.secret).await, None, "maker suspended");
    set_status("active");
    let user_roles = |list: Vec<UserRole>| {
        if let Ok(mut snap) = f.snap.snap.lock() {
            snap.user_roles = list;
        }
    };
    let held = snap().user_roles;
    user_roles(vec![]);
    assert_eq!(recorded_under(&s, &t.secret).await, None, "role taken away");
    // A superuser may make a token for any role, so a maker who left the role but is a superuser keeps the token working.
    let admin = UserRole {
        user_id: "m".into(),
        role_id: "admin".into(),
    };
    user_roles(vec![admin]);
    let kept = recorded_under(&s, &t.secret).await;
    assert_eq!(kept, Some(Some("m".into())), "maker is a superuser");
    user_roles(held);
    assert_eq!(recorded_under(&s, &t.secret).await, Some(Some("m".into())));
    if let Ok(mut all) = f.users.users.lock() {
        all.clear();
    }
    assert_eq!(recorded_under(&s, &t.secret).await, None, "maker removed");
}

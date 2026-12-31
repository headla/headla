//! SettingsService with a fake repository: what each caller reads, what a
//! change needs and what it records.

use super::*;
use crate::testing::{actions, grant, logs, role, services};
use serde_json::json;

fn patch(v: Value) -> SettingsPatch {
    SettingsPatch::from_json(&v).unwrap_or_default()
}

pub(super) fn manager(columns: Option<Vec<String>>) -> (Snapshot, Caller) {
    let mut read = grant("manager", "headla:settings", "select", "allow");
    read.columns = columns.clone();
    let mut write = grant("manager", "headla:settings", "update", "allow");
    write.columns = columns;
    let snap = Snapshot {
        roles: vec![role("manager", false)],
        user_roles: vec![UserRole {
            user_id: "m".into(),
            role_id: "manager".into(),
        }],
        grants: vec![read, write],
        ..Default::default()
    };
    let who = Caller {
        user: Some("m".into()),
        roles: vec!["manager".into()],
        superuser: false,
        ip: None,
        request: None,
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    };
    (snap, who)
}

#[tokio::test]
async fn anyone_reads_the_public_settings_and_only_managers_the_rest() {
    let (snap, who) = manager(None);
    let (s, _) = services(snap);
    let (_, anon) = s.settings.get(&Caller::anon()).await.unwrap_or_default();
    assert_eq!(anon, PUBLIC_FIELDS.to_vec());
    let (_, all) = s.settings.get(&who).await.unwrap_or_default();
    assert_eq!(all.len(), FIELDS.len());
    let (_, sys) = s
        .settings
        .get(&Caller::system(None))
        .await
        .unwrap_or_default();
    assert_eq!(sys.len(), FIELDS.len());
}

#[tokio::test]
async fn a_column_grant_narrows_what_a_manager_reads() {
    let (snap, who) = manager(Some(vec!["project_name".into()]));
    let (s, _) = services(snap);
    let (_, seen) = s.settings.get(&who).await.unwrap_or_default();
    assert_eq!(
        seen,
        PUBLIC_FIELDS.to_vec(),
        "the private column is not in the grant"
    );
    let (snap, who) = manager(Some(vec!["password_min_length".into()]));
    let (s, _) = services(snap);
    let (_, seen) = s.settings.get(&who).await.unwrap_or_default();
    assert!(seen.contains(&"password_min_length"));
}

#[tokio::test]
async fn changing_needs_the_grant_and_valid_values() {
    let (snap, who) = manager(None);
    let (s, f) = services(snap);
    let left = patch(json!({"signin_image_side": "left"}));
    assert!(matches!(
        s.settings.update(&left, &Caller::anon()).await,
        Err(ApiError::Forbidden)
    ));
    let ok = s
        .settings
        .update(&left, &who)
        .await
        .map(|(v, _)| v.signin_image_side);
    assert_eq!(ok, Ok("left".to_string()));
    assert_eq!(actions(&f.log), vec!["update settings project"]);
    let bad = patch(json!({"project_name": " ", "password_min_length": 2}));
    let fields = s
        .settings
        .update(&bad, &who)
        .await
        .err()
        .map(|e| e.field_errors().len());
    assert_eq!(fields, Some(2), "both invalid fields are reported");
    assert_eq!(
        actions(&f.log).len(),
        1,
        "nothing was written for the refused change"
    );
}

#[tokio::test]
async fn a_column_grant_limits_what_can_be_changed() {
    let (snap, who) = manager(Some(vec!["project_name".into()]));
    let (s, _) = services(snap);
    let name = patch(json!({"project_name": "Shop"}));
    assert!(s.settings.update(&name, &who).await.is_ok());
    let level = patch(json!({"password_min_length": 20}));
    assert!(matches!(
        s.settings.update(&level, &who).await,
        Err(ApiError::ForbiddenBecause(_))
    ));
}

#[tokio::test]
async fn an_unchanged_save_writes_nothing_and_a_change_records_before_and_after() {
    let (s, f) = services(Snapshot::default());
    let sys = Caller::system(None);
    let same = patch(json!({"project_name": "Headla"}));
    assert!(s.settings.update(&same, &sys).await.is_ok());
    assert!(actions(&f.log).is_empty());
    let named = patch(json!({"project_name": "Shop", "password_min_length": 20}));
    assert!(s.settings.update(&named, &sys).await.is_ok());
    let entry = f.log.lock().map(|l| l.first().cloned()).unwrap_or_default();
    let (before, after) = entry.map(|e| (e.before, e.after)).unwrap_or_default();
    assert_eq!(
        before,
        Some(json!({"project_name": "Headla", "password_min_length": 15}))
    );
    assert_eq!(
        after,
        Some(json!({"project_name": "Shop", "password_min_length": 20}))
    );
}

#[tokio::test]
async fn new_passwords_follow_the_projects_minimum() {
    let (s, _) = services(Snapshot::default());
    let sys = Caller::system(None);
    let new = |password: &str| crate::users::NewUser {
        email: "a@b.c".into(),
        password: password.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![],
    };
    // 15 is the default minimum (an account without two-factor sign-in).
    assert!(s.users.create(new("kx7mq2vn9tbd-xy4"), &sys).await.is_ok());
    let eleven = crate::users::NewUser {
        email: "b@c.d".into(),
        ..new("kx7mq2vn9tb")
    };
    assert!(s.users.create(eleven, &sys).await.is_err());
    let raise = patch(json!({"password_min_length": 25}));
    assert!(s.settings.update(&raise, &sys).await.is_ok());
    let short = crate::users::NewUser {
        email: "c@d.e".into(),
        ..new("kx7mq2vn9tbd-xy4")
    };
    assert!(s.users.create(short, &sys).await.is_err());
    let longer = crate::users::NewUser {
        email: "e@f.g".into(),
        ..new("kx7mq2vn9tbd-and-more-text")
    };
    assert!(s.users.create(longer, &sys).await.is_ok());
}

/// Issue #1503. Closest test: `a_column_grant_narrows_what_a_manager_reads`, which is about the settings; the warning is none, so no column
/// names it, and a grant for everybody does not show it.
#[tokio::test]
async fn the_warning_about_the_secret_is_for_a_signed_in_caller_who_may_read_all_settings() {
    let told = |snap: Snapshot, who: Caller| async move {
        let (s, _) = services(snap);
        let s = s.with_secret_warning(Some("set one".into()));
        s.settings.secret_warning(&who).await
    };
    let (snap, who) = manager(None);
    assert_eq!(
        told(snap.clone(), who.clone()).await,
        Some("set one".into())
    );
    let pending = Caller {
        two_factor_pending: true,
        ..who.clone()
    };
    assert_eq!(told(snap.clone(), pending).await, None);
    let (listed, who) = manager(Some(vec!["project_name".into()]));
    assert_eq!(told(listed, who.clone()).await, None);
    assert_eq!(told(Snapshot::default(), who.clone()).await, None);
    let open = Snapshot {
        grants: vec![grant(ANON_ROLE, "headla:settings", "select", "allow")],
        ..Snapshot::default()
    };
    assert_eq!(told(open, Caller::anon()).await, None);
    let (s, _) = services(snap);
    assert_eq!(
        s.settings.secret_warning(&who).await,
        None,
        "nothing to say"
    );
}

/// Issue #1449. Closest test: `the_warning_about_the_secret_is_for_a_signed_in_caller_who_may_read_all_settings`, which has no failure: a
/// right that cannot be read is no refusal.
#[tokio::test]
async fn a_right_that_cannot_be_read_is_an_error_and_the_missing_warning_is_logged() {
    let (snap, who) = manager(None);
    let (s, f) = services(snap);
    let s = s.with_secret_warning(Some("set one".into()));
    *f.snap.failing.lock().unwrap() = (0, 2);
    let known = s.settings.may_know_the_server(&who).await;
    assert!(matches!(known, Err(ApiError::Internal(_))), "{known:?}");
    let (logged, _guard) = logs::capture_lines();
    assert_eq!(s.settings.secret_warning(&who).await, None);
    let lines = logs::names(&logged);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("the data model cannot be read"),
        "{lines:?}"
    );
    let known = s.settings.may_know_the_server(&who).await;
    assert_eq!(known, Ok(true));
}

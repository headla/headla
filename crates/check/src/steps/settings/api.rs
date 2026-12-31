//! Issue #42: all settings load and save through `/settings`; the public ones
//! can be read signed out, the private ones need the grant, and bad values are
//! refused field by field.

use crate::report::Report;
use crate::target::{Request, Response, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("settings", 530)];

const PUBLIC: [&str; 4] = [
    "project_name",
    "default_language",
    "signin_image_url",
    "signin_image_side",
];

fn has_all(r: &Response, fields: &[&str]) -> bool {
    fields.iter().all(|f| r.data().get(*f).is_some())
}

/// Who may read what.
async fn reading(t: &Target, admin: Option<&str>, editor: Option<&str>, fails: &mut Vec<String>) {
    let anon = t.call(Request::new("GET", "/settings")).await;
    if anon.status != 200
        || !has_all(&anon, &PUBLIC)
        || anon.data().get("password_min_length").is_some()
    {
        fails.push(format!("signed out: {} {}", anon.status, anon.text));
    }
    let by_editor = t.call(Request::new("GET", "/settings").token(editor)).await;
    if by_editor.data().get("password_min_length").is_some() || !has_all(&by_editor, &PUBLIC) {
        fails.push(format!(
            "an editor read the private settings or lost the public ones: {}",
            by_editor.text
        ));
    }
    let by_admin = t.call(Request::new("GET", "/settings").token(admin)).await;
    if !has_all(&by_admin, &PUBLIC) || by_admin.data().get("password_min_length").is_none() {
        fails.push(format!(
            "the administrator does not see every setting: {}",
            by_admin.text
        ));
    }
    let old = t.call(Request::new("GET", "/server/appearance")).await;
    if old.status != 404 {
        fails.push(format!("/server/appearance still answers {}", old.status));
    }
}

/// Who may change what, and what a bad value says.
async fn writing(t: &Target, admin: Option<&str>, editor: Option<&str>, fails: &mut Vec<String>) {
    let patch = |tok, body: Value| Request::new("PATCH", "/settings").token(tok).body(body);
    let by_editor = t
        .call(patch(editor, json!({"project_name": "Hijacked"})))
        .await;
    let by_anon = t
        .call(patch(None, json!({"project_name": "Hijacked"})))
        .await;
    if by_editor.status != 403 || by_anon.status != 403 {
        fails.push(format!(
            "an editor changed settings with {}, signed out with {}",
            by_editor.status, by_anon.status
        ));
    }
    let bad = t
        .call(patch(
            admin,
            json!({"project_name": " ", "default_language": "xx_YY", "password_min_length": 3}),
        ))
        .await;
    let named: Vec<String> = bad
        .body
        .as_ref()
        .map(|b| {
            b["errors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["field"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if bad.status != 400 || named != ["project_name", "default_language", "password_min_length"] {
        fails.push(format!(
            "bad settings answered {} naming {named:?}",
            bad.status
        ));
    }
}

/// Save and read back (signed in and out).
async fn round_trip(t: &Target, admin: Option<&str>, fails: &mut Vec<String>) {
    // The longest rule a step sets, so the fixed passwords of the other steps hold under it (review of issue #446).
    let change = json!({"project_name": "Self-test project", "default_language": "fr", "password_min_length": super::appearance::LONGEST_RULE});
    let saved = t
        .call(Request::new("PATCH", "/settings").token(admin).body(change))
        .await;
    let back = t.call(Request::new("GET", "/settings").token(admin)).await;
    let public = t.call(Request::new("GET", "/settings")).await;
    let ok = saved.status == 200
        && back.data()["project_name"] == "Self-test project"
        && back.data()["default_language"] == "fr"
        && back.data()["password_min_length"] == super::appearance::LONGEST_RULE
        && public.data()["project_name"] == "Self-test project"
        && public.data().get("password_min_length").is_none();
    if !ok {
        fails.push(format!("saved {} then read {}", saved.status, back.text));
    }
}

pub async fn check(t: &Target, r: &mut Report) {
    let (admin, editor) = t.admin_and_editor().await;
    let mut fails = vec![];
    reading(t, admin.as_deref(), editor.as_deref(), &mut fails).await;
    // The settings found are put back afterwards however the saves end, also when a refused one went through (issue #463).
    let back = super::kept::kept(t, async {
        writing(t, admin.as_deref(), editor.as_deref(), &mut fails).await;
        round_trip(t, admin.as_deref(), &mut fails).await;
        Ok(())
    })
    .await;
    if let Err(e) = back {
        fails.push(e);
    }
    r.record_fails("settings", &fails, "GET /settings signed out gives only the public settings (project name, language, sign-in picture), an editor sees the same, the administrator sees all; an editor and a signed-out call cannot change them; bad values are refused naming each field (400); settings were saved, read back signed in and out, and restored; /server/appearance is gone");
}

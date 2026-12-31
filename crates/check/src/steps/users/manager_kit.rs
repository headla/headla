//! What the steps that sign in as a person who manages users share (issues #1107, #1113, #1193): the roles with their grants and the people
//! who hold them, made under fixed names and removed on every path, a browser signed in as someone, the step's record. A step of this kind is a file
//! of its own that names what it makes (`Spec`) and what it checks.

use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;
use std::cell::RefCell;
use std::future::Future;
use std::time::{Duration, Instant};

/// What a step makes: the email of the person, the name of their role and what the role may do (collection, privilege).
pub struct Spec {
    pub email: &'static str,
    pub role: &'static str,
    pub grants: &'static [(&'static str, &'static str)],
}

/// The paths of the roles and people, each once it exists, for the clean-up; a step may seed several.
#[derive(Default)]
pub struct Made {
    paths: RefCell<Vec<String>>,
    names: Names<'static>,
}

impl Made {
    /// For a step that also makes `names`: the clean-up looks for them, so they are removed however far the step came (issue #1656).
    pub fn beside(names: Names<'static>) -> Made {
        Made { names, ..Made::default() }
    }
}

/// The demo admin's token.
pub async fn admin(t: &Target) -> Result<String, String> {
    t.login("admin@example.com", crate::password::demo()).await.ok_or_else(|| "the admin could not sign in to the API".to_string())
}

/// Remove what an earlier run left, then make the role with its grants and the person who holds it, keeping their paths in `made`; the id of the role.
pub async fn seed(t: &Target, made: &Made, spec: &Spec) -> Result<String, String> {
    let tok = admin(t).await?;
    clean::leftovers(t, &tok, Names { users: &[spec.email], roles: &[spec.role], ..Names::NONE }).await?;
    let role = t.call(Request::new("POST", "/roles").token(Some(&tok)).body(json!({"name": spec.role, "description": "Manages people, not roles"}))).await;
    let id = role.data()["id"].as_str().map(String::from).ok_or_else(|| format!("the role: {} {}", role.status, role.text))?;
    made.paths.borrow_mut().push(format!("/roles/{id}"));
    for (on, privilege) in spec.grants {
        rule(t, &tok, &id, (on, privilege, "allow")).await?;
    }
    add(t, made, spec.email, &id).await?;
    Ok(id)
}

/// Give the role `id` one more rule: the collection, the privilege and whether it is `allow` or `deny`. It goes with the role.
pub async fn rule(t: &Target, token: &str, id: &str, (on, privilege, effect): (&str, &str, &str)) -> Result<(), String> {
    let body = json!({"role": id, "collection": on, "privilege": privilege, "effect": effect});
    let r = t.call(Request::new("POST", "/permissions").token(Some(token)).body(body)).await;
    if r.status >= 300 {
        return Err(format!("the rule {effect} {privilege} on {on}: {} {}", r.status, r.text));
    }
    Ok(())
}

/// Make one more person, `email`, who holds `role`, in place of one an earlier run left; their id, which is kept in `made`.
pub async fn add(t: &Target, made: &Made, email: &str, role: &str) -> Result<String, String> {
    let tok = admin(t).await?;
    clean::leftovers(t, &tok, Names { users: &[email], ..Names::NONE }).await?;
    let id = crate::steps::auth::accounts::make_user(t, &tok, email, &[role]).await?;
    made.paths.borrow_mut().push(format!("/users/{id}"));
    Ok(id)
}

/// Invite `email`, who gets `role` and has not accepted yet; as [`add`].
pub async fn invite(t: &Target, made: &Made, email: &str, role: &str) -> Result<String, String> {
    let tok = admin(t).await?;
    clean::leftovers(t, &tok, Names { users: &[email], ..Names::NONE }).await?;
    let r = t.call(Request::new("POST", "/users/invite").token(Some(&tok)).body(json!({"email": email, "roles": [role]}))).await;
    let id = r.data()["id"].as_str().map(String::from).ok_or_else(|| format!("the invite of {email}: {} {}", r.status, r.text))?;
    made.paths.borrow_mut().push(format!("/users/{id}"));
    Ok(id)
}

/// The id of the demo person with this email address, as the admin reads it.
pub async fn person(t: &Target, email: &str) -> Result<String, String> {
    let users = t.call(Request::new("GET", "/users").token(Some(&admin(t).await?))).await;
    let found = users.data().as_array().into_iter().flatten().find(|x| x["email"].as_str() == Some(email));
    found.and_then(|x| x["id"].as_str().map(String::from)).ok_or_else(|| format!("{email} is not in the list"))
}

/// Remove what the step makes beside its people, then the people and the roles, the last made first (a person before their role), as the
/// admin; every failure is reported.
pub async fn clean(t: &Target, made: &Made) -> Result<(), String> {
    let paths = made.paths.take();
    let tok = admin(t).await?;
    let beside = clean::leftovers(t, &tok, made.names).await;
    let ours = clean::remove(t, &tok, paths.into_iter().rev().collect()).await;
    clean::all(Ok(()), [beside, ours])
}

/// Record the step: `work` within 300 s, then the clean-up whatever came of it (issue #729).
pub async fn finish(name: &str, r: &mut Report, (t, made, began): (&Target, &Made, Instant), work: impl Future<Output = Result<String, String>>) {
    let done = crate::wait::then_clean(Duration::from_secs(300), work, clean(t, made)).await;
    let (passed, said) = done.map_or_else(|e| (false, e), |d| (true, d));
    r.record_timed(name, passed, said, began.elapsed());
}

/// A browser of 1440 by 900 px with `email` signed in and the navigation drawn.
pub async fn open_as(base: &str, email: &str, password: &str) -> Result<Admin, String> {
    open_seeing(base, (email, password), ".navbar [data-testid=nav-users]").await
}

/// As [`open_as`], for a person whose navigation is drawn once it has `entry`.
pub async fn open_seeing(base: &str, (email, password): (&str, &str), entry: &str) -> Result<Admin, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let ready = async {
        a.goto("/admin/").await?;
        a.sign_in(email, password).await?;
        a.wait(entry).await?;
        a.settled().await
    }
    .await;
    match ready {
        Ok(()) => Ok(a),
        Err(e) => {
            a.close().await;
            Err(e)
        }
    }
}

/// The window at `w` by `h` px with the layout settled.
pub async fn sized(a: &Admin, w: u32, h: u32) -> Result<(), String> {
    a.resize(w, h).await?;
    a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
    a.settled().await
}

/// A picture of the page at both widths for the review of `issue` (`shots/review-<issue>/<name>-<width>.png`), and the window at its first
/// size again.
pub async fn pictured(a: &Admin, (issue, name): (u32, &str)) -> Result<(), String> {
    let dir = crate::shots::review_dir(issue).await?;
    for (w, h) in [(390, 844), (1440, 900)] {
        sized(a, w, h).await?;
        // The last click left the mouse where it was, and a control under it would be drawn as hovered.
        a.mouse_away().await?;
        a.settled().await?;
        a.screenshot(&dir.join(format!("{name}-{w}.png"))).await?;
    }
    Ok(())
}

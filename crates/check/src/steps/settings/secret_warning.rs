//! The Settings page says when the server secret lies in the database it protects (issue #1503): a server whose address is not this machine's
//! and that was given no secret shows an administrator the sentence of its start, with the way out; the server of this run, which only this
//! machine reaches, shows nothing. A person who may read every setting and change none is told by the API and not by the page, since they cannot
//! act on it (issue #1763). The closest step is `settings-page` (`page.rs`), which runs on the server of this run, where the warning
//! never comes, so the page is opened on a server of this step's own (removed afterwards), like the setup page.
//!
//! Pictures at 1440 px and 390 px (light) go to `shots/review-1503/`.

use crate::driver::Admin;
use crate::runner::serve_local;
use crate::steps::auth::accounts::PASSWORD;
use crate::steps::ui::faults::measured::light_shots;
use crate::steps::users::manager_kit::{self as kit, Made, Spec};
use crate::target::{Request, Target};
use headla::Config;

crate::steps::auto_step!(local "secret-warning", 927, |c, r| {
    match checked(c.base).await {
        Ok(d) => r.record("secret-warning", true, d),
        Err(e) => r.record("secret-warning", false, e),
    }
});

/// The person who may read every setting and change none.
const READER: Spec = Spec { email: "secret-warning-reader@example.com", role: "Reads 1763 settings", grants: &[("headla:settings", "select")] };

/// What the page shows of the warning: the faults a person would see.
const LOOK: &str = r#"(() => {
  const box = document.querySelector('[data-testid=secret-warning]');
  if (!box) return ['no warning about the server secret on the settings page'];
  const out = [];
  const text = box.querySelector('.alert-message').innerText;
  for (const way of ['HEADLA_SECRET ', 'HEADLA_SECRET_PREVIOUS=project', 'headla secret rotate', 'docs/connections.md'])
    if (!text.includes(way)) out.push(`the warning does not name ${way}: ${text}`);
  if (text.includes('`')) out.push(`the warning shows its marks: ${text}`);
  const code = [...box.querySelectorAll('.alert-message code')].map(c => c.innerText);
  if (!code.includes('headla secret rotate')) out.push(`the command is not shown as code: ${code}`);
  if (!box.querySelector('.alert-title').innerText.trim()) out.push('the warning has no title');
  if (box.getAttribute('role') !== 'status') out.push('the warning has no role');
  const r = box.getBoundingClientRect(), card = document.querySelector('[data-testid=project-card]').getBoundingClientRect();
  if (Math.abs(r.left - card.left) > 1 || Math.abs(r.right - card.right) > 1)
    out.push(`the warning spans ${Math.round(r.left)}-${Math.round(r.right)} px, not ${Math.round(card.left)}-${Math.round(card.right)} px as the first card`);
  if (r.bottom > card.top) out.push('the warning is not above the first section');
  for (const el of box.querySelectorAll('.alert-title, .alert-message'))
    if (el.scrollWidth > el.clientWidth + 1) out.push(`${el.innerText} is cut off`);
  return out;
})()"#;

/// The settings page of the server at `base`, open as the person `email`. The page is asked for before the sign-in and not loaded again after
/// it: the session cookie of a server at an https address does not last on the plain address of this step.
async fn settings(base: &str, (email, password): (&str, &str)) -> Result<Admin, String> {
    let a = Admin::open(base).await?;
    let opened = async {
        a.goto("/admin/settings").await?;
        a.sign_in(email, password).await?;
        a.wait("[data-testid=project-card]").await
    }
    .await;
    if let Err(e) = opened {
        let at = a.path().await;
        a.close().await;
        return Err(format!("{e} (at {at})"));
    }
    Ok(a)
}

/// The administrator of the demo.
fn administrator() -> (&'static str, &'static str) {
    ("admin@example.com", crate::password::demo())
}

/// The page of a server that others reach, with its pictures and axe-core.
async fn warned(base: &str) -> Result<(), String> {
    let a = settings(base, administrator()).await?;
    let result = async {
        a.settled().await?;
        let dir = crate::shots::review_dir(1503).await?;
        light_shots(&a, &dir, "settings-secret-warning", LOOK).await?;
        let found: Vec<String> = a.axe().await?.iter().map(|v| v.describe()).collect();
        if found.is_empty() { Ok(()) } else { Err(found.join(" | ")) }
    }
    .await;
    a.close().await;
    result
}

/// The settings page that `who` opens has no warning.
async fn quiet(base: &str, who: (&str, &str)) -> Result<(), String> {
    let a = settings(base, who).await?;
    let still = a.settled().await;
    let shown = a.count("[data-testid=secret-warning]").await;
    a.close().await;
    still?;
    if shown == 0 { Ok(()) } else { Err(format!("the settings page warns {} about the server secret", who.0)) }
}

/// The server at `base`, which others reach, tells the reader of the settings where its secret is; the page they open does not show it. The server
/// is this step's own and goes with its schema, so the role and the person need no clean-up.
async fn reader(target: &Target, base: &str) -> Result<(), String> {
    kit::seed(target, &Made::default(), &READER).await?;
    let token = target.login(READER.email, PASSWORD).await.ok_or("the reader of the settings could not sign in to the API")?;
    let read = target.call(Request::new("GET", "/settings").token(Some(&token))).await;
    if !read.data()["secret_warning"].is_string() {
        return Err(format!("the API does not tell the reader of the settings about the secret: {} {}", read.status, read.text));
    }
    quiet(base, (READER.email, PASSWORD)).await
}

async fn checked(base: &str) -> Result<String, String> {
    quiet(base, administrator()).await?;
    let cfg = Config {
        demo_password: Some(crate::password::demo().to_string()),
        public_url: "https://cms.example.com".into(),
        public_url_given: true,
        ..Config::for_check(std::process::id(), "secretwarning", true)?
    };
    let (started, base) = serve_local(cfg).await?;
    let target = Target::Local(Box::new(started));
    let result = async {
        warned(&base).await?;
        reader(&target, &base).await
    }
    .await;
    if let Some(local) = target.local() {
        local.discard().await;
    }
    result?;
    Ok("a server at https://cms.example.com without a secret of its own shows its administrator, above the settings, that the secret is kept in the database and the way out (HEADLA_SECRET, HEADLA_SECRET_PREVIOUS=project, headla secret rotate); it fits 1440 and 390 px and axe-core finds nothing; a person who may read the settings and change none sees no warning; the server of this run, which only this machine reaches, shows no warning".into())
}

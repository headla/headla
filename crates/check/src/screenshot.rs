//! `--screenshot`: a picture of the signed-in admin, or of the sign-in page.
//! HEADLA_SCREENSHOT_SIZE=390x844, HEADLA_SCREENSHOT_THEME=dark and
//! HEADLA_SCREENSHOT_PAGE=login (or an `/admin/...` path) are optional, and
//! HEADLA_SCREENSHOT_STEPS="click:SEL; type:SEL=text; goto:/admin/…; wait:SEL; scroll:SEL; hover:SEL;
//! press:Key; eval:JS; axe:run"
//! drives the page into a state (a picker open, a panel showing) before the picture.

use crate::driver::Admin;
use std::path::Path;
use std::time::Duration;

fn size() -> (u32, u32) {
    crate::env::get("HEADLA_SCREENSHOT_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1280, 800))
}

async fn sign_in_page(admin: &Admin, path: &Path) -> Result<(), String> {
    admin.wait("[data-testid=login-card]").await?;
    admin
        .wait_until(
            "the sign-in picture",
            "(() => { const i = document.querySelector('[data-testid=login-picture]'); return i ? i.complete : !!document.querySelector('[data-testid=login-art]'); })()",
        )
        .await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    if let Ok(text) = crate::env::get("HEADLA_SCREENSHOT_STEPS") {
        run_steps(admin, &parse_steps(&text)?).await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    admin.screenshot(path).await
}

/// A page anyone may open (`public:/admin/set-password#token=…`): no sign-in first.
async fn public_page(admin: &Admin, path: &str, out: &Path) -> Result<(), String> {
    admin.goto(path).await?;
    // Not the empty sign-in page that waits for the appearance (issue #1165).
    admin.wait(".auth-split:not([aria-busy])").await?;
    steps_then_picture(admin, out).await
}

/// The first-run setup page (needs an empty project: `HEADLA_CHECK_EMPTY=1`).
async fn setup_page(admin: &Admin, path: &Path) -> Result<(), String> {
    admin.wait("[data-testid=setup-page]").await?;
    steps_then_picture(admin, path).await
}

/// The steps of `HEADLA_SCREENSHOT_STEPS` (when set), a moment for the page to settle, then the picture: the end of a page
/// that needs no sign-in.
async fn steps_then_picture(admin: &Admin, out: &Path) -> Result<(), String> {
    if let Ok(text) = crate::env::get("HEADLA_SCREENSHOT_STEPS") {
        run_steps(admin, &parse_steps(&text)?).await?;
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    admin.screenshot(out).await
}

/// One thing to do before the picture.
#[derive(Debug, PartialEq)]
enum Step {
    Click(String),
    Type(String, String),
    Goto(String),
    Wait(String),
    Scroll(String),
    Choose(String, String),
    /// Print the value of a JavaScript expression (no `;` in it).
    Eval(String),
    /// Press a key (Enter, Escape, Tab, ArrowDown, Space) on the focused element.
    Press(String),
    /// Put the mouse over an element.
    Hover(String),
    /// Run axe-core on the page and print what it finds.
    Axe,
}

/// `click:SEL; type:SEL=text; goto:/path; wait:SEL`
fn parse_steps(text: &str) -> Result<Vec<Step>, String> {
    text.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (kind, rest) = s
                .split_once(':')
                .ok_or(format!("step \"{s}\" needs a kind"))?;
            match kind {
                "click" => Ok(Step::Click(rest.into())),
                "goto" => Ok(Step::Goto(rest.into())),
                "wait" => Ok(Step::Wait(rest.into())),
                "scroll" => Ok(Step::Scroll(rest.into())),
                "eval" => Ok(Step::Eval(rest.into())),
                "press" => Ok(Step::Press(rest.into())),
                "hover" => Ok(Step::Hover(rest.into())),
                "axe" => Ok(Step::Axe),
                "choose" => {
                    let (sel, value) = rest
                        .rsplit_once('=')
                        .ok_or(format!("choose needs SEL=value in \"{s}\""))?;
                    Ok(Step::Choose(sel.into(), value.into()))
                }
                "type" => {
                    let (sel, value) = rest
                        .rsplit_once('=')
                        .ok_or(format!("type needs SEL=text in \"{s}\""))?;
                    Ok(Step::Type(sel.into(), value.into()))
                }
                other => Err(format!("unknown step kind \"{other}\"")),
            }
        })
        .collect()
}

async fn run_steps(admin: &Admin, steps: &[Step]) -> Result<(), String> {
    for step in steps {
        match step {
            Step::Click(sel) => admin.click(sel).await?,
            Step::Type(sel, value) => admin.set_value(sel, value).await?,
            Step::Goto(path) => admin.goto(path).await?,
            Step::Wait(sel) => admin.wait(sel).await?,
            Step::Choose(sel, value) => admin.choose(sel, value).await?,
            Step::Eval(js) => println!("{}", admin.eval::<serde_json::Value>(js).await?),
            Step::Press(key) => admin.press(key).await?,
            Step::Hover(sel) => admin.hover(sel).await?,
            Step::Axe => {
                let found = admin.axe().await?;
                println!("axe: {} violations", found.len());
                found.iter().for_each(|v| println!("  {}", v.describe()));
            }
            Step::Scroll(sel) => {
                admin.wait(sel).await?;
                let js = format!(
                    "(document.querySelector({sel:?}).scrollIntoView({{block: 'start'}}), true)"
                );
                admin.eval::<bool>(&js).await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(())
}

async fn signed_in(admin: &Admin, path: &Path) -> Result<(), String> {
    admin
        .sign_in("admin@example.com", crate::password::demo())
        .await?;
    admin.wait("[data-testid=item-row]").await?;
    if let Ok(page) = crate::env::get("HEADLA_SCREENSHOT_PAGE") {
        if page.starts_with("/admin") {
            admin.goto(&page).await?;
            admin.wait("[data-testid=app-header]").await?;
        }
    }
    if let Ok(text) = crate::env::get("HEADLA_SCREENSHOT_STEPS") {
        run_steps(admin, &parse_steps(&text)?).await?;
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    // The page itself must never scroll sideways (a table scrolls inside itself).
    let sideways: i64 = admin
        .eval("Math.max(document.documentElement.scrollWidth - innerWidth, (document.querySelector('main')?.scrollWidth ?? 0) - (document.querySelector('main')?.clientWidth ?? 0))")
        .await
        .unwrap_or(-1);
    println!("sideways page scroll: {sideways}px");
    admin.screenshot(path).await
}

pub async fn take(base: &str, path: &Path) -> i32 {
    let (width, height) = size();
    let dark = crate::env::get("HEADLA_SCREENSHOT_THEME").as_deref() == Ok("dark");
    let admin = match Admin::open_sized(base, width, height, dark).await {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let page = crate::env::get("HEADLA_SCREENSHOT_PAGE").unwrap_or_default();
    let result = match page.as_str() {
        p if p.starts_with("public:") => public_page(&admin, &p["public:".len()..], path).await,
        "login" => sign_in_page(&admin, path).await,
        "setup" => setup_page(&admin, path).await,
        _ => signed_in(&admin, path).await,
    };
    admin.close().await;
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("screenshot failed: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_read_in_order() {
        let steps = parse_steps(
            "click:[data-testid=a]; type:[data-testid=b]=hello world ;goto:/admin/users;wait:.x",
        );
        assert_eq!(
            steps,
            Ok(vec![
                Step::Click("[data-testid=a]".into()),
                Step::Type("[data-testid=b]".into(), "hello world".into()),
                Step::Goto("/admin/users".into()),
                Step::Wait(".x".into()),
            ])
        );
        assert_eq!(
            parse_steps("choose:[data-testid=r]=authenticated"),
            Ok(vec![Step::Choose(
                "[data-testid=r]".into(),
                "authenticated".into()
            )])
        );
        assert!(parse_steps("jump:x").is_err());
        assert!(parse_steps("type:no-equals").is_err());
        assert_eq!(parse_steps(""), Ok(vec![]));
    }
}

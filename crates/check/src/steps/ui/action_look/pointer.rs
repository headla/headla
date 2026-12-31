//! The ground of the buttons under the pointer, and the focus ring the keyboard gives them (issue #407).

use super::measure;
use crate::driver::Admin;

/// The outline ground under the pointer: 5 % of the main colour over what is behind.
const OUTLINE: &str = "color-mix(in srgb, var(--primary) 5%, transparent)";

/// Under the pointer: the demo and the colour its ground takes.
const HOVERS: [(&str, &str); 9] = [
    ("g-btn-filled", "var(--primary-hover)"),
    ("g-btn-light", "var(--primary-light-hover)"),
    ("g-btn-outline", OUTLINE),
    ("g-btn-subtle", "var(--primary-light)"),
    ("g-btn-default", "var(--gray-0)"),
    ("g-ai-filled", "var(--primary-hover)"),
    ("g-ai-outline", OUTLINE),
    ("g-ai-default", "var(--gray-0)"),
    ("g-ai-subtle", "var(--primary-light)"),
];

/// The ground of `id` with the pointer over it is `colour` as the browser paints it.
async fn hovered(a: &Admin, id: &str, colour: &str) -> Result<(), String> {
    let sel = format!("[data-testid={id}]");
    a.eval::<bool>(&format!("(document.querySelector('{sel}').scrollIntoView({{ block: 'center' }}), true)")).await?;
    a.hover(&sel).await?;
    // The ground fades in (a 0.12 s transition): look again for up to about half a second.
    let js = format!(
        "(() => {{ const p = document.createElement('i'); p.style.backgroundColor = {colour:?}; document.body.appendChild(p); \
         const want = getComputedStyle(p).backgroundColor; p.remove(); const got = getComputedStyle(document.querySelector('{sel}')).backgroundColor; \
         return got === want ? '' : got + ' (want ' + want + ')'; }})()"
    );
    let mut seen = String::new();
    for _ in 0..30 {
        a.frames(1).await?;
        seen = a.eval(&js).await?;
        if seen.is_empty() {
            return Ok(());
        }
    }
    Err(format!("{id} under the pointer has the ground {seen}"))
}

/// Every hover of [`HOVERS`].
pub(super) async fn hovers(a: &Admin) -> Result<(), String> {
    for (id, colour) in HOVERS {
        hovered(a, id, colour).await?;
    }
    Ok(())
}

/// The focus ring: a real Tab from the first button puts the keyboard focus on the page, then each control is focused in turn.
pub(super) async fn focus(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('[data-testid=g-btn-filled]').focus(), true)").await?;
    a.press("Tab").await?;
    let moved: bool = a.eval("document.activeElement?.dataset.testid === 'g-btn-light'").await?;
    if !moved {
        return Err("Tab from the filled button does not reach the light button".into());
    }
    let done = measure(a, "focus").await;
    a.eval::<bool>("(document.activeElement?.blur(), true)").await?;
    done
}

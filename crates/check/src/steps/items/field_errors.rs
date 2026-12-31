//! Validation errors at the field (issue #256): saving a new article with an empty required Title says "Title is required" under the field, marks it
//! (`aria-invalid`, `aria-describedby`) and moves the keyboard focus to it, without a request and without a banner; a duplicate slug is refused by the
//! server and says "This slug is already used" under the slug, with the focus there and no banner; typing in a field takes its message away.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};

crate::steps::auto_step!("field-errors", 398, |c, r| {
    if let Some(admin) = c.admin {
        field_errors(admin, c.target, r).await;
    }
});

const NEW: &str = "/admin/content/articles/new";

/// What the page says about the field `name`: its message, whether its box is marked, what it points at, and whether it has the focus.
fn state_of(name: &str) -> String {
    format!(
        "(() => {{ const box = document.querySelector('[data-testid=field-{name}]'); \
         const own = box && (box.matches('input,select,textarea,button') ? box : box.querySelector('input,select,textarea,button')); \
         const said = document.querySelector('[data-testid=field-{name}-error]'); \
         return [said ? said.innerText : '', own ? own.getAttribute('aria-invalid') : '', own ? own.getAttribute('aria-describedby') : '', \
                 !!own && document.activeElement === own, document.querySelectorAll('[data-testid=error-alert]').length].join('|'); }})()"
    )
}

/// How far the Title's message stands under the Title's box, in px.
const GAP: &str = "(() => { const box = document.querySelector('[data-testid=field-title]'); \
    const outer = box.closest('.field-box, .input-with-unit') || box; \
    return document.querySelector('[data-testid=field-title-error]').getBoundingClientRect().top - outer.getBoundingClientRect().bottom; })()";

/// An empty required Title: said at the field, marked, focused, and no banner.
async fn required(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait("[data-testid=field-title]").await?;
    a.click("[data-testid=save]").await?;
    a.wait("[data-testid=field-title-error]").await?;
    a.frames(3).await?;
    let state: String = a.eval(&state_of("title")).await?;
    if state != "Title is required|true|field-title-error|true|0" {
        return Err(format!(
            "an empty required Title left the field as {state:?}"
        ));
    }
    // The message stands 4 px under its box here too, where the form puts it in no `.field` (issue #403).
    let gap: f64 = a.eval(GAP).await?;
    if (gap - 4.0).abs() > 1.0 {
        return Err(format!("the message of the Title is {gap:.1} px under its box, not 4 px"));
    }
    a.type_into("[data-testid=field-title]", "Field errors")
        .await?;
    a.wait_until(
        "the message to go when the field is corrected",
        "!document.querySelector('[data-testid=field-title-error]')",
    )
    .await?;
    let after: String = a.eval(&state_of("title")).await?;
    if !after.starts_with("||") {
        return Err(format!("a corrected Title is still marked: {after:?}"));
    }
    Ok("an empty required Title said \"Title is required\" at the field, marked it (aria-invalid, aria-describedby), took the focus there and showed no banner; typing took the message away".into())
}

/// A slug that another article has: the server refuses it, and the message is at the slug.
async fn duplicate(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let taken = t
        .call(
            Request::new(
                "GET",
                "/items/articles?fields=slug&limit=1&filter={\"slug\":{\"_neq\":\"\"}}",
            )
            .token(Some(token)),
        )
        .await;
    let slug = taken.data()[0]["slug"].as_str().unwrap_or("").to_string();
    if slug.is_empty() {
        return Err("no article has a slug to repeat".into());
    }
    a.goto(NEW).await?;
    a.wait("[data-testid=field-slug]").await?;
    a.type_into("[data-testid=field-title]", "A second one")
        .await?;
    // The slug follows the title (issue #278) until it is edited by hand: this replaces what it made from the title.
    a.set_value("[data-testid=field-slug]", &slug).await?;
    a.click("[data-testid=save]").await?;
    a.wait("[data-testid=field-slug-error]").await?;
    a.frames(3).await?;
    let state: String = a.eval(&state_of("slug")).await?;
    if state != "This slug is already used|true|field-slug-error|true|0" {
        return Err(format!("a duplicate slug left the field as {state:?}"));
    }
    Ok(format!("the slug \"{slug}\", which another article has, said \"This slug is already used\" at the field with the focus there and no banner"))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let one = required(a).await?;
    let two = duplicate(a, t, &token).await?;
    Ok(format!("{one}; {two}"))
}

pub(crate) async fn field_errors(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("field-errors", true, d),
        Err(e) => r.record(
            "field-errors",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}

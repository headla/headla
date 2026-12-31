//! The author form and list of the person of `write_only.rs` follow the rights of the model answer (issue #586). The person may read the
//! name of an author, create the name and the email, and change the email only (the email is no part of the public grant, so it is not
//! readable). The saved author has its name disabled and says why, with its email enabled and a hint in its empty box that the stored
//! value is not shown; the new author has both enabled and says that the email is not shown again (issue #1061); the list has no column
//! for the email.
//!
//! The closest step is `write-only-field` (`write_only.rs`), which makes the role; this file only reads its forms, and holds them apart
//! because `write_only.rs` would pass 300 lines.

use crate::driver::Admin;

/// The boxes `name` and `email` of an author form (a value that cannot be changed is text, issue #495, and counts as disabled): is the input disabled, the help text of the box, its hint, and the top of the input itself (or of the text under the label that stands for it): the wrapper of two fields in one row always starts at one height, so it proves nothing (issue #1245); `null` when the box has neither.
const LOOK: &str = "(() => { const b = (k) => document.querySelector(`[data-testid=field-box-${k}]`); const i = (k) => b(k)?.querySelector('input, textarea'); const f = (k) => ({ disabled: i(k) ? i(k).disabled : (b(k)?.querySelector('.read-value') ? true : null), help: b(k)?.querySelector('.description')?.textContent.trim() ?? '', hint: i(k)?.placeholder ?? '', top: (i(k) ?? b(k)?.querySelector('.read-value-text'))?.getBoundingClientRect().top ?? null }); return { name: f('name'), email: f('email') }; })()";

#[derive(serde::Deserialize, Debug)]
struct Box {
    disabled: Option<bool>,
    help: String,
    hint: String,
    top: Option<f64>,
}

#[derive(serde::Deserialize, Debug)]
struct Look {
    name: Box,
    email: Box,
}

/// What the form of an author at 1440 px must show (the two fields of the row start at one height): the saved one (`saved`) locks the name with a reason and hints at the hidden email.
fn wrong(look: &Look, saved: bool) -> Option<String> {
    let (name, email) = (&look.name, &look.email);
    if let Err(none) = crate::must_measure::measured("the author form check", "name or email input", [name.top, email.top].iter().flatten().count()) {
        return Some(none);
    }
    let ok = name.disabled == Some(saved)
        && email.disabled == Some(false)
        && (name.help.starts_with("You may not change") == saved)
        && (email.help.starts_with("Not shown to you") == saved)
        // Issue #1061: the new author says too that the email is write-only, under its label and in its hint.
        && (email.help.starts_with("You can fill this in") == !saved)
        && email.hint.contains("not shown again")
        && !email.hint.ends_with('.')
        && matches!((name.top, email.top), (Some(a), Some(b)) if (a - b).abs() <= 1.0);
    (!ok).then(|| format!("the name is {name:?}, the email {email:?}"))
}

/// The saved author, then the new one, then the column menu of the list.
pub(super) async fn rights(a: &Admin, id: &str) -> Result<(), String> {
    for (path, saved) in [(format!("/admin/content/authors/{id}"), true), ("/admin/content/authors/new".to_string(), false)] {
        a.goto(&path).await?;
        a.wait("[data-testid=field-box-email]").await?;
        let look: Look = a.eval(LOOK).await?;
        if let Some(fault) = wrong(&look, saved) {
            return Err(format!("{path}: {fault}"));
        }
        let kind = if saved { "saved" } else { "new" };
        for (w, h) in [(1440, 900), (390, 844)] {
            a.resize(w, h).await?;
            a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
            a.mouse_away().await?;
            a.settled().await?;
            if let Some(file) = crate::env::review_shot(&format!("field-rights-{kind}-light-{w}")) {
                a.screenshot(&file).await?;
            }
        }
        a.resize(1440, 900).await?;
    }
    a.goto("/admin/content/authors").await?;
    a.wait("[data-testid=th-name]").await?;
    a.click("[data-testid=columns-menu]").await?;
    a.wait("[data-testid=columns-list]").await?;
    let keys = "[...document.querySelectorAll('[data-testid^=col-toggle-]')].map((e) => e.dataset.testid.slice(11))";
    let listed: Vec<String> = a.eval(keys).await?;
    if !listed.iter().any(|k| k == "name") || listed.iter().any(|k| k == "email") {
        return Err(format!("the column menu of the authors lists {listed:?}: it needs the name and not the email"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_box(disabled: bool, help: &str, hint: &str) -> Box {
        Box { disabled: Some(disabled), help: help.into(), hint: hint.into(), top: Some(300.0) }
    }

    // The closest test is the step's own run on the cloud; no test in this crate reads a form, so this is the first of its parts.
    #[test]
    fn the_saved_author_locks_the_name_with_a_reason_and_hints_at_the_hidden_email() {
        let saved = Look { name: the_box(true, "You may not change this field.", ""), email: the_box(false, "Not shown to you. Type to replace it.", "Enter email (not shown again)") };
        assert_eq!(wrong(&saved, true), None);
        assert!(wrong(&saved, false).is_some(), "a new author has no locked name");
        let bare = Look { name: the_box(true, "", ""), email: the_box(false, "", "Enter email (not shown again)") };
        assert!(wrong(&bare, true).is_some(), "a locked name without a reason is wrong");
        let write_only = "You can fill this in, but it is not shown again after you save.";
        let fresh = Look { name: the_box(false, "", ""), email: the_box(false, write_only, "Enter email (not shown again)") };
        assert_eq!(wrong(&fresh, false), None);
        let silent = Look { name: the_box(false, "", ""), email: the_box(false, "", "Enter email") };
        assert!(wrong(&silent, false).is_some(), "a new author must say that the email is write-only");
    }

    // The closest test is the one above; it gives both fields the same top, and this one moves one of them, and takes one away.
    #[test]
    fn the_inputs_of_the_two_fields_start_at_one_height_and_both_are_measured() {
        let write_only = "You can fill this in, but it is not shown again after you save.";
        let fresh = |name_top: Option<f64>, email_top: Option<f64>| Look {
            name: Box { top: name_top, ..the_box(false, "", "") },
            email: Box { top: email_top, ..the_box(false, write_only, "Enter email (not shown again)") },
        };
        assert_eq!(wrong(&fresh(Some(300.0), Some(300.5)), false), None);
        assert!(wrong(&fresh(Some(300.0), Some(312.0)), false).is_some(), "inputs 12 px apart are not in one row");
        assert_eq!(wrong(&fresh(None, None), false).as_deref(), Some("the author form check measured nothing: no name or email input on the page"));
        assert!(wrong(&fresh(None, Some(300.0)), false).is_some(), "a name with no input is no row of two");
        assert!(wrong(&fresh(Some(300.0), None), false).is_some(), "an email with no input measured nothing");
    }
}

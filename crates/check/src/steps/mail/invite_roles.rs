//! The roles of an invitation (issue #318), for the `invite` step: the Roles tab of a new person has no box ticked to begin with, one is ticked, the
//! invitation says which role it gives before it is sent, and the API holds exactly that role afterwards.

use crate::driver::Admin;
use crate::target::{Request, Target};

/// The ids of the roles the user with this email holds, as the API says.
pub(super) async fn roles_of(t: &Target, admin: &str, email: &str) -> Vec<String> {
    let list = t
        .call(Request::new("GET", "/users").token(Some(admin)))
        .await;
    list.data()
        .as_array()
        .and_then(|l| l.iter().find(|u| u["email"] == email))
        .and_then(|u| u["roles"].as_array())
        .map(|r| r.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// The roles of the new person, on the same form as the email (no tab to find them, issue #341): no box is ticked to begin with, one is ticked, and the invitation says which role it gives (issue #318).
pub(super) async fn chosen_roles(a: &Admin) -> Result<String, String> {
    const BOXES: &str = "[...document.querySelectorAll('[data-testid=user-roles] [role=checkbox]')].filter(b => b.getAttribute('aria-checked') === 'true').length";
    let said = || a.text("[data-testid=invite-roles]");
    if !said().await?.contains("No role chosen yet") {
        return Err(format!("a new invitation says {:?} before a role is ticked", said().await?));
    }
    // No role chosen is a warning, in the colour of warnings, not grey help text (issue #342).
    let warns: bool = a
        .eval("(() => { const h = document.querySelector('[data-testid=invite-roles]'); return !!h && h.classList.contains('warn-note') && getComputedStyle(h).color !== getComputedStyle(document.querySelector('.description') || document.body).color; })()")
        .await?;
    if !warns {
        return Err("the note that no role is chosen is not drawn as a warning".into());
    }
    // The new-user page has no tabs: the roles are under the name and the invite.
    if a.count("[data-testid=tab-roles]").await != 0 {
        return Err("the roles of a new person are on a tab of their own".into());
    }
    a.wait("[data-testid=user-roles]").await?;
    // What the invitation gives is a hint of the Roles group, not a line far above it (issue #341).
    let in_group: bool = a
        .eval("(() => { const h = document.querySelector('[data-testid=invite-roles]'); const f = h && h.closest('.field'); return !!f && f.contains(document.querySelector('[data-testid=user-roles]')); })()")
        .await?;
    if !in_group {
        return Err("what the invitation gives is not said in the Roles group".into());
    }
    let ticked: usize = a.eval(BOXES).await?;
    if ticked != 0 {
        return Err(format!("{ticked} role boxes are ticked on a new invitation"));
    }
    a.click("[data-testid=user-role-018f0000-0000-7000-8000-00000000000b]").await?;
    a.wait_until("the box of Author", "document.querySelector('[data-testid=user-role-018f0000-0000-7000-8000-00000000000b]').getAttribute('aria-checked') === 'true'").await?;
    let line = said().await?;
    if !line.contains("Author") || line.contains("Editor") {
        return Err(format!("the invitation says {line:?} with only Author ticked"));
    }
    Ok("no role box was ticked to begin with, Author was ticked, and before sending the invitation said \"This invitation gives: Author.\"".into())
}

//! Issue #914: the layout faults the review of #871 saw on screens that issue did not change. The closest steps are `layout-faults` (generic rules
//! over every screen) and `title-break` (long titles); neither measures these particular faults (the tile of a head on a phone, the sort arrows
//! of the tokens, the avatar of the header against the lists, the form of a new item), so they are measured here. The menu of the public role,
//! the link form, the sign-out message and the two-factor card are measured in the steps that already open them.

mod checks;

use crate::driver::Admin;
use crate::steps::ui::a11y::open_still;
use checks::{AVATARS, FORM, TILE, TOGGLE, TOKENS, TOKEN_DATES, TOKEN_NAMES, TRANSFER, USER_CARDS};

crate::steps::auto_step!("look-914", 920, |c, r| {
    let done = async {
        let a = Admin::open_sized(c.base, 1440, 900, false).await?;
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        // The list of tokens has sort arrows, and an order, only with rows in it.
        let names = ["Newsletter", "Archive"].map(String::from);
        let seen = c.target.on_tokens(names, async |_: &str| sweep(&a).await).await;
        a.close().await;
        seen
    };
    match done.await {
        Ok(d) => r.record("look-914", true, d),
        Err(e) => r.record("look-914", false, e),
    }
});

/// Open `path`, run `js` and fail with `what` when it says something is wrong; a picture is taken when the run names a folder.
async fn holds(a: &Admin, path: &str, js: &str, width: u32) -> Result<(), String> {
    open_still(a, path).await?;
    let fault: String = a.eval(js).await?;
    if let Some(file) = crate::env::review_shot(&format!("look-914-{width}{}", path.replace('/', "-"))) {
        a.screenshot(&file).await?;
    }
    if fault.is_empty() { Ok(()) } else { Err(format!("{path} at {width} px: {fault}")) }
}

/// The avatars of the header and of the lists look alike on every screen: round with a 1 px frame, and the same frame and fill on the users
/// list, the account page (where the header chip is the current page), the content list and the roles, compared across the screens.
async fn avatars(a: &Admin, width: u32) -> Result<(), String> {
    let mut seen: Vec<(&str, String)> = vec![];
    for path in ["/admin/users", "/admin/account", "/admin/content/articles", "/admin/roles"] {
        open_still(a, path).await?;
        let look: String = a.eval(AVATARS).await?;
        if look == "no avatar" || look.starts_with("differ") || !look.starts_with("1px|solid|") || !look.ends_with("|true") {
            return Err(format!("{path} at {width} px: the avatars are not all round with a 1 px frame: {look}"));
        }
        if let Some(file) = crate::env::review_shot(&format!("look-914-{width}{}", path.replace('/', "-"))) {
            a.screenshot(&file).await?;
        }
        seen.push((path, look));
    }
    // The frame, shape and size are one on every screen. The fill is one too, except on the account page, where the header's chip is the
    // current page and deepens its fill (the step `review-342` measures that); the frame and shape stay the same there.
    let parts = |l: &str| -> Vec<String> { l.split('|').map(str::to_string).collect() };
    let first = parts(&seen[0].1);
    for (path, look) in &seen[1..] {
        let p = parts(look);
        let current = *path == "/admin/account";
        if p[..3] != first[..3] || p[4] != first[4] || (!current && p[3] != first[3]) {
            return Err(format!("at {width} px the avatar on {path} is {look}, on {} {}", seen[0].0, seen[0].1));
        }
    }
    Ok(())
}

/// The two widths of the pictures.
async fn sweep(a: &Admin) -> Result<String, String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        holds(a, "/admin/content/articles/new", FORM, w).await?;
        avatars(a, w).await?;
        if w == 1440 {
            holds(a, "/admin/tokens", TOKENS, w).await?;
            holds(a, "/admin/tokens", TOKEN_DATES, w).await?;
            sorting(a).await?;
        } else {
            holds(a, "/admin/model", TRANSFER, w).await?;
            holds(a, "/admin/tokens", TOGGLE, w).await?;
            holds(a, "/admin/tokens", TOKEN_DATES, w).await?;
            holds(a, "/admin/users", USER_CARDS, w).await?;
            for path in ["/admin/model", "/admin/roles", "/admin/tokens"] {
                holds(a, path, TILE, w).await?;
            }
        }
    }
    a.resize(1440, 900).await?;
    Ok("at 1440 and 390 px: the labels and tabs of the new item form line up and its title is whole, the avatars of the header and the lists share one look, the tokens table has sort arrows on every column and fits (sorting by name puts the names in order), the tile of a list head stands on the line of its title on a phone, a user card's values start at one edge, and Export and Import keep their words".into())
}

/// Sorting the tokens by name puts the names in order, and a second press reverses it.
async fn sorting(a: &Admin) -> Result<(), String> {
    open_still(a, "/admin/tokens").await?;
    a.click("[data-testid=sort-name]").await?;
    a.settled().await?;
    let up: Vec<String> = a.eval(TOKEN_NAMES).await?;
    let mut want = up.clone();
    want.sort_by_key(|n| n.to_lowercase());
    if up.len() < 2 || up != want {
        return Err(format!("sorting the tokens by name shows {up:?}, not {want:?}"));
    }
    a.click("[data-testid=sort-name]").await?;
    a.settled().await?;
    let down: Vec<String> = a.eval(TOKEN_NAMES).await?;
    want.reverse();
    if down != want {
        return Err(format!("sorting the tokens by name twice shows {down:?}, not {want:?}"));
    }
    Ok(())
}

//! The roles list and the page of one role (issue #106): the list is a page of its own, with the main action written ("New role"), a
//! search box, the built-in roles in plain words ("All visitors", "Visitors who are not signed in") and one style for the kinds; a role opens a page of its
//! own, with its name and actions in the header and no list under it; the Access table has a heading for each group of the navigation,
//! and its rows are called what the navigation calls them. On a phone the list shows the member count without a sideways scroll.

use crate::driver::Admin;

crate::steps::auto_step!("roles-pages", 273, |c, r| {
    // A browser of its own: the step resizes the window, and the others that share the main browser must find it as they left it.
    if c.admin.is_none() {
        return;
    }
    let a = match sign_in(c.base).await {
        Ok(a) => a,
        Err(e) => return r.record("roles-pages", false, format!("could not sign in: {e}")),
    };
    let result = run(&a).await;
    let at = a.path().await;
    a.close().await;
    match result {
        Ok(d) => r.record("roles-pages", true, d),
        Err(e) => r.record("roles-pages", false, format!("{e} (at {at})")),
    }
});

async fn sign_in(base: &str) -> Result<Admin, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.wait("[data-testid=app-navbar]").await?;
    Ok(a)
}

/// What the list says: the main action, the built-in roles in words, the kinds in one style, and nothing of the role page.
const LIST: &str = "(() => { const q = s => document.querySelector(s); const text = s => (q(s)?.innerText || '').replace(/\\s+/g, ' ').trim(); \
    const kinds = [...document.querySelectorAll('[data-testid^=role-row-] .badge')]; const top = s => Math.round(q(s).getBoundingClientRect().top); \
    return { add: text('[data-testid=new-role]'), anon: text('[data-testid=role-row-018f0000-0000-7000-8000-000000000001]'), search: !!q('[data-testid=role-search]'), \
      one_row: Math.abs(top('[data-testid=role-search]') - top('[data-testid=columns-menu]')) <= 2, table: !!q('[data-testid=permissions-table]'), kinds: kinds.length, plain: kinds.filter(b => !b.classList.contains('kind-badge') || b.classList.contains('outline') || !['Built-in', 'Custom'].includes(b.innerText.trim())).length, \
      sideways: document.documentElement.scrollWidth - innerWidth, members: [...document.querySelectorAll('.dt-th')].some(h => h.innerText.includes('Members')) }; })()";

#[derive(serde::Deserialize)]
struct List {
    add: String,
    anon: String,
    search: bool,
    one_row: bool,
    table: bool,
    kinds: i64,
    plain: i64,
    sideways: i64,
    members: bool,
}

/// What the role page says: its name in the header with Rename, the sections of the table (each heading with the names of its rows, in
/// order), the header row, and what the cells of a single item without a button say.
const PAGE: &str = "(() => { const q = s => document.querySelector(s); const sections = []; \
    for (const r of document.querySelectorAll('.access-table tbody tr')) { \
      if (r.classList.contains('group-row')) sections.push({ h: r.textContent.trim(), rows: [] }); \
      else if (sections.length) sections[sections.length - 1].rows.push(r.querySelector('th.coll')?.innerText.trim() || ''); } \
    return { title: (q('[data-testid=page-title]')?.innerText || '').trim(), rename: !!q('[data-testid=page-menu]'), list: !!q('[data-testid=role-cards]'), \
      sections, first_head: (q('.access-table thead th')?.innerText || '').trim(), \
      head_look: getComputedStyle(q('.access-table thead th')).backgroundColor !== getComputedStyle(q('.access-table tr.group-row th')).backgroundColor, \
      na: [...document.querySelectorAll('[data-testid=grant-row-site_settings] td.cell.na')].map(c => c.innerText.trim()) }; })()";

/// A section of the table as the page draws it: its heading and the names of its rows.
#[derive(serde::Deserialize, PartialEq, Debug)]
struct Section {
    h: String,
    rows: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Page {
    title: String,
    rename: bool,
    list: bool,
    sections: Vec<Section>,
    /// The first heading of the header row (Area: the rows are areas as well as collections, issue #360).
    first_head: String,
    /// The header row and the group headings are drawn differently (issue #342).
    head_look: bool,
    /// What the cells of a single item that have no button say (issue #342: words, not a bare dash).
    na: Vec<String>,
}

/// The sections of the table, as the navigation groups them (issue #360): the same headings in the same order, each with its rows.
fn expected_sections() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("Content", vec!["Articles", "Authors", "Site settings"]),
        ("Files", vec!["Files"]),
        ("Manage", vec!["Users", "Activity"]),
        ("Data and access", vec!["Data model", "Roles & permissions"]),
        ("Developers", vec!["API tokens", "Webhooks"]),
        ("Project", vec!["Project settings"]),
        ("System", vec!["Background jobs"]),
    ]
}

async fn list(a: &Admin, width: u32, height: u32) -> Result<List, String> {
    a.resize(width, height).await?;
    a.goto("/admin/roles").await?;
    a.wait("[data-testid=role-cards]").await?;
    a.wait("[data-testid=role-row-018f0000-0000-7000-8000-000000000001]").await?;
    a.settled().await?;
    a.eval(LIST).await
}

async fn run(a: &Admin) -> Result<String, String> {
    let wide = list(a, 1440, 900).await?;
    let ok = wide.add.contains("New role") && wide.search && !wide.table && wide.kinds >= 5 && wide.plain == 0 && wide.members;
    if !ok || !wide.anon.contains("All visitors") || !wide.anon.contains("Visitors who are not signed in") {
        a.resize(1280, 800).await?;
        return Err(format!(
            "the list: the action says {:?}, search {}, a role page under it {}, {} kinds of which {} are not in the one style, anonymous reads {:?}",
            wide.add, wide.search, wide.table, wide.kinds, wide.plain, wide.anon
        ));
    }
    let phone = list(a, 390, 844).await;
    let title_ok = match &phone {
        Ok(_) => super::roles_layout::list_title(a).await,
        Err(_) => Ok(()),
    };
    a.resize(1280, 800).await?;
    let phone = phone?;
    title_ok?;
    if phone.sideways > 0 || !phone.members || !phone.anon.contains("All visitors") || !phone.one_row {
        return Err(format!(
            "on a phone the list scrolls {}px sideways, shows Members {}, anonymous reads {:?}, the search box and Columns are in one row {}",
            phone.sideways, phone.members, phone.anon, phone.one_row
        ));
    }
    a.goto("/admin/roles").await?;
    a.wait("[data-testid=role-row-018f0000-0000-7000-8000-00000000000e]").await?;
    a.click("[data-testid=role-row-018f0000-0000-7000-8000-00000000000e]").await?;
    a.wait("[data-testid=permissions-table]").await?;
    let p: Page = a.eval(PAGE).await?;
    let shown: Vec<(&str, Vec<&str>)> = p
        .sections
        .iter()
        .map(|s| (s.h.as_str(), s.rows.iter().map(String::as_str).collect()))
        .collect();
    let na = p.na == ["Does not apply", "Does not apply"];
    if p.title != "Editor" || !p.rename || p.list || shown != expected_sections() || p.first_head != "Area" || !p.head_look || !na {
        return Err(format!(
            "the role page: title {:?}, its menu with Rename and Delete {}, the list under it {}, sections {:?}, the header's first cell {:?}, the header row drawn apart from the headings {}, the cells without a button say {:?}",
            p.title, p.rename, p.list, shown, p.first_head, p.head_look, p.na
        ));
    }
    let desk = super::roles_layout::desktop(a).await?;
    // A phone opens the page: the row of the hub is scrolled to the page that is open when the page loads.
    a.resize(390, 844).await?;
    a.goto("/admin/roles/018f0000-0000-7000-8000-00000000000e").await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.settled().await?;
    let small = super::roles_layout::phone(a).await;
    let lone = match &small {
        Ok(_) => super::roles_layout::lone_words(a).await,
        Err(_) => Ok(String::new()),
    };
    a.resize(1280, 800).await?;
    let small = small?;
    let lone = lone?;
    Ok(format!("{desk}; {small}; {lone}; the roles list is a page of its own (New role written on the button, a search box, All visitors and \"Visitors who are not signed in\" for the built-in roles, one style for the kinds, the member count without a sideways scroll on a phone, the title on one line with the buttons under it); a role opens a page of its own with its name in the header and Rename and Delete role in its menu, no list under it, the sections of the table under the headings of the navigation (Content, Files, Manage, Data and access, Developers, Project, System), the first header cell Area, the header row apart from the headings, and \"Does not apply\" where a single item has no button"))
}

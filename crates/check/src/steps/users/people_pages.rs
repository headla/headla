//! More people and roles than one answer holds (issue #1633): the pages that show them and the pickers that offer them read page by page, so
//! nobody is left out. The closest step is `people-read-fields` (`people_fields.rs`), which looks at the same pages; it cannot be
//! extended, because it runs on the server of the whole run, whose answers hold everybody.
//!
//! The step serves the project a second time, at an address of its own, by a server whose answers hold [`MOST`] entries. There the API
//! refuses the whole list, and the administrator still finds everybody: in the list of people and its search, in the person picker of an
//! item, among the people who can be added to a role, in the list of roles and among the roles of a new person. Pictures of the list and the
//! picker go to `shots/review-1633/`. What the step makes is removed on every path.

use super::manager_kit::{self as kit, Made, Spec};
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::target::{Request, Target};
use headla::{connections, libs::core::MaxLimit, Started};
use serde_json::json;
use std::future::Future;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

crate::steps::auto_step!(local "people-pages", 99, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::beside(OURS));
    let work = run(c.target, &made);
    kit::finish("people-pages", r, (c.target, &made, began), work).await;
});

/// The most entries an answer of the second server holds: fewer than the roles, and much fewer than the people.
const MOST: &str = "4";

/// The role the people hold; by name it is the last of the roles.
const MAKE: Spec = Spec { email: "zz-page-01@example.com", role: "Zz page people", grants: &[] };

/// The other people: with the first and the demo they fill three pages. By address the last one is the last of all.
const MORE: [&str; 7] = [
    "zz-page-02@example.com",
    "zz-page-03@example.com",
    "zz-page-04@example.com",
    "zz-page-05@example.com",
    "zz-page-06@example.com",
    "zz-page-07@example.com",
    LAST,
];
const LAST: &str = "zz-page-last@example.com";

/// The collection whose items name a person.
const TASKS: &str = "people_pages_tasks";
const OURS: Names<'static> = Names { collections: &[TASKS], ..Names::NONE };

/// The task of the second server, which ends when this is dropped: also when the time limit drops the step half-way (issue #1656).
struct Serving(JoinHandle<()>);

impl Serving {
    fn of(server: impl Future<Output = ()> + Send + 'static) -> Serving {
        Serving(tokio::spawn(server))
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The project of `local` served once more, by a server whose answers hold [`MOST`] entries: its address, and what serves it.
async fn served(local: &Started) -> Result<(String, Serving), String> {
    let mut edge = local.edge.clone();
    edge.max_limit = MaxLimit::from_text(Some(MOST))?;
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| format!("no port for the second server: {e}"))?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    let serving = Serving::of(connections::serve(listener, local.services.clone(), edge));
    Ok((format!("http://{address}"), serving))
}

/// How many people and roles there are, by the server of the run, and that the second one, `small`, refuses to list them at once.
async fn too_many(t: &Target, small: &Target, token: &str) -> Result<(usize, usize), String> {
    let mut many = [0, 0];
    for (n, list) in many.iter_mut().zip(["/users", "/roles"]) {
        let all = t.call(Request::new("GET", list).token(Some(token))).await;
        *n = all.data().as_array().map_or(0, Vec::len);
        let whole = small.call(Request::new("GET", list).token(Some(token))).await;
        if whole.status != 400 {
            return Err(format!("{list} has {n} entries, and the server that holds {MOST} answered {}", whole.status));
        }
    }
    Ok((many[0], many[1]))
}

/// The list at `path` with its rows `row` shows `want` of them, and the text of the page has `last`.
async fn listed(a: &Admin, (path, row): (&str, &str), want: usize, last: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(row).await?;
    a.settled().await?;
    let (rows, text) = (a.count(row).await, a.text("main").await?);
    if rows != want || !text.contains(last) {
        return Err(format!("{path} shows {rows} of {want} rows, and {last} is there: {}", text.contains(last)));
    }
    Ok(())
}

/// The list of people has all `people`, and its search finds the last one.
async fn people_page(a: &Admin, people: usize) -> Result<(), String> {
    const ROW: &str = "[data-testid=user-row]";
    listed(a, ("/admin/users", ROW), people, LAST).await?;
    kit::pictured(a, (1633, "people")).await?;
    a.set_value("[data-testid=user-search]", LAST).await?;
    a.wait_until("the search to find one person", &format!("document.querySelectorAll({ROW:?}).length === 1")).await?;
    let found = a.text(ROW).await?;
    if found.contains(LAST) { Ok(()) } else { Err(format!("the search for {LAST} found {found:?}")) }
}

/// The options of the list that is open: their texts.
const OPTIONS: &str = "[...document.querySelectorAll('.popover [role=option]')].map(o => o.innerText)";

/// The person picker of a new item offers everybody, finds the last one by their address and takes them.
async fn item_picker(a: &Admin, people: usize) -> Result<(), String> {
    const FIELD: &str = "[data-testid=field-person]";
    a.goto(&format!("/admin/content/{TASKS}/new")).await?;
    a.wait(FIELD).await?;
    a.settled().await?;
    a.click(FIELD).await?;
    a.wait_until("everybody in the picker", &format!("{OPTIONS}.length === {people}")).await?;
    a.type_keys(LAST).await?;
    a.wait_until("the picker to find the last person", &format!("{OPTIONS}.length === 1 && {OPTIONS}[0].includes({LAST:?})")).await?;
    kit::pictured(a, (1633, "picker")).await?;
    a.press("Enter").await?;
    a.wait_until("the last person in the field", &format!("document.querySelector({FIELD:?}).innerText.includes({LAST:?})")).await
}

/// The page of the role `id`, which everybody we made holds, offers all `others` as new members.
async fn members_picker(a: &Admin, id: &str, others: usize) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{id}")).await?;
    a.click_ready("[data-testid=tab-members]").await?;
    a.wait("[data-testid=member-pick]").await?;
    a.settled().await?;
    let members = a.count("[data-testid=member-row]").await;
    if members != MORE.len() + 1 {
        return Err(format!("the role shows {members} members"));
    }
    a.click("[data-testid=member-pick]").await?;
    a.wait_until("everybody else in the member picker", &format!("{OPTIONS}.length === {others}")).await
}

/// The list of roles has all `roles`, and the form of a new person offers the last one.
async fn roles(a: &Admin, roles: usize) -> Result<(), String> {
    listed(a, ("/admin/roles", "[data-testid^=role-row-]"), roles, MAKE.role).await?;
    a.goto("/admin/users/new").await?;
    a.wait("[data-testid=user-roles]").await?;
    a.settled().await?;
    let offered = a.text("[data-testid=user-roles]").await?;
    if offered.contains(MAKE.role) { Ok(()) } else { Err(format!("a new person is offered the roles {offered:?}")) }
}

/// The collection of the tasks.
async fn tasks(t: &Target, token: &str) -> Result<(), String> {
    clean::leftovers(t, token, OURS).await?;
    let fields = json!([{"field": "title", "type": "string"}, {"field": "person", "type": "uuid", "related_collection": "users"}]);
    let made = json!({"collection": TASKS, "meta": {"id_type": "number"}, "fields": fields});
    let r = t.call(Request::new("POST", "/collections").token(Some(token)).body(made)).await;
    if r.status < 300 { Ok(()) } else { Err(format!("the collection: {} {}", r.status, r.text)) }
}

/// Every check, in a browser of its own at the second server `small`.
async fn checks(t: &Target, small: String, (token, id): (&str, &str)) -> Result<(usize, usize), String> {
    tasks(t, token).await?;
    let (people, all_roles) = too_many(t, &Target::Remote(small.clone()), token).await?;
    let a = kit::open_as(&small, "admin@example.com", crate::password::demo()).await?;
    let done = async {
        people_page(&a, people).await?;
        item_picker(&a, people).await?;
        members_picker(&a, id, people - MORE.len() - 1).await?;
        roles(&a, all_roles).await
    }
    .await;
    a.close().await;
    done.map(|()| (people, all_roles))
}

async fn run(t: &Target, made: &Made) -> Result<String, String> {
    let local = t.local().ok_or("the step needs the server in the process")?;
    let id = kit::seed(t, made, &MAKE).await?;
    for email in MORE {
        kit::add(t, made, email, &id).await?;
    }
    let token = kit::admin(t).await?;
    let (small, _serving) = served(local).await?;
    let (people, roles) = checks(t, small, (&token, &id)).await?;
    Ok(format!("on a server whose answers hold {MOST} entries, the list of people shows all {people} and finds the last one, the person picker and the member picker offer everybody, and all {roles} roles are listed and offered"))
}

#[cfg(test)]
#[path = "people_pages_tests.rs"]
mod tests;

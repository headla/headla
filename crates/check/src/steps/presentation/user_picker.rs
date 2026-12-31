//! The user picker (issue #393): a field that holds the id of a person (the `user_id` of an author) is chosen by name or email, with
//! the mouse or with the keyboard alone; the field and the list of authors show the person's name and never the id, and the chosen
//! person is what the item stores. The closest test is `control-radio-clear` in `radio_clear.rs`, which drives another control of
//! the item form; it cannot be extended, because this is another control on another collection (the authors) that searches the
//! people of the project, and a file of its own keeps both under 300 lines. How the open list looks is `user_picker_look`.

use super::controls::axe_clean;
use super::user_picker_look::{pictures, search, SEARCH};
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("control-user", 373, |c, r| {
    if let Some(admin) = c.admin {
        match pick(admin, c.target).await {
            Ok(d) => r.record("control-user", true, d),
            Err(e) => r.record("control-user", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// The field of the author: its button shows this text. In brackets, so `{SHOWN} === name` compares the text (unbracketed,
/// `??` would bind the comparison to the empty text).
const SHOWN: &str = "(document.querySelector('[data-testid=field-user_id]')?.innerText.trim() ?? '')";

/// How the `user_id` field of the authors was before the step: it is put back exactly so after (issue #393 review), and a project
/// upgraded from a release where the field did not point at the users yet gets the picker for the step only.
#[derive(Debug, PartialEq)]
struct Original {
    hidden: bool,
    control: String,
    format: String,
}

impl Original {
    /// Read from the answer of `GET /fields/authors/user_id`.
    fn of(field: &Value) -> Result<Original, String> {
        let meta = &field["meta"];
        let text = |k: &str| meta[k].as_str().map(str::to_string).ok_or(format!("the field has no {k}"));
        let hidden = meta["hidden"].as_bool().ok_or("the field does not say whether it is hidden")?;
        Ok(Original { hidden, control: text("control")?, format: text("format")? })
    }

    /// What the step changes for its run: the picker and the name when the field has other ones.
    fn for_the_step(&self) -> Option<Value> {
        let picker = self.control == "user" && self.format == "user-name";
        (!picker).then(|| json!({"meta": {"control": "user", "format": "user-name"}}))
    }

    /// What puts the field back as it was: always whether it is hidden, and the control and format when the step changed them.
    fn restore(&self) -> Value {
        match self.for_the_step() {
            Some(_) => json!({"meta": {"hidden": self.hidden, "control": self.control, "format": self.format}}),
            None => json!({"meta": {"hidden": self.hidden}}),
        }
    }
}

/// The people and authors the step works with.
struct Cast {
    token: Option<String>,
    users: Value,
    /// The author who writes as a person, and the one who writes as nobody.
    held: String,
    free: String,
}

/// The id of the first row of a list answer that `pick` finds.
fn find(list: &Value, pick: impl Fn(&Value) -> bool) -> Option<String> {
    list.as_array()?.iter().find(|row| pick(row)).and_then(|row| match &row["id"] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

/// The name the admin shows for the person `id`: first and last name, else the email (as `people::name_of`).
fn name_of(users: &Value, id: &str) -> String {
    let Some(u) = users.as_array().and_then(|all| all.iter().find(|u| u["id"] == id)) else {
        return String::new();
    };
    let text = |k: &str| u[k].as_str().unwrap_or("").trim().to_string();
    let name = format!("{} {}", text("first_name"), text("last_name")).trim().to_string();
    if name.is_empty() { text("email") } else { name }
}

/// Pick the editor for an author without a person with the mouse, then another person with the keyboard, and see the name in the
/// list of authors; the author is put back after.
async fn pick(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin().await;
    let users = t.call(Request::new("GET", "/users").token(token.as_deref())).await.data().clone();
    let authors = t.call(Request::new("GET", "/items/authors?fields=id,name,user_id").token(token.as_deref())).await.data().clone();
    let held = find(&authors, |x| x["user_id"].is_string()).ok_or("no author with a person")?;
    let free = find(&authors, |x| x["user_id"].is_null()).ok_or("no author without a person")?;
    let field = |method: &'static str| Request::new(method, "/fields/authors/user_id").token(token.as_deref());
    let original = Original::of(t.call(field("GET")).await.data())?;
    if let Some(change) = original.for_the_step() {
        t.call(field("PATCH").body(change)).await;
    }
    let cast = Cast { token: token.clone(), users, held, free };
    let result = run(a, t, &cast).await;
    let back = Request::new("PATCH", &format!("/items/authors/{}", cast.free)).token(cast.token.as_deref()).body(json!({"user_id": null}));
    t.call(back).await;
    let put_back = t.call(field("PATCH").body(original.restore())).await;
    match (result, put_back.status) {
        (Ok(_), status) if status >= 400 => Err(format!("the field of the authors could not be put back: {}", put_back.text)),
        (result, _) => result,
    }
}

async fn run(a: &Admin, t: &Target, c: &Cast) -> Result<String, String> {
    let editor = find(&c.users, |u| u["email"] == "editor@example.com").ok_or("no editor account")?;
    let held = t.call(Request::new("GET", &format!("/items/authors/{}", c.held)).token(c.token.as_deref())).await;
    let person = held.data()["user_id"].as_str().unwrap_or_default().to_string();
    // The author who writes as a person shows that person's name, not the id it holds.
    a.goto(&format!("/admin/content/authors/{}", c.held)).await?;
    a.wait_until("the name of the person", &format!("{SHOWN} === {:?}", name_of(&c.users, &person))).await?;
    let mouse = choose(a, t, c, &editor).await?;
    let keys = keyboard(a, t, c, &name_of(&c.users, &editor)).await?;
    let list = listed(a, t, c, &person).await?;
    Ok(format!("{mouse}; {keys}; {list}"))
}

/// What the open list is like, for a report of a wait that ran out: the search text, the active option and the first options.
const LIST: &str = "JSON.stringify({search: document.querySelector('.popover .lb-search input')?.value ?? null, \
    focus: document.activeElement?.getAttribute('data-testid') ?? document.activeElement?.tagName ?? null, \
    active: document.activeElement?.getAttribute('aria-activedescendant') ?? null, \
    options: [...document.querySelectorAll('.popover [role=option]')].slice(0, 4).map(o => o.id + '=' + (o.dataset.value ?? ''))})";

/// The open list as `LIST` reads it; when the page cannot be read, the cause of that instead of an empty text.
async fn the_list(a: &Admin) -> String {
    a.eval::<String>(LIST).await.unwrap_or_else(|e| format!("(could not be read: {e})"))
}

/// Wait until the author `free` holds `id` in the API.
async fn stored(t: &Target, c: &Cast, id: &str) -> Result<String, String> {
    crate::wait::until("the saved person", std::time::Duration::from_secs(15), || async {
        let r = t.call(Request::new("GET", &format!("/items/authors/{}", c.free)).token(c.token.as_deref())).await;
        r.data()["user_id"].as_str().filter(|held| *held == id).map(str::to_string)
    })
    .await
}

/// With the mouse: search by part of the email, click the editor, save, and read the page again.
async fn choose(a: &Admin, t: &Target, c: &Cast, editor: &str) -> Result<String, String> {
    let name = name_of(&c.users, editor);
    a.goto(&format!("/admin/content/authors/{}", c.free)).await?;
    pictures(a, "editor@", editor).await?;
    search(a, "editor@", editor).await?;
    axe_clean(a, "the user picker with its list open").await?;
    a.click(&format!(".popover [role=option][data-value={editor:?}]")).await?;
    a.wait_until("the name in the field", &format!("{SHOWN} === {name:?}")).await?;
    a.click("[data-testid=save]").await?;
    let id = stored(t, c, editor).await?;
    a.goto(&format!("/admin/content/authors/{}", c.free)).await?;
    a.wait_until("the name after a reload", &format!("{SHOWN} === {name:?}")).await?;
    let page: String = a.eval("document.querySelector('main')?.innerText ?? ''").await?;
    if page.contains(&id) {
        return Err(format!("the author page shows the id {id}"));
    }
    Ok(format!("a person is found by part of the email and clicked, the field shows the name ({name}) and stores the id, also after a reload"))
}

/// With the keyboard alone: Enter on the field opens the list with the focus in its search box, typing narrows it, ArrowDown moves
/// to the second person and Enter chooses them; the focus goes back to the field, which shows the name, and the save stores the id.
/// `held` is the name of the person the author holds from `choose`: the list is opened only once the page shows it, so the item
/// read after the field is drawn does not draw the field again under an open list.
async fn keyboard(a: &Admin, t: &Target, c: &Cast, held: &str) -> Result<String, String> {
    a.goto(&format!("/admin/content/authors/{}", c.free)).await?;
    a.wait_until("the name of the person held", &format!("{SHOWN} === {held:?}")).await?;
    a.eval::<bool>("(() => { document.getElementById('field-user_id-input').focus(); return true; })()").await?;
    a.press("Enter").await?;
    a.wait_until("the focus in the search box", &format!("document.activeElement?.matches({SEARCH:?}) ?? false")).await?;
    a.insert_text("example.com").await?;
    // Each in brackets: `??` may not be mixed with `&&` unbracketed in the conditions below.
    let active = "(document.getElementById(document.activeElement?.getAttribute('aria-activedescendant') ?? '')?.dataset.value ?? '')";
    let nth = |n: usize| format!("(document.querySelectorAll('.popover [role=option]')[{n}]?.dataset.value ?? '')");
    // The list is open with every person before the typing, so two options alone do not say the typing was taken: ArrowDown is
    // pressed only once the search holds the text and the first person found is the active one (a run of 20 pressed it earlier).
    let typed = format!(
        "(document.querySelector({SEARCH:?})?.value ?? '') === 'example.com' && document.querySelectorAll('.popover [role=option]').length >= 2 && {active} !== '' && {active} === {}",
        nth(0)
    );
    if let Err(e) = a.wait_until("two people or more, the first one active", &typed).await {
        return Err(format!("{e}; the list: {}", the_list(a).await));
    }
    a.press("ArrowDown").await?;
    if let Err(e) = a.wait_until("ArrowDown on the second person", &format!("{active} !== '' && {active} === {}", nth(1))).await {
        return Err(format!("{e}; the list: {}", the_list(a).await));
    }
    let chosen: String = a.eval(active).await?;
    let name = name_of(&c.users, &chosen);
    a.press("Enter").await?;
    let back = format!("{SHOWN} === {name:?} && document.activeElement?.id === 'field-user_id-input'");
    a.wait_until("the name in the field and the focus back on it", &back).await?;
    a.click("[data-testid=save]").await?;
    stored(t, c, &chosen).await?;
    Ok(format!("with the keyboard alone (Enter, typing, ArrowDown, Enter) {name} is chosen, the focus is back on the field and the id is stored"))
}

/// The list of authors with its User column shown: the person of an author is shown by name, and no cell of the column holds an id.
/// `pick` puts the field back as it was before the step (hidden or not).
async fn listed(a: &Admin, t: &Target, c: &Cast, person: &str) -> Result<String, String> {
    let shown = Request::new("PATCH", "/fields/authors/user_id").token(c.token.as_deref()).body(json!({"meta": {"hidden": false}}));
    let r = t.call(shown).await;
    if r.status >= 400 {
        return Err(format!("the User column could not be shown: {}", r.text));
    }
    column(a, &name_of(&c.users, person)).await
}

/// The texts of the User column of the list of authors hold `name` and no id.
async fn column(a: &Admin, name: &str) -> Result<String, String> {
    a.goto("/admin/content/authors").await?;
    let cells = "(() => { const head = [...document.querySelectorAll('[role=columnheader]')].find(h => h.innerText.trim().startsWith('User')); \
        if (!head) return null; const i = [...head.parentElement.children].indexOf(head); \
        return [...document.querySelectorAll('[role=row]')].filter(r => !r.contains(head)).map(r => r.children[i]?.innerText.trim() ?? ''); })()";
    a.wait_until("the User column with a name", &format!("({cells} ?? []).includes({name:?})")).await?;
    let texts: Vec<String> = a.eval(&format!("{cells} ?? []")).await?;
    let id_like = |s: &String| s.len() == 36 && s.chars().filter(|c| *c == '-').count() == 4;
    if let Some(id) = texts.iter().find(|s| id_like(s)) {
        return Err(format!("the list of authors shows the id {id}"));
    }
    Ok(format!("the list of authors shows {name} in its User column, never an id"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `datatable::tests::ordered_means_every_neighbour_is_in_order`, a helper of another step; it cannot be
    // extended, because it reads cells of a table, and this reads a field and puts it back as it was before the step.
    #[test]
    fn the_field_is_put_back_as_it_was_and_gets_the_picker_only_for_the_step() {
        let answer = |hidden: bool, control: &str, format: &str| json!({"meta": {"hidden": hidden, "control": control, "format": format}});
        let linked = Original::of(&answer(false, "user", "user-name")).unwrap();
        assert_eq!(linked.for_the_step(), None, "a field that points at the users is left as it is");
        assert_eq!(linked.restore(), json!({"meta": {"hidden": false}}), "a visible field stays visible");
        let upgraded = Original::of(&answer(true, "text", "raw")).unwrap();
        assert_eq!(upgraded.for_the_step(), Some(json!({"meta": {"control": "user", "format": "user-name"}})));
        assert_eq!(upgraded.restore(), json!({"meta": {"hidden": true, "control": "text", "format": "raw"}}));
        assert!(Original::of(&json!({"meta": {"control": "user"}})).is_err(), "a field that says too little is not guessed");
    }
}

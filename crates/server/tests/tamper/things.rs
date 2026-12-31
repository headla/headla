//! The objects of `object_ids.table`: for each `<name>` the caller's own, another person's and one that does not exist. The notes and files
//! of a caller are theirs through the row policies of [`super::world`]; what belongs to an area is made by the makers of the access table.

use super::table::Reach;
use super::world::TEAM;
use crate::common::send;
use crate::common::uploads::{green_picture, upload, yellow_picture};
use crate::matrix::{account, things, Cell, PASSWORD};
use headla_testkit::ADMIN_PW;
use serde_json::{json, Value};

/// Whose object a `<name>` stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    Own,
    Other,
    Missing,
}

/// One `<name>` and its three objects.
#[derive(Debug, Clone)]
pub struct Thing {
    pub name: String,
    own: String,
    other: String,
}

impl Thing {
    pub fn of(&self, whose: Whose) -> String {
        match whose {
            Whose::Own => self.own.clone(),
            Whose::Other => self.other.clone(),
            Whose::Missing => missing(&self.name, &self.own),
        }
    }

    /// Is the ID one a caller can put another one in the place of? `<kept>`, the `<others>` of a list, a password and a new address are not.
    pub fn is_tampered(&self) -> bool {
        !matches!(
            self.name.as_str(),
            "kept" | "others" | "password" | "address" | "n"
        )
    }
}

/// An ID like `own` that names nothing: a number, a UUID or a name. It is another one for each `<name>`, so an answer shows which was asked.
fn missing(name: &str, own: &str) -> String {
    let tag: u32 = name.bytes().map(u32::from).sum();
    if own.parse::<i64>().is_ok() {
        return format!("98765{tag:04}");
    }
    match own.len() == 36 && own.matches('-').count() == 4 {
        true => format!("00000000-0000-4000-8000-{tag:012}"),
        false => format!("no_{}", name.replace('-', "_")),
    }
}

/// Who makes the request: the person of `cell`, or the API token of their role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    Person,
    Token,
}

/// The things `names` name, for `sender`. `own` and `other` hold what was made for the caller and for the other person.
pub async fn make<'a>(
    names: &[String],
    (reach, sender): (Reach, Sender),
    (own, other): (&mut Cell<'a>, &mut Cell<'a>),
) -> Vec<Thing> {
    let mut out = vec![];
    for name in names {
        if name == "kept" {
            let id = note(own, (sender, Whose::Own)).await;
            for cell in [&mut *own, &mut *other] {
                cell.made.insert(name.clone(), id.clone());
            }
            let (name, own, other) = (name.clone(), id.clone(), id);
            out.push(Thing { name, own, other });
            continue;
        }
        let mut values = vec![];
        for (cell, whose) in [(&mut *own, Whose::Own), (&mut *other, Whose::Other)] {
            let value = match fixed(cell, (name, whose)) {
                Some(value) => value,
                // The one who confirms with a password there is the administrator.
                None if name == "password" && reach == Reach::Area => ADMIN_PW.into(),
                None if name == "password" => PASSWORD.into(),
                None if reach == Reach::Area => of_the_area(cell, name).await,
                None => of_a_person(cell, name, (sender, whose)).await,
            };
            cell.made.insert(name.clone(), value.clone());
            values.push(value);
        }
        let other = values.pop().unwrap_or_default();
        let own = values.pop().unwrap_or_default();
        let name = name.clone();
        out.push(Thing { name, own, other });
    }
    out
}

/// What is there already, or is no object.
fn fixed(cell: &Cell<'_>, (name, whose): (&str, Whose)) -> Option<String> {
    let pick = |own: &str, other: &str| match whose {
        Whose::Own => own.to_string(),
        _ => other.to_string(),
    };
    Some(match name {
        "notes" => pick("notes", "vault"),
        "field" => pick("title", "secret"),
        "column" => pick("first", "second"),
        "provider" => pick("google", "github"),
        // The note of the other person has two versions, the caller's one.
        "version" => pick("1", "2"),
        "related" => pick("notes", "vault"),
        "page" => pick("site_settings", "vault_page"),
        "me" => cell.made["person-id"].clone(),
        "address" => format!("tampered-{}@example.com", cell.n),
        "n" => cell.n.to_string(),
        _ => return None,
    })
}

/// An object of an area, made by the administrator.
async fn of_the_area(cell: &mut Cell<'_>, name: &str) -> String {
    match name {
        "base" => return base(cell).await,
        "others" => return others(cell).await,
        _ => {}
    }
    let made = match name {
        "indexed" => "collection",
        "signed-in" => "person",
        "delivered" => "webhook",
        other => other,
    };
    let value = things::make(cell, made).await;
    let value = value.unwrap_or_else(|| panic!("the table names <{name}>, which nothing makes"));
    cell.made.insert(made.into(), value.clone());
    match name {
        "indexed" => drop(things::make(cell, "index").await),
        "signed-in" => {
            let session = things::make(cell, "session").await;
            cell.made
                .extend(session.map(|id| ("session".to_string(), id)));
        }
        "delivered" => {
            let sql = "INSERT INTO headla_webhook_deliveries (id, webhook_id, delivery, event, attempt, status)
                 VALUES ($2, $1, $2, 'items.create', 1, 'delivered')";
            cell.kit.run(sql, &value, &format!("mine-{}", cell.n)).await;
        }
        _ => {}
    }
    value
}

/// A second role, for a role that is based on it.
async fn base(cell: &Cell<'_>) -> String {
    let body = json!({"name": format!("Base {}", cell.n)});
    cell.kit.made("/roles", body).await
}

/// Every collection but the `<collection>` of the line, as the order of the collections names them.
async fn others(cell: &mut Cell<'_>) -> String {
    let order = things::make(cell, "order").await.unwrap_or_default();
    let mut places: Vec<Value> = serde_json::from_str(&order).unwrap();
    places.retain(|p| p["collection"] != cell.made["collection"].as_str());
    let places: Vec<String> = places.iter().map(Value::to_string).collect();
    places.join(", ")
}

/// A note, a file or a part of the account of the caller or of the other person.
async fn of_a_person(cell: &mut Cell<'_>, name: &str, who: (Sender, Whose)) -> String {
    match name {
        "note" => note(cell, who).await,
        // Both are linked to the note the caller keeps, or only the caller's own.
        "reply" | "elsewhere" => {
            let id = note(cell, who).await;
            let own = name == "reply" || who.1 == Whose::Own;
            let about = if own { &cell.made["kept"] } else { &id };
            let link = json!({ "about": about });
            as_admin(cell, "PATCH", &format!("/items/notes/{id}"), link).await;
            id
        }
        "drafted" => {
            let id = note(cell, who).await;
            let later = json!({"title": "Mine later"});
            as_admin(cell, "PATCH", &format!("/items/notes/{id}/draft"), later).await;
            id
        }
        "draft-version" => things::draft_version(cell).await,
        "scheduled" => {
            let id = note(cell, who).await;
            schedule(cell, &id).await;
            id
        }
        "schedule" => schedule(cell, &cell.made["note"]).await,
        "file" => file(cell, who).await,
        "drafted-file" => {
            let id = file(cell, who).await;
            let later = json!({"title": "ours"});
            as_admin(cell, "PATCH", &format!("/files/{id}/draft"), later).await;
            id
        }
        "scheduled-file" => {
            let id = file(cell, who).await;
            later(cell, &format!("/files/{id}/schedules"), "ours").await;
            id
        }
        "file-schedule" => {
            let at = format!("/files/{}/schedules", cell.made["file"]);
            later(cell, &at, "ours").await
        }
        "session" => cell.made["session-id"].clone(),
        _ => {
            let value = account::make(cell, name).await;
            value.unwrap_or_else(|| panic!("the table names <{name}>, which nothing makes"))
        }
    }
}

async fn as_admin(cell: &Cell<'_>, method: &str, uri: &str, body: Value) {
    let done = send(&cell.kit.s, method, uri, Some(&cell.kit.admin), body).await;
    assert_eq!(done.status, 200, "{method} {uri}: {}", done.body);
}

/// A note of the person: they are its owner. A note of the token: its team is the one of the role. The other person's was changed once.
async fn note(cell: &Cell<'_>, (sender, whose): (Sender, Whose)) -> String {
    let body = match (whose, sender) {
        (Whose::Own, Sender::Person) => {
            json!({"title": "Mine", "team": "none", "owner": cell.made["person-id"]})
        }
        (Whose::Own, Sender::Token) => json!({"title": "Mine", "team": TEAM}),
        _ => json!({"title": "Theirs", "team": "theirs", "owner": cell.made["person-id"]}),
    };
    let id = cell.kit.made("/items/notes", body).await;
    if whose == Whose::Other {
        let again = json!({"title": "Theirs again"});
        as_admin(cell, "PATCH", &format!("/items/notes/{id}"), again).await;
    }
    id
}

async fn schedule(cell: &Cell<'_>, id: &str) -> String {
    later(cell, &format!("/items/notes/{id}/schedules"), "Mine later").await
}

/// A change to `title`, set for later at the address `at`.
async fn later(cell: &Cell<'_>, at: &str, title: &str) -> String {
    let change =
        json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"title": title}});
    cell.kit.made(at, change).await
}

/// A file of the person: they uploaded it. A file of the token: its title is the team of the role.
async fn file(cell: &Cell<'_>, who: (Sender, Whose)) -> String {
    let s = &cell.kit.s;
    let sent = match who {
        (Sender::Person, Whose::Own) => {
            upload(s, &cell.me.access, "mine.png", &green_picture()).await
        }
        (Sender::Token, Whose::Own) => {
            let name = format!("{TEAM}.png");
            upload(s, &cell.kit.admin, &name, &green_picture()).await
        }
        _ => upload(s, &cell.me.access, "theirs.png", &yellow_picture()).await,
    };
    assert_eq!(sent.status, 200, "{}", sent.json());
    let id = sent.json()["data"]["id"].to_string();
    if who.1 == Whose::Other {
        let again = json!({"title": "theirs again"});
        as_admin(cell, "PATCH", &format!("/files/{id}"), again).await;
    }
    id
}

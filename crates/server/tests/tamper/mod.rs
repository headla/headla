//! ID tampering on every route that takes the ID of an object (issue #1376). Each line of `object_ids.table` is sent with the ID of another
//! person's object and with one that does not exist, and the two answers have to be equal ([`judge`]); then with the caller's own, which has
//! to work. The objects are made fresh for each line in [`things`], what they stand on in [`world`].

pub mod judge;
pub mod table;
pub mod things;
pub mod world;

use crate::common::uploads::{green_picture, raw, with_memory_store};
use crate::matrix::{callers, Cell, Kit, PASSWORD};
use headla_services::files::storage::Memory;
use headla_testkit::http::request;
use headla_testkit::Env;
use judge::{
    not_reached, not_refused_alike, quotes_the_database, seen, told_apart, unexpected,
    without_what_is_new, Fault, Seen,
};
use std::collections::BTreeMap;
use table::{Line, Reach};
use things::{Sender, Thing, Whose};
use world::{fingerprint, World, TEAM};

/// A line on its way: what its names stand for, and who sends it.
struct Trial<'a> {
    kit: &'a Kit<'a>,
    /// The bytes of the files.
    store: &'a Memory,
    line: &'a Line,
    things: Vec<Thing>,
    credential: String,
}

impl Trial<'_> {
    /// The address, the body and the values asked for, with the object `whose` in the place of each name `varied` picks and the caller's own
    /// in every other.
    fn filled(&self, whose: Whose, varied: &[&str]) -> (String, String, Vec<(String, String)>) {
        let value = |t: &Thing| match varied.contains(&t.name.as_str()) {
            true => t.of(whose),
            false => t.of(Whose::Own),
        };
        let asked: Vec<_> = (self.things.iter())
            .map(|t| (t.name.clone(), value(t)))
            .collect();
        let fill = |text: &str| {
            let put = |text: String, (name, value): &(String, String)| {
                text.replace(&format!("<{name}>"), value)
            };
            asked.iter().fold(text.to_string(), put)
        };
        (fill(&self.line.uri), fill(&self.line.body), asked)
    }

    async fn ask(&self, whose: Whose, varied: &[&str]) -> Seen {
        let (uri, body, asked) = self.filled(whose, varied);
        let method = self.line.route.split(' ').next().unwrap_or_default();
        let sent = request(method, &uri, Some(&self.credential), &body);
        let mut answer = raw(&self.kit.s, sent).await;
        if self.line.saves() {
            answer.bytes = without_what_is_new(&answer.bytes);
        }
        seen((answer.status, &answer.headers, &answer.bytes), &asked)
    }

    /// The names one at a time, and all together.
    fn varied(&self) -> Vec<Vec<&str>> {
        let tampered = self.things.iter().filter(|t| t.is_tampered());
        let names: Vec<&str> = tampered.map(|t| t.name.as_str()).collect();
        let mut out: Vec<Vec<&str>> = names.iter().map(|n| vec![*n]).collect();
        if names.len() > 1 {
            out.push(names);
        }
        out
    }

    /// Another person's object answers like a missing one, and nothing changed.
    async fn tampered(&self, refused: bool) -> Vec<Fault> {
        let mut out = vec![];
        let before = fingerprint(self.kit.env, self.store).await;
        for names in self.varied() {
            let other = self.ask(Whose::Other, &names).await;
            let missing = self.ask(Whose::Missing, &names).await;
            let mut found = vec![told_apart(&other, &missing)];
            if refused {
                let own = self.ask(Whose::Own, &names).await;
                found = [&own, &other]
                    .map(|seen| not_refused_alike(seen, &missing))
                    .to_vec();
            }
            found.extend([&other, &missing].map(quotes_the_database));
            let found = found.into_iter().flatten();
            out.extend(found.map(|fault| Fault {
                said: format!("{names:?}: {}", fault.said),
                ..fault
            }));
        }
        let after = fingerprint(self.kit.env, self.store).await;
        let changed = before.iter().zip(&after).filter(|(b, a)| b != a);
        out.extend(changed.map(|((table, _), _)| Fault::changed(table)));
        out
    }

    /// The caller's own object works, or the administrator's request where the caller holds no right; a read shows one of `marks`, what was
    /// made for the caller.
    async fn control(&mut self, refused: bool, mut marks: Vec<String>) -> Option<String> {
        if refused && self.line.reach == Reach::Person {
            return None;
        }
        if refused {
            self.credential = self.kit.admin.clone();
        }
        let (uri, body, _) = self.filled(Whose::Own, &[]);
        let method = self.line.route.split(' ').next().unwrap_or_default();
        let sent = request(method, &uri, Some(&self.credential), &body);
        let answer = raw(&self.kit.s, sent).await;
        if uri.starts_with("/assets/") {
            let own = answer.status == 200 && answer.bytes == green_picture();
            return (!own).then(|| format!("the positive control failed: {}", answer.status));
        }
        // The name of the collection is no sign of the item.
        let of_items = uri.starts_with("/items/") || uri.starts_with("/export/");
        marks.retain(|m| m != "notes" || !of_items);
        marks.extend(["Mine", "mine-", TEAM].map(String::from));
        match not_reached(method, (answer.status, &answer.bytes), &marks) {
            None => self.still_linked().await,
            failed => failed,
        }
    }

    /// A list that lets go of an item answers 200 for one it does not hold too, so the caller's own is looked at.
    async fn still_linked(&self) -> Option<String> {
        let mut things = self.things.iter();
        let own = things.find(|t| matches!(t.name.as_str(), "reply" | "elsewhere"))?;
        let sql = "SELECT coalesce(about::text, 'nothing') FROM notes WHERE id::text = $1";
        let about = self.kit.read(sql, &own.of(Whose::Own)).await;
        (about != "nothing")
            .then(|| format!("the positive control failed: still linked to {about}"))
    }
}

fn cell<'a>(kit: &'a Kit<'a>, n: usize, person: &str) -> Cell<'a> {
    Cell {
        kit,
        n,
        me: callers::Account::default(),
        made: BTreeMap::from([("person-id".to_string(), person.to_string())]),
        cookie: String::new(),
    }
}

/// The caller, a new person of the role, and the other person. `n` is a number no other line has.
async fn people<'a>(kit: &'a Kit<'a>, world: &World, n: usize) -> (Cell<'a>, Cell<'a>) {
    let email = format!("keeper-{n}@example.com");
    let person = kit.person(&email, Some(&world.role)).await;
    let mut own = cell(kit, 2 * n, &person);
    let mut other = cell(kit, 2 * n + 1, &world.stranger.0);
    own.me = callers::signed(kit, &email, PASSWORD).await;
    other.me = world.stranger.1.clone();
    for cell in [&mut own, &mut other] {
        let sql = "SELECT max(id) FROM headla_sessions WHERE user_id = $1";
        let session = kit.read(sql, &cell.made["person-id"]).await;
        cell.made.insert("session-id".into(), session);
    }
    (own, other)
}

/// What is wrong with the answers to `line`, sent by `sender`: every fault but those the line expects, and an expected one that is gone.
async fn faults(
    (kit, store): (&Kit<'_>, &Memory),
    world: &World,
    (line, n): (&Line, usize),
    sender: Sender,
) -> Vec<String> {
    let (mut own, mut other) = people(kit, world, n).await;
    let names = table::names(&format!("{} {}", line.uri, line.body));
    let who = (line.reach, sender);
    let mut trial = Trial {
        kit,
        store,
        line,
        things: things::make(&names, who, (&mut own, &mut other)).await,
        credential: match sender {
            Sender::Person => own.me.access.clone(),
            Sender::Token => world.token.clone(),
        },
    };
    let refused = match line.reach {
        Reach::Own => false,
        Reach::Person => sender == Sender::Token,
        Reach::Area => true,
    };
    let mut out = unexpected(&trial.tampered(refused).await, &line.expected);
    if !line.expected.is_empty() {
        // What was saved may have used the caller's own object up.
        trial.things = things::make(&names, who, (&mut own, &mut other)).await;
    }
    let made = own.made.values().filter(|m| m.len() > 3);
    let marks = made.cloned().collect();
    out.extend(trial.control(refused, marks).await);
    out
}

/// Every line, sent by `sender`: what is wrong, by route.
pub async fn all_faults(env: &Env, lines: &[Line], sender: Sender) -> Vec<String> {
    let mut kit = Kit::new(env).await;
    let world = World::new(&kit).await;
    let mut out = vec![];
    for (n, line) in lines.iter().enumerate() {
        // New services count the attempts from the start, so no request is refused for the ones before it.
        let (services, store) = with_memory_store(env);
        kit.s = services;
        kit.rig.s = kit.s.clone();
        let found = faults((&kit, &store), &world, (line, n), sender).await;
        let at = format!("{} {} {}", line.route, line.uri, line.body);
        out.extend(found.iter().map(|f| format!("{at}: {f}")));
    }
    out
}

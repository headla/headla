//! The parts of the API, a page for each, and the page of one part.

use super::route::{section, Route};
use super::{shapes, BLESS};
use serde_json::Value;

/// One part of the API: the routes whose tag it holds.
#[derive(Debug)]
pub struct Part {
    /// The name of its page (`api-<id>.md`) and of its examples (`<id>.json`).
    pub id: &'static str,
    pub title: &'static str,
    /// What its page is about, with links to the pages written by hand.
    pub about: &'static str,
    pub tags: &'static [&'static str],
}

/// Every part, in the order the index lists them.
pub const PARTS: [Part; 7] = [
    Part {
        id: "auth",
        title: "Signing in",
        about: "Sessions, passwords, two-factor sign-in, sign-in providers, API tokens and the first-run setup. The rules behind them are in [auth-security.md](../auth-security.md) and [sign-in-providers.md](../sign-in-providers.md).",
        tags: &["auth", "tokens", "setup"],
    },
    Part {
        id: "items",
        title: "Items",
        about: "The items of your collections: reading, writing, drafts, versions, schedules, export and search. What `fields`, `filter`, `sort`, `aggregate` and the paging parameters take is in [queries.md](../queries.md). The `id` of an item is a whole number or a text, as the ID type of its collection says.",
        tags: &["items", "search"],
    },
    Part {
        id: "files",
        title: "Files",
        about: "Uploading, describing, downloading and resizing files. More is in [files.md](../files.md); the query parameters of the list are in [queries.md](../queries.md).",
        tags: &["files"],
    },
    Part {
        id: "model",
        title: "Data model",
        about: "Collections, fields, relations and indexes. What they mean is in [data-model.md](../data-model.md); the controls and formats of a field are in [controls.md](controls.md) and [formats.md](formats.md).",
        tags: &["schema"],
    },
    Part {
        id: "people",
        title: "People",
        about: "The people of the project, their invites, preferences and sessions.",
        tags: &["users"],
    },
    Part {
        id: "access",
        title: "Access",
        about: "Roles, access policies, grants (`/permissions`) and row policies (`/policies`): who may do what.",
        tags: &["roles"],
    },
    Part {
        id: "settings",
        title: "Settings and operation",
        about: "The settings of the project, [webhooks](../webhooks.md), [background jobs](../jobs.md), the activity log and the state of the server.",
        tags: &["settings", "webhooks", "jobs", "activity", "server"],
    },
];

impl Part {
    /// The file name of its page.
    pub fn file(&self) -> String {
        format!("api-{}.md", self.id)
    }

    /// Is the route one of this part?
    pub(super) fn holds(&self, route: &Route) -> bool {
        let tags = route.op["tags"].as_array().into_iter().flatten();
        tags.filter_map(Value::as_str)
            .any(|t| self.tags.contains(&t))
    }
}

/// The page of one part: its routes, then the shapes they use.
pub(super) fn page(doc: &Value, part: &Part, all: &[Route], examples: &Value) -> String {
    let own: Vec<&Route> = all.iter().filter(|r| part.holds(r)).collect();
    let mut out = format!(
        "# API: {}\n\nGenerated from the OpenAPI document (`crates/api/tests/openapi.golden.json`) and the examples in `crates/arch/api-examples/{}.json`: do not edit by hand.\nRun `{BLESS}` after changing either.\n\n{} The token, the errors and every other part are in [api.md](api.md).\n\n",
        part.title, part.id, part.about
    );
    out.push_str("## Routes\n\n");
    for route in &own {
        out.push_str(&section(doc, route, &examples[&route.key()]));
    }
    let shapes = shapes::sections(doc, own.iter().map(|r| r.op));
    if !shapes.is_empty() {
        out.push_str(&format!("## Shapes\n\n{shapes}"));
    }
    out
}

//! Whole rows as JSON (issue #1855): PostgreSQL's `to_jsonb(row)` writes a decimal as a JSON number, and a JSON number is read as a binary
//! one, which loses digits. So a whole row of an item is read through `ItemRows` (`crates/db/src/repositories/items/select.rs`) only, which
//! reads the decimals as text. Every other statement that turns a name into JSON is known here, with what the name stands for.

/// The one place that reads whole rows of items.
const ITEM_ROWS: &str = "crates/db/src/repositories/items/select.rs";

/// Where the statements of the server are (the API holds none, see `layers.rs`; the self-test and the tests keep no item).
const SQL: [&str; 4] = [
    "crates/db/src/",
    "crates/jobs/src/",
    "crates/services/src/",
    "migrations/",
];

/// The names a file may turn into JSON, which are no row of an item: the row of a table of Headla, or one column.
const KNOWN: [(&str, &[&str], &str); 5] = [
    (
        "crates/db/src/repositories/automations/mod.rs",
        &["collections", "events"],
        "columns of the webhooks",
    ),
    (
        "crates/db/src/repositories/items/revisions.rs",
        &["item", "item_key"],
        "the key columns of versions, drafts and schedules",
    ),
    (
        "crates/db/src/repositories/model/snapshot.rs",
        &["c", "x", "r", "g", "p", "ur", "rp"],
        "rows of the tables of the data model and the access rules",
    ),
    (
        "crates/db/src/repositories/users/link.rs",
        &["NEW"],
        "a trigger that takes the text of one key out of it",
    ),
    (
        "crates/db/src/repositories/users/user.rs",
        &["u"],
        "rows of the people, a table no project adds a field to",
    ),
];

/// The functions of PostgreSQL that make JSON of a row.
const CALLS: [&str; 5] = [
    "to_jsonb(",
    "to_json(",
    "row_to_json(",
    "jsonb_agg(",
    "json_agg(",
];

fn in_a_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The name that an argument starting with `text` is as a whole: `t0` of `t0)`, `t0.*)` and `DISTINCT t0 ORDER BY …)`.
fn whole_name(text: &str) -> Option<&str> {
    let bare = |s: &str| s.trim_start().starts_with([')', ',']);
    let quote = ['\\', '"'];
    let text = text.trim_start();
    let text = text.strip_prefix("DISTINCT ").unwrap_or(text);
    let text = text.trim_start().trim_start_matches(quote);
    let end = text.find(|c| !in_a_name(c))?;
    let (name, rest) = text.split_at(end);
    let rest = rest.trim_start_matches(quote);
    let rest = rest.strip_prefix(".*").unwrap_or(rest);
    let whole = bare(rest) || rest.trim_start().starts_with("ORDER BY");
    (whole && !name.is_empty()).then_some(name)
}

/// The names that `line` turns into JSON as a whole. A call around another expression (`to_jsonb(count(*))`) gives no whole row.
fn names(line: &str) -> Vec<&str> {
    let calls = CALLS.iter().flat_map(|call| {
        let found = line.match_indices(call);
        found.filter_map(|(at, call)| {
            let own = !line[..at].ends_with(in_a_name);
            own.then(|| whole_name(&line[at + call.len()..])).flatten()
        })
    });
    calls.collect()
}

/// `path:line: name` of every whole row that the sources of the server and the migrations turn into JSON outside [`ItemRows`](ITEM_ROWS)
/// and the known names. Comments are passed over.
pub fn whole_rows_as_json(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        if !SQL.iter().any(|dir| path.starts_with(dir)) || path == ITEM_ROWS {
            continue;
        }
        let known = KNOWN.iter().find(|(file, _, _)| file == path);
        let known = known.map_or(&[][..], |(_, names, _)| names);
        for (i, line) in text.lines().enumerate() {
            let start = line.trim_start();
            if start.starts_with("//") || start.starts_with("--") {
                continue;
            }
            let new = names(line).into_iter();
            let new = new.filter(|n| !known.contains(n));
            found.extend(new.map(|n| format!("{path}:{}: {n}", i + 1)));
        }
    }
    found
}

/// The known names that no source uses any more, so the list holds nothing that is gone.
pub fn unused_names(sources: &[(String, String)]) -> Vec<String> {
    let mut gone = vec![];
    for (file, names, _) in KNOWN {
        let text = sources.iter().find(|(path, _)| path == file);
        let text = text.map_or("", |(_, text)| text);
        let missing = names
            .iter()
            .filter(|n| !text.contains(&format!("to_jsonb({n})")));
        gone.extend(missing.map(|n| format!("{file}: {n}")));
    }
    gone
}

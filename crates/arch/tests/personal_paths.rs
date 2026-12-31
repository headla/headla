//! No personal machine path in the tree (issues #378, #444). A path that names one person's home folder is written into the code only
//! by mistake: it breaks on every other machine and shows whose machine it was. The home folders are the macOS and Windows folder
//! named Users (in any case: both systems ignore case, and a Windows path may start with a drive such as `C:`), the Linux folder named
//! home, and the root user's own folder. The rule reads every tracked file. The folder names are written only here, and this file is
//! left out of the scan, so the planted examples below do not fail the real tree.

use headla_arch::source_scan;

/// The shared folders that sit beside the home folders and belong to no one person (Windows `Public` and `Default`, macOS `Shared`).
const SHARED: [&str; 3] = ["public", "default", "shared"];
/// `/users/<id>` is also Headla's own API path. The fixed words the API puts right after it are no user names, and neither is an id
/// (it holds a digit): `me/abilities` and `u1` after the folder are API paths, `alice/projects` after it is a home.
const API_WORDS: [&str; 3] = ["me", "new", "invite"];
/// The folders every macOS home holds. An all-lowercase `users` path whose name holds a digit still counts when it goes on into one
/// of these folders or a hidden one, so a name `alice2` followed by `Desktop` is found too.
const HOME_ENTRIES: [&str; 9] = [
    "applications",
    "desktop",
    "documents",
    "downloads",
    "library",
    "movies",
    "music",
    "pictures",
    "public",
];
/// The characters that end a path written in a line (`?` starts the query of an address).
const PATH_ENDS: &str = "\"'`<>()[]{},;?";

/// Is `c` a character a user name may begin with (a letter, a digit or `_`)? `<name>` in a placeholder is not one.
fn starts_a_name(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Can byte `b` be part of a path segment? A non-ASCII byte is part of a longer character, so it can.
fn in_segment(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_-.%".contains(&b) || !b.is_ascii()
}

/// Does a path begin at byte `at` of `line`: a `/` or `\` that does not go on from a word, so `/api/users/me` holds none at `users`.
fn path_begins(line: &[u8], at: usize) -> bool {
    let sep = |b: u8| b == b'/' || b == b'\\';
    sep(line[at]) && (at == 0 || !(sep(line[at - 1]) || in_segment(line[at - 1])))
}

/// Does a Windows drive (`C:`) stand right before byte `at`?
fn after_a_drive(line: &[u8], at: usize) -> bool {
    at >= 2
        && line[at - 1] == b':'
        && line[at - 2].is_ascii_alphabetic()
        && (at == 2 || !in_segment(line[at - 3]))
}

/// Does the path that begins at byte `at` of `line` lead into one person's home folder?
fn personal_at(line: &str, at: usize) -> bool {
    let end = line[at..]
        .find(|c: char| c.is_whitespace() || PATH_ENDS.contains(c))
        .map_or(line.len(), |n| at + n);
    let mut parts = line[at..end].split(['/', '\\']).filter(|p| !p.is_empty());
    let (Some(folder), Some(name)) = (parts.next(), parts.next()) else {
        return false;
    };
    let first = name.chars().next();
    let person = starts_a_name(first) && !SHARED.contains(&name.to_lowercase().as_str());
    let entry = |p: &str| p.starts_with('.') || HOME_ENTRIES.contains(&p.to_lowercase().as_str());
    // The name up to its first mark (`me.id`, `me:` are the API word `me`). An empty part (`/users//sessions`) is a URL, not a home.
    let word = name
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
        .next();
    let not_api = !name.contains(|c: char| c.is_ascii_digit())
        && !word.is_some_and(|w| API_WORDS.contains(&w))
        && !line[at..end].contains("//");
    match folder.to_ascii_lowercase().as_str() {
        "home" => person,
        "root" => person || first == Some('.'),
        "users" if folder != "users" || after_a_drive(line.as_bytes(), at) => person,
        "users" => person && (not_api || parts.next().is_some_and(entry)),
        _ => false,
    }
}

/// The lines of one file that carry a personal path: `path:line: the line`, the line cut to 120 characters.
fn personal_paths(path: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            (0..line.len()).any(|at| path_begins(line.as_bytes(), at) && personal_at(line, at))
        })
        .map(|(n, line)| {
            format!(
                "{path}:{}: {}",
                n + 1,
                line.chars().take(120).collect::<String>()
            )
        })
        .collect()
}

#[test]
fn no_tracked_file_has_a_personal_path() {
    let own = ["crates/arch/tests/personal_paths.rs"];
    let mut found = vec![];
    for (path, text) in source_scan::tracked() {
        if !own.contains(&path.as_str()) {
            found.extend(personal_paths(&path, &text));
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

/// One planted example: every `@` in `template` becomes `folder`, so no line of this file spells a home folder followed by a name.
fn planted(template: &str, folder: &str) -> String {
    template.replace('@', folder)
}

#[test]
fn a_planted_personal_path_is_found_and_a_placeholder_is_not() {
    let mac = planted("let p = \"/@/alice/Library\";\n", "Users");
    assert_eq!(
        personal_paths("crates/x/src/a.rs", &mac),
        vec![format!("crates/x/src/a.rs:1: {}", mac.trim_end())]
    );
    let linux = planted("cfg /@/alice/.cache\n", "home");
    assert_eq!(personal_paths("docs/b.md", &linux).len(), 1);
    for fine in [
        planted("path: /@/<name>/Library\n", "Users"),
        planted("the folder /@/ alone\n", "home"),
        "https://example.com/documents/a\n".to_string(),
    ] {
        assert_eq!(
            personal_paths("docs/c.md", &fine),
            Vec::<String>::new(),
            "{fine}"
        );
    }
}

// Issue #444: one test per review point. The closest test is `a_planted_personal_path_is_found_and_a_placeholder_is_not`; this one
// stays apart so the Windows, root and any-case forms (and the API paths that look like them) are one readable table of their own.
#[test]
fn windows_root_and_any_case_home_paths_are_found_and_api_paths_are_not() {
    for (template, folder) in [
        (r"C:\@\alice\Desktop", "Users"),
        (r#"let p = "C:\\@\\alice\\AppData";"#, "Users"),
        ("C:/@/alice/AppData", "Users"),
        (r"d:\@\alice\notes.txt", "users"),
        ("/@/.cargo/bin", "root"),
        ("/@/alice", "root"),
        ("/@/alice/Library/Caches", "users"),
        ("cd /@/alice/.config", "users"),
        ("/@/alice", "USERS"),
        ("~ is /@/alice", "uSeRs"),
        ("/@/alice/projects/notes.txt", "users"),
        ("cd /@/alice", "users"),
        ("/@/alice2/Desktop", "users"),
        ("/@/bob/Downloads", "Users"),
    ] {
        let found = planted(template, folder);
        assert_eq!(personal_paths("a.rs", &found).len(), 1, "{found}");
    }
    for (template, folder) in [
        ("PATCH /@/me/preferences", "users"),
        ("GET /@/me/abilities and /@/u1", "users"),
        ("POST /@/invite, /@/new, /@/u-1 and /@/7/sessions", "users"),
        ("PATCH /@/me.id: is missing", "users"),
        ("DELETE /@/me: no route", "users"),
        ("GET /@/me?fields=id and /@//sessions", "users"),
        ("/@/{id}/2fa", "users"),
        ("https://example.com/@/alice/Library", "users"),
        ("/api/@/alice", "Users"),
        (r"C:\@\Public\cat.png", "Users"),
        ("/@/Shared/x", "Users"),
        ("/@/ alone", "root"),
        ("src/@/mod.rs", "root"),
    ] {
        let fine = planted(template, folder);
        assert_eq!(
            personal_paths("a.rs", &fine),
            Vec::<String>::new(),
            "{fine}"
        );
    }
}

//! Every key purpose, every cryptographic library and every `md5` call of the code has its row in `docs/security/cryptography.md`
//! (issue #1507), over the real tree and on planted text. Closest existing test: `every_table_of_the_schema_is_classified` in
//! `crates/core/tests/security_docs.rs`, which looks for the table names of one file in a page; this rule follows constants through the
//! sources and reads `Cargo.lock`, so it needs the readers of this crate, and planted files that show it fail.

use headla_arch::cryptography::{problems, PAGE};
use headla_arch::source_scan::{files, root, rust_sources};

/// The Rust sources, the migrations, `Cargo.lock` and the page.
fn tree() -> Vec<(String, String)> {
    let mut all = rust_sources();
    all.extend(files("migrations", &["sql"]));
    for path in ["Cargo.lock", PAGE] {
        let text = std::fs::read_to_string(root().join(path)).unwrap_or_default();
        all.push((path.to_string(), text));
    }
    all
}

#[test]
fn the_page_has_every_key_purpose_every_library_and_every_md5_call() {
    assert_eq!(problems(&tree()), Vec::<String>::new());
}

/// Without the page the rule names what it read, so it does not pass by reading nothing.
#[test]
fn the_rule_reads_the_purposes_the_libraries_and_the_md5_calls_of_today() {
    let mut tree = tree();
    tree.retain(|(path, _)| path != PAGE);
    let found = problems(&tree);
    for purpose in [
        "access-token",
        "key-id",
        "mail-jobs",
        "provider-secret",
        "smtp-password",
        "totp-secret",
        "webhook-secret",
    ] {
        let line = format!("{PAGE}: no row for the purpose {purpose}");
        assert!(found.contains(&line), "{purpose}: {found:#?}");
    }
    for library in [
        "aes-gcm", "argon2", "hkdf", "rustls", "sha1", "sqlx", "uuid",
    ] {
        let line = format!("{PAGE}: no row for the library {library}");
        assert!(found.contains(&line), "{library}: {found:#?}");
    }
    for path in [
        "migrations/0001_initial.sql",
        "crates/db/src/rls/db_roles.rs",
    ] {
        assert!(found.iter().any(|f| f.starts_with(path)), "{found:#?}");
    }
}

/// A small tree on which the page and the code agree.
const GOOD: [(&str, &str); 7] = [
    (
        PAGE,
        "### Keys made from the server secret\n\n| Purpose | Protects |\n|---|---|\n| `one` | a |\n| `two` | b |\n| `three` | c |\n\n\
         ### Algorithms by library\n\n| Library | Where |\n|---|---|\n| `sha2`, `tls-front` | d |\n| `random` | e |\n\n\
         ### Libraries without cryptography\n\n| Library | For |\n|---|---|\n| `plain` | f |\n\n\
         ### MD5 in the database\n\n| File | Calls | Why |\n|---|---|---|\n| `migrations/1.sql` | 2 | names |\n| `crates/db/src/a.rs` | 1 | names |\n\n\
         ### Later\n\n| `four` | 1 | not read |\n",
    ),
    (
        "Cargo.lock",
        "[[package]]\nname = \"headla-a\"\nversion = \"0.1.0\"\ndependencies = [\n \"headla-b\",\n \"plain\",\n \"random\",\n \"sha2 0.10.9\",\n \"tls-front\",\n]\n\n\
         [[package]]\nname = \"headla-b\"\nversion = \"0.1.0\"\ndependencies = [\n \"sha2 0.10.9\",\n]\n\n\
         [[package]]\nname = \"plain\"\nversion = \"1.0.0\"\nsource = \"registry\"\ndependencies = [\n \"far\",\n]\n\n\
         [[package]]\nname = \"far\"\nversion = \"1.0.0\"\nsource = \"registry\"\ndependencies = [\n \"tls-front\",\n]\n\n\
         [[package]]\nname = \"random\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n\
         [[package]]\nname = \"sha2\"\nversion = \"0.10.9\"\nsource = \"registry\"\ndependencies = [\n \"digest\",\n]\n\n\
         [[package]]\nname = \"sha2\"\nversion = \"0.11.0\"\nsource = \"registry\"\n\n\
         [[package]]\nname = \"tls-front\"\nversion = \"1.0.0\"\nsource = \"registry\"\ndependencies = [\n \"tls-core\",\n]\n\n\
         [[package]]\nname = \"tls-core\"\nversion = \"1.0.0\"\nsource = \"registry\"\ndependencies = [\n \"rustls\",\n]\n",
    ),
    (
        "crates/a/src/lib.rs",
        "// derive_key(s, \"comment\") md5(x)\npub const NAMED: &str = b::PURPOSE;\nfn f() {\n    derive_key(k.secret(), \"one\");\n    \
         SecretBox::with_keys(\n        &Keyring::new(a, &[b]),\n        b::NAMED,\n    );\n}\n\
         #[cfg(test)]\nmod tests {\n    fn t() { derive_key(s, \"tested\"); }\n}\n",
    ),
    (
        "crates/a/src/b.rs",
        "pub const PURPOSE: &str = \"two\";\nconst LOOP: &str = a::LOOP;\nconst OTHER: &str = \"not a purpose\";\nfn g() { SecretBox::new(s, \"three\"); }\n",
    ),
    (
        "crates/secrets/src/secret_box.rs",
        "use hkdf::Hkdf;\npub fn derive_key(secret: &[u8], purpose: &str) {\n    Hkdf::new(secret).expand(purpose);\n}\nfn h() { SecretBox::with_keys(k, purpose); }\n",
    ),
    (
        "migrations/1.sql",
        "-- md5(comment)\nSELECT md5(a), MD5 (b), md5sum, 'md5';\n",
    ),
    ("crates/db/src/a.rs", "const S: &str = \"SELECT md5($1)\";\n"),
];

/// The problems of [`GOOD`] after `new` took the place of `old` in the file `path`.
fn changed(path: &str, old: &str, new: &str) -> Vec<String> {
    changed_all(&[(path, old, new)])
}

/// The same after several changes, each a path, the old text and the new one.
fn changed_all(changes: &[(&str, &str, &str)]) -> Vec<String> {
    let mut tree: Vec<(String, String)> =
        GOOD.map(|(p, t)| (p.to_string(), t.to_string())).to_vec();
    for (path, old, new) in changes {
        let file = tree.iter_mut().find(|(p, _)| p == path).unwrap();
        assert!(file.1.contains(old), "{path} has no {old}");
        file.1 = file.1.replacen(old, new, 1);
    }
    problems(&tree)
}

#[test]
fn the_planted_tree_agrees_and_each_planted_fault_is_found() {
    assert_eq!(changed(PAGE, "", ""), Vec::<String>::new());
    let (lib, sql) = ("crates/a/src/lib.rs", "migrations/1.sql");
    let secrets = "crates/secrets/src/secret_box.rs";
    let hkdf = "HKDF is used outside derive_key, so the purpose of the key is not compared";
    for (path, old, new, wanted) in [
        (lib, "\"one\"", "\"new\"", vec!["PAGE: no row for the purpose new", "PAGE: no key has the purpose one"]),
        (lib, "b::NAMED", "purpose", vec!["crates/a/src/lib.rs: the purpose \"purpose\" of a key is neither a text nor a constant", "PAGE: no key has the purpose two"]),
        (lib, "b::NAMED", "b::LOOP", vec!["crates/a/src/lib.rs: the purpose \"b::LOOP\" of a key is neither a text nor a constant", "PAGE: no key has the purpose two"]),
        (PAGE, "| `three` | c |\n", "", vec!["PAGE: no row for the purpose three"]),
        (PAGE, "`sha2`, ", "", vec!["PAGE: no row for the library sha2"]),
        (PAGE, ", `tls-front`", "", vec!["PAGE: no row for the library tls-front"]),
        (PAGE, "`random`", "`old`", vec!["PAGE: no row for the library random", "PAGE: Headla does not use the library old"]),
        ("Cargo.lock", "\"plain\"", "\"digest\"", vec!["PAGE: no row for the library digest", "PAGE: Headla does not use the library plain"]),
        ("Cargo.lock", "\"plain\"", "\"md5\"", vec!["PAGE: no row for the library md5", "PAGE: Headla does not use the library plain"]),
        ("Cargo.lock", "\"plain\"", "\"uuid\"", vec!["PAGE: no row for the library uuid", "PAGE: Headla does not use the library plain"]),
        // `far` does no cryptography that the lock file shows; a person has to say so on the page.
        ("Cargo.lock", "\"plain\"", "\"far\"", vec!["PAGE: no row for the library far", "PAGE: Headla does not use the library plain"]),
        (PAGE, "`plain`", "`plain`, `random`", vec!["PAGE: the library random is in both tables"]),
        (secrets, "fn h() {", "fn h() { Hkdf::new(s);", vec![&format!("{secrets}: {hkdf}")]),
        (secrets, "use hkdf::Hkdf;", "use hkdf::{Hkdf, SimpleHkdf};", vec![&format!("{secrets}: {hkdf}")]),
        (lib, "fn f() {", "fn f() { Hkdf::<Sha256>::new(None, s);", vec![&format!("{lib}: {hkdf}")]),
        (lib, "fn f() {", "use hkdf as made; fn f() {", vec![&format!("{lib}: {hkdf}")]),
        (sql, "md5sum", "md5(c)", vec!["migrations/1.sql: 3 calls of md5, and PAGE names 2"]),
        (lib, "fn f() {", "fn f() { sql(\"md5(x)\");", vec!["crates/a/src/lib.rs: 1 calls of md5, and PAGE names 0"]),
        ("crates/db/src/a.rs", "md5", "sha256", vec!["crates/db/src/a.rs: 0 calls of md5, and PAGE names 1"]),
    ] {
        let wanted: Vec<String> = wanted.iter().map(|w| w.replace("PAGE", PAGE)).collect();
        assert_eq!(changed(path, old, new), wanted, "{path}: {old} became {new}");
    }
}

/// A version of the sealed format that makes a key of its own gives each sealed purpose one more key, and each of them needs its row
/// (issue #1920). Closest existing test: the planted faults above, whose table replaces one place by one fault; these cases share one
/// place and differ in the derivation.
#[test]
fn a_version_with_a_key_of_its_own_needs_a_row_for_each_sealed_purpose() {
    let path = "crates/secrets/src/secret_box.rs";
    let derived = |purpose: &str| {
        let version = format!("const V3: Version = Version {{ derive: |s, purpose| derive_key(s, {purpose}) }};\nfn h() {{");
        changed(path, "fn h() {", &version)
    };
    // `one` is no sealed purpose: its key is made with `derive_key` itself.
    let missing = ["three-v3", "two-v3"].map(|p| format!("{PAGE}: no row for the purpose {p}"));
    assert_eq!(derived("&format!(\"{purpose}-v3\")"), missing);
    assert_eq!(derived("purpose"), Vec::<String>::new());
    for unread in [
        "\"fixed\"",
        "&later",
        "&format!(\"{other}-v3\")",
        "&format!(\"{purpose}/{name}\")",
        "&format!(\"{purpose}-v3\", more)",
    ] {
        let wanted = format!(
            "{path}: the purpose {unread} of a key is not `purpose` with a fixed text behind it"
        );
        assert_eq!(derived(unread), [wanted]);
    }
}

/// A library that does cryptography needs its row with the algorithms: the table of the others does not do. Closest existing
/// test: the planted faults above, whose cases replace one place; this one moves a name from one table to the other.
#[test]
fn a_cryptographic_library_among_the_others_still_has_no_row() {
    let row = "| `sha2`, `tls-front` | d |\n| `random` | e |\n\n### Libraries without cryptography\n\n| Library | For |\n|---|---|\n| `plain`";
    let moved = row
        .replace("`sha2`, ", "")
        .replace("`plain`", "`plain`, `sha2`");
    let wanted = format!("{PAGE}: no row for the library sha2");
    assert_eq!(changed(PAGE, row, &moved), [wanted]);
    // One that is a building block itself, and one that rests on none: neither needs another crate here.
    for library in ["digest", "uuid"] {
        let (needed, listed) = (format!("\"{library}\""), format!("`{library}`"));
        let both = [
            ("Cargo.lock", "\"plain\"", needed.as_str()),
            (PAGE, "`plain`", &listed),
        ];
        let wanted = format!("{PAGE}: no row for the library {library}");
        assert_eq!(changed_all(&both), [wanted]);
    }
}

/// Every way to write a call of MD5 counts, and what only looks like one does not. Closest existing test: the planted faults above,
/// whose table names whole messages; here one column of the page (the number of calls) is asked for many spellings.
#[test]
fn every_spelling_of_an_md5_call_counts() {
    for (sql, more) in [
        ("\"md5\"(c)", 1),
        ("pg_catalog.\"md5\" (c)", 1),
        ("digest(c, 'md5')", 1),
        ("\"digest\" (f(c), 'MD5')", 1),
        ("digest(')', 'md5')", 1),
        ("hmac(c, k, 'md5')", 1),
        ("crypt(c, gen_salt('md5'))", 1),
        ("'--', md5(c)", 1),
        ("'/*', md5(c)", 1),
        ("'it''s --', md5(c)", 1),
        ("E'it''s \\' --', md5(c)", 1),
        ("digest(E'\\')', 'md5')", 1),
        ("digest(c, E'md5')", 1),
        // Brackets that only group or cast belong to the call, and so do the other ways to quote a text.
        ("digest(c, ('md5'))", 1),
        ("digest(c, CAST('md5' AS text))", 1),
        ("digest((f(c)), ('md5'))", 1),
        ("digest(c, $$md5$$)", 1),
        ("digest(c, $h$md5$h$)", 1),
        ("EXECUTE 'SELECT digest(c, ''md5'')'", 1),
        ("digest(f ('md5'), 'sha256')", 0),
        ("digest(\"f\"('md5'), 'sha256')", 0),
        ("digest(f(('md5')), 'sha256')", 0),
        ("digest(recast('md5'), 'sha256')", 0),
        ("digest(c, \"md5\")", 0),
        // Each call counts for its own arguments only.
        ("digest(digest(c, 'md5'), 'sha256')", 1),
        ("hmac(digest(c, 'md5'), k, 'sha256')", 1),
        ("digest(digest(c, 'md5'), 'md5')", 2),
        ("digest('a ''md5'' b', 'sha256')", 0),
        ("digest(c, 'sha256'), 'md5'", 0),
        ("digest('(', c), 'md5'", 0),
        ("digest(f(c), 'sha256'), 'md5'", 0),
        ("digest, 'md5'", 0),
        ("/* md5(c)\n md5(c) */ c", 0),
        ("\"md5\", (c)", 0),
    ] {
        let wanted = match more {
            0 => vec![],
            _ => vec![format!(
                "migrations/1.sql: {} calls of md5, and {PAGE} names 2",
                2 + more
            )],
        };
        assert_eq!(changed("migrations/1.sql", "md5sum", sql), wanted, "{sql}");
    }
    let rust = r#"fn f() { sql("SELECT \"md5\"(x)");"#;
    let wanted = format!("crates/a/src/lib.rs: 1 calls of md5, and {PAGE} names 0");
    assert_eq!(changed("crates/a/src/lib.rs", "fn f() {", rust), [wanted]);
}

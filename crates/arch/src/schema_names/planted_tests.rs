//! The test schema rule on planted text (issues #1265 and #1791). They stand beside the rule and not in `tests/schema_names.rs`, which
//! reads the real tree: a change of the rule then fails here first, before the slow tests of the merge gate run.

use super::fixed_schema_names;

fn at(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

/// One file with a dropping test and a bare one, and every way a fixed name reaches a connection.
const PLANTED: &str = r#"
const NAME: &str = "it_const";
fn config(schema: &str) -> DbConfig {
    DbConfig {
        pg_schema: Some(schema.into()),
    }
}
async fn database(schema: &str) -> Db {
    Db::connect(&config(schema)).await.unwrap().0
}
async fn drops() {
    let c = config("it_dropped");
    db.drop_schema().await;
}
async fn direct() {
    let c = config("it_x");
}
async fn bound() {
    let schema = "it_bound";
    let c = config(schema);
}
async fn owned() {
    let c = config(&"it_owned".to_string());
}
async fn field() {
    let c = DbConfig {
        pg_schema: Some(String::from("it_field")),
    };
}
async fn constant() {
    let c = config(NAME);
}
async fn broken() {
    let c = config(
        "it_broken",
    );
}
async fn wrapped() {
    let db = database("it_wrapped").await;
}
async fn throwaway() {
    let schema = format!("it_{}", std::process::id());
    let c = config(&schema);
    let refused = config("Not-Valid");
    // config("it_comment");
}
"#;

/// The lines of `text`, one test file of the database crate, that the rule reports.
fn reported(text: &str) -> Vec<String> {
    lines_of(&[at("crates/db/tests/x.rs", text)])
}

/// What the rule reports in `sources`: each line of code, trimmed.
fn lines_of(sources: &[(String, String)]) -> Vec<String> {
    let line_of = |place: &String| {
        let (path, line) = place.rsplit_once(':').unwrap();
        let (_, text) = sources.iter().find(|(p, _)| p == path).unwrap();
        let code = text.lines().nth(line.parse::<usize>().unwrap() - 1);
        code.unwrap().trim().to_string()
    };
    fixed_schema_names(sources).iter().map(line_of).collect()
}

#[test]
fn a_planted_fixed_name_is_found_in_every_form_unless_its_own_test_drops_it() {
    let sources = [
        at("crates/db/tests/x.rs", PLANTED),
        at("crates/db/src/y.rs", "fn a() { config(\"it_x\"); }\n"),
    ];
    let expected = [
        r#"let c = config("it_x");"#,
        "let c = config(schema);",
        r#"let c = config(&"it_owned".to_string());"#,
        r#"pg_schema: Some(String::from("it_field")),"#,
        "let c = config(NAME);",
        "let c = config(",
        r#"let db = database("it_wrapped").await;"#,
    ];
    assert_eq!(lines_of(&sources), expected);
}

/// The values of the field `pg_schema` that are no `pg_schema: Some(…)` (issue #1791). The test above cannot hold them: its file has one
/// wrapper `config`, and these need wrappers that take the `Option` itself.
const FIELDS: &str = r#"
async fn start(url: &str, schema: Option<String>) -> Db {
    Db::connect(&DbConfig { ca_file: None, pg_schema: schema }).await
}
async fn short(pg_schema: Option<String>, url: &str) -> Db {
    Db::connect(&DbConfig { pg_schema, ca_file: None }).await
}
async fn through_start() {
    start(&url, Some("it_start".into())).await;
    start(&url, None).await;
    start("it_no_schema", Some(format!("it_{}", std::process::id()))).await;
}
async fn through_short() {
    short(Some("it_short".into()), "it_no_schema").await;
}
async fn shorthand() {
    let pg_schema: Option<String> = Some("it_last".into());
    let c = DbConfig { ca_file: None, pg_schema };
}
async fn assigned() {
    let mut c = fresh_config();
    c.pg_schema = Some("it_assigned".into());
    assert!(c.pg_schema == Some("it_compared".into()));
    c.old_pg_schema = Some("it_other_field".into());
}
async fn read_only() {
    let made = fresh_config();
    let c = DbConfig { pg_schema: None, ca_file: Some("it_file".into()) };
    let same = DbConfig { pg_schema: made.pg_schema.clone(), ..c };
    let kind = Kind::pg_schema::<Text>("it_kind");
    tell(c.pg_schema, "it_told");
}
"#;

#[test]
fn every_value_of_the_field_is_read() {
    let expected = [
        r#"start(&url, Some("it_start".into())).await;"#,
        r#"short(Some("it_short".into()), "it_no_schema").await;"#,
        "let c = DbConfig { ca_file: None, pg_schema };",
        r#"c.pg_schema = Some("it_assigned".into());"#,
    ];
    assert_eq!(reported(FIELDS), expected);
}

/// `config` stands in each planted file, so each case below is one function beside it.
pub(super) fn reported_beside_config(code: &str) -> Vec<String> {
    let config =
        "fn config(schema: &str) -> DbConfig { DbConfig { pg_schema: Some(schema.into()) } }";
    reported(&format!("{config}\n{code}"))
}

/// Where a name gets its value (issue #1791). The closest test is `a_planted_fixed_name_is_found_in_every_form_…`: its one file cannot
/// hold a second constant or a later binding of the same name, which these cases are about, so each has a file of its own.
#[test]
fn a_name_is_followed_to_each_form_that_gives_it_a_fixed_text() {
    for code in [
        "static NAME: &str = \"it_x\";\nfn a() {\nconfig(NAME);\n}",
        "fn a() {\nconfig(NAME);\n}\nconst NAME: &str = \"it_x\";",
        "fn a() {\nconst NAME: &str = \"it_x\";\nconfig(NAME);\n}",
        "const NAMES: [&str; 2] = [\"it_a\", \"it_b\"];\nfn a() {\nfor NAME in NAMES {\nconfig(NAME);\n}\n}",
        "fn a() {\nfor NAME in [\"it_a\", \"it_b\"] {\nconfig(NAME);\n}\n}",
        "fn a() {\nlet mut NAME = \"it_x\";\nconfig(NAME);\n}",
        "const NAMES: Names = Names { schema: \"it_x\" };\nfn a() {\nlet NAME = NAMES.schema;\nconfig(NAME);\n}",
        "const LAST: &str = \"it_x\";\nfn a() {\nlet first = LAST;\nlet NAME = String::from(first);\nconfig(NAME);\n}",
        "fn a() {\nlet NAME = first(')').unwrap_or(\"it_x\");\nconfig(NAME);\n}",
        // Each element of a list is followed, wherever the fixed one stands.
        "const A: &str = \"it_a\";\nfn a() {\nfor NAME in [A, made()] {\nconfig(NAME);\n}\n}",
        "const A: &str = \"it_a\";\nfn a() {\nfor NAME in &[made(), A] {\nconfig(NAME);\n}\n}",
        "const A: &str = \"it_a\";\nfn a() {\nfor NAME in vec![(1, A)] {\nconfig(NAME);\n}\n}",
        // The value that is bound when the call is made counts, not a later one, nor the one the call itself makes.
        "fn a() {\nlet NAME = \"it_x\";\nconfig(NAME);\nlet NAME = made();\n}",
        "fn a() {\nlet NAME = \"it_x\";\nlet NAME =\nconfig(NAME);\n}",
    ] {
        assert_eq!(reported_beside_config(code), ["config(NAME);"], "{code}");
    }
}

/// The closest test is the one above; there the text is found, and here it is nowhere to be read.
#[test]
fn a_name_that_cannot_be_followed_is_reported() {
    for code in [
        "fn a() {\nconfig(NAME);\n}",
        "fn a() {\nconfig(common::NAME);\n}",
        "fn a() {\nconfig(NAME.trim());\n}",
        "fn a() {\nlet (NAME, n) = pair();\nconfig(NAME);\n}",
        "fn a() {\nconfig({ made() });\n}",
        "fn a() {\nconfig(<Test as Named>::NAME);\n}",
        // One of two parameters: a call cannot say which one names the schema.
        "fn a(one: &str, two: &str) {\nfor NAME in [one, two] {\nconfig(NAME);\n}\n}",
        // Two constants that name each other: the rule gives up instead of going round for ever.
        "const NAME: &str = OTHER;\nconst OTHER: &str = NAME;\nfn a() {\nconfig(NAME);\n}",
        // The name is bound in another function only, so that text is not the one meant here.
        "fn a() {\nconfig(NAME);\n}\nfn b() {\nconst NAME: &str = made();\n}",
    ] {
        let found = reported_beside_config(code);
        assert_eq!(found.len(), 1, "{code}: {found:?}");
        assert!(found[0].starts_with("config("), "{code}: {found:?}");
    }
}

/// The closest test is `a_name_is_followed_to_each_form_…`; these are the names it must not report, among them the wrong report of
/// issue #1791: a parameter taken for a `let` of another test.
#[test]
fn a_parameter_or_a_name_made_for_the_run_is_no_fixed_name() {
    for code in [
        // Issue #1791: the last `let schema` of the file stands in a test that drops its schema.
        "fn database(schema: &str) {\nconfig(schema);\n}\nfn b() {\nlet schema = \"it_x\";\nconfig(schema);\ndrop_schema();\n}",
        "const schema: &str = \"it_x\";\nfn database(schema: &str) {\nconfig(schema);\n}",
        "fn a() {\nlet schema = \"it_x\";\nlet schema = made(schema);\nconfig(&schema);\n}",
        "fn a() {\nlet schema = format!(\"it_{}\", id());\nlet c = config(&schema);\nlet schema = \"it_x\";\n}",
        "fn a() {\nfn inner(schema: &str) {\nconfig(schema);\n}\n}",
        "fn a() {\nconfig(common::made(1));\n}",
        "fn a() {\nfor schema in [made(1), format!(\"{}\", id())] {\nconfig(schema);\n}\n}",
        "fn a() {\nfor schema in [\"Not-Valid\", \"\",] {\nconfig(schema);\n}\n}",
        "fn a() {\nconfig(1);\n}",
        "fn a() {\nconfig(made::<u8>(1));\n}",
        // The field of an environment holds the name that was made for it.
        "fn a(env: &Env) {\nconfig(&env.schema);\n}\nfn b() {\nwith_env(|e| a(&e));\nlet s = e.schema.clone();\nconfig(&s);\n}",
        "impl A {\nfn a(&self) {\nconfig(&self.schema);\n}\n}",
    ] {
        assert_eq!(reported_beside_config(code), [""; 0], "{code}");
    }
    // A function that gives its parameter another name before it hands it on is a wrapper too.
    let renamed = "fn database(name: &str) {\nlet schema = name;\nconfig(schema);\n}\nfn a() {\ndatabase(\"it_x\");\n}";
    assert_eq!(reported_beside_config(renamed), ["database(\"it_x\");"]);
    // One that takes the names out of a list is one, and one that hands on two parameters is one for each of them.
    let listed = "fn all(name: &str) {\nfor schema in [name, name] {\nconfig(schema);\n}\n}\nfn a() {\nall(\"it_x\");\n}";
    assert_eq!(reported_beside_config(listed), ["all(\"it_x\");"]);
    let two = "fn both(one: &str, two: &str) {\nconfig(one);\nconfig(two);\n}\nfn a() {\nboth(made(), \"it_x\");\n}";
    assert_eq!(reported_beside_config(two), ["both(made(), \"it_x\");"]);
}

/// The closest test is `every_value_of_the_field_is_read`: its calls are the wrapper itself; here a method of the same name takes fewer
/// arguments, so the schema argument is missing and there is nothing to report.
#[test]
fn a_call_without_the_schema_argument_names_no_schema() {
    let code = "fn start(url: &str, schema: &str) {\nconfig(schema);\n}\nfn a() {\nserver.start(x);\nserver.start();\nserver.config();\n}";
    assert_eq!(reported_beside_config(code), [""; 0]);
}

/// The closest tests plant one file; what a call means here depends on the file and the crate that define the function (issue #1791).
#[test]
fn a_wrapper_is_followed_from_the_helpers_of_its_own_crate_only() {
    let helper =
        "pub fn config(schema: &str) -> DbConfig { DbConfig { pg_schema: Some(schema.into()) } }";
    let test = |name: &str| format!("fn a() {{\nconfig(\"{name}\");\n}}");
    let local = format!(
        "fn config(url: &str) -> Client {{ Client::new(url) }}\n{}",
        test("it_local")
    );
    let sources = [
        at("crates/db/tests/common/mod.rs", helper),
        at("crates/db/tests/follows.rs", &test("it_follows")),
        at("crates/db/tests/local.rs", &local),
        at("crates/api/tests/other_crate.rs", &test("it_other_crate")),
        at("crates/services/tests/no_helper.rs", helper),
        at(
            "crates/services/tests/other_file.rs",
            &test("it_other_file"),
        ),
    ];
    assert_eq!(lines_of(&sources), ["config(\"it_follows\");"]);
}

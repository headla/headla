//! No service asks for a rebuild of the database policies, or tells the instances of new permissions, outside the task that makes the save
//! (issues #1844 and #1872), and none saves the roles or the status of a person outside that task (issue #1917), over the real tree and on planted text. Closest test: `direct_saves.rs`, which holds the admin to one place for its saves in the same way; this rule has its own
//! folder, call and exceptions, so it gets its own planted text.

use headla_arch::rebuilds::{
    people_saved_in_the_request, rebuilds_outside_the_helper, HELPER, START,
};
use headla_arch::source_scan::rust_sources;

#[test]
fn the_services_rebuild_the_policies_only_after_a_save_that_outlives_its_request() {
    let found = rebuilds_outside_the_helper(&rust_sources());
    assert!(
        found.is_empty(),
        "save the change with `save_permissions` or `save_with_policies` ({HELPER}): {found:#?}"
    );
}

#[test]
fn a_planted_rebuild_in_a_request_is_found_and_the_helper_the_start_and_tests_are_not() {
    let at = |path: &str, text: &str| (path.to_string(), text.to_string());
    let call = "async fn a() {\n    schema.sync_policies().await?;\n}\n";
    let tell = "async fn b() {\n    ctx.policies_changed().await;\n}\n";
    let mut sources = vec![
        at("crates/services/src/access/grants.rs", call),
        at(
            "crates/services/src/model/make.rs",
            "// sync_policies() is only named here\nfn b() {}\n",
        ),
        at(
            "crates/services/src/testing/store.rs",
            "impl S {\n    async fn sync_policies(&self) {}\n}\n",
        ),
        at(
            "crates/services/src/model/fields.rs",
            "fn c() {}\n#[cfg(test)]\nmod tests {\n    fn t() { s.sync_policies(); }\n}\n",
        ),
        at(START, call),
        at("crates/server/src/lib.rs", call),
        at(HELPER, &format!("{call}{tell}")),
    ];
    let direct = "crates/services/src/access/grants.rs:2".to_string();
    assert_eq!(
        rebuilds_outside_the_helper(&sources),
        std::slice::from_ref(&direct)
    );
    // The helper is gone from its place, or does half of its work: the rule says so instead of passing.
    sources.pop();
    let [no_rebuild, no_message] =
        ["sync_policies", "policies_changed"].map(|call| format!("{HELPER}: no {call}()"));
    let moved = [direct.clone(), no_rebuild, no_message.clone()];
    assert_eq!(rebuilds_outside_the_helper(&sources), moved);
    sources.push(at(HELPER, call));
    assert_eq!(rebuilds_outside_the_helper(&sources), [direct, no_message]);
}

#[test]
fn a_planted_message_to_the_instances_is_found_and_so_is_a_cleared_cache_in_the_services_of_the_roles(
) {
    let file = |path: &str, call: &str| {
        let text = format!("async fn a() {{\n    self.{call}().await;\n}}\n");
        (format!("crates/services/src/{path}"), text)
    };
    let sources = vec![
        (
            HELPER.to_string(),
            "s.sync_policies();\nc.policies_changed();\n".to_string(),
        ),
        file("users/mod.rs", "ctx.policies_changed"),
        file("users/invite.rs", "policies_written"),
        file("lib.rs", "ctx.policies_changed"),
        file("access/links.rs", "written"),
        // Anywhere else a cleared cache is no sign of a change of the permissions.
        file("items/write.rs", "written"),
        (
            "crates/services/src/shared/context.rs".to_string(),
            "impl Context {\n    pub async fn policies_changed(&self) {}\n}\n".to_string(),
        ),
    ];
    let found = [
        "users/mod.rs",
        "users/invite.rs",
        "lib.rs",
        "access/links.rs",
    ]
    .map(|path| format!("crates/services/src/{path}:2"));
    assert_eq!(rebuilds_outside_the_helper(&sources), found);
}

#[test]
fn the_roles_and_the_status_of_a_person_are_saved_only_in_a_task_that_outlives_the_request() {
    let found = people_saved_in_the_request(&rust_sources());
    assert!(
        found.is_empty(),
        "save the person with `save_permissions` ({HELPER}): {found:#?}"
    );
}

/// The text of a file of the services in which the function `name` has the lines `body`.
fn function(name: &str, body: &str) -> String {
    format!("    async fn {name}(&self) {{\n        {body}\n    }}\n")
}

/// Every kind of save of a person's roles or status, as the services write it, and the function that makes it.
const SAVES: [(&str, &str); 8] = [
    ("sign_up", "self.users.insert(&new, &roles, audit).await?;"),
    (
        "remove",
        "self\n            .users\n            .delete(id, &checked, audit).await?;",
    ),
    ("set_up", "self.setup.complete(&name, &user).await?;"),
    ("first_role", "setup.administrator(&role, audit).await?;"),
    (
        "new_roles",
        "users.update(&c, Some(RoleChange { checked, new }), raise, audit).await?;",
    ),
    (
        "save_password",
        "let c = PersonChange { accepts_invite: true, ..PersonChange::of(id) };",
    ),
    (
        "suspend",
        "let c = PersonChange { status: Some(s), ..PersonChange::of(id) };",
    ),
    (
        "restore",
        "let c = PersonChange { email, status, ..PersonChange::of(id) };",
    ),
];

/// The files of the planted text.
const GOOD: &str = "crates/services/src/auth/people.rs";
const PLANTED: &str = "crates/services/src/users/planted.rs";

/// Every save of [`SAVES`], given to the task.
fn good() -> String {
    let task = |(name, save): (&str, &str)| {
        let save = format!("save_permissions(&self.ctx, async move {{ {save} }}).await?;");
        function(name, &save)
    };
    SAVES.into_iter().map(task).collect()
}

/// What the rule finds when `text` stands beside the good saves.
fn beside_good(text: &str) -> Vec<String> {
    let at = |path: &str, text: String| (path.to_string(), text);
    people_saved_in_the_request(&[at(GOOD, good()), at(PLANTED, text.to_string())])
}

// The closest test is the planted message above. It cannot be extended: that rule reads one line at a time, and this one whole functions.
#[test]
fn a_planted_save_of_a_person_in_the_request_is_found_and_one_in_the_task_is_not() {
    assert_eq!(beside_good(""), Vec::<String>::new());
    for (name, save) in SAVES {
        let plain = function(name, &format!("{save}\n        self.written().await;"));
        assert_eq!(
            beside_good(&plain),
            [format!("{PLANTED}:1 {name}")],
            "{save}"
        );
    }
    // Neither a save of something else, nor a comment, nor a test, nor the repository is such a save.
    let insert = function("store", SAVES[0].1);
    let other = function(
        "rename",
        "let c = PersonChange { email, ..PersonChange::of(id) }; let u = User { status: s, ..old };",
    );
    let comment = function("read", "f(); // users.insert(");
    let test = format!("#[cfg(test)]\nmod tests {{\n{insert}}}\n");
    let harmless = beside_good(&format!("{other}{comment}{test}"));
    assert_eq!(harmless, Vec::<String>::new());
    let repository = "crates/db/src/repositories/users/user.rs".to_string();
    let elsewhere = [(GOOD.to_string(), good()), (repository, insert)];
    assert_eq!(
        people_saved_in_the_request(&elsewhere),
        Vec::<String>::new()
    );
    // A save that is no longer found under its name must not pass by going unread.
    for (old, new, gone) in [
        ("users.insert(", "users.add(", "save with `users.insert(`"),
        ("RoleChange {", "Roles {", "change with `RoleChange {`"),
        (
            "accepts_invite",
            "invited",
            "change with `PersonChange { accepts_invite`",
        ),
    ] {
        let renamed = [(GOOD.to_string(), good().replace(old, new))];
        assert_eq!(
            people_saved_in_the_request(&renamed),
            [format!("no {gone}")]
        );
    }
}

// Not in the test above, which is about one function at a time: here one function makes the change and another one saves it.
#[test]
fn a_change_of_a_person_made_by_a_helper_passes_only_when_every_caller_gives_it_to_the_task() {
    let helper = "fn between(new: &User) -> PersonChange<'_> {\n    PersonChange { status: new.status, ..PersonChange::of(id) }\n}\n";
    let task = "save_permissions(&self.ctx, users.update(&between(&new))).await?;";
    let task = function("save", task);
    let request = function("save_now", "users.update(&between(&new)).await?;");
    let direct = [format!("{PLANTED}:1 between")];
    assert_eq!(
        beside_good(&format!("{helper}{task}")),
        Vec::<String>::new()
    );
    assert_eq!(beside_good(&format!("{helper}{task}{request}")), direct);
    assert_eq!(beside_good(helper), direct);
    // A function that saves by itself does not pass because another one names it.
    let insert = function("store", SAVES[0].1);
    let caller = function("make", "save_permissions(&self.ctx, self.store()).await?;");
    let both = beside_good(&format!("{insert}{caller}"));
    assert_eq!(both, [format!("{PLANTED}:1 store")]);
}

//! Each feature of the admin owns its routes (a `Screen` in `routes.rs`) and is one line of the router, and its pages say what they need
//! (issue #544: a page or a link of the navigation with no declared ability fails).

use headla_arch::routes::{features_without_routes, screen_needs_problem};
use headla_arch::source_scan::root;
use std::fs;

#[test]
fn every_feature_owns_its_routes_and_is_one_line_of_the_router() {
    let dir = root().join("admin/src/features");
    let mut features: Vec<(String, Option<String>)> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| {
                    let routes = fs::read_to_string(e.path().join("routes.rs")).ok();
                    (e.file_name().to_string_lossy().into_owned(), routes)
                })
                .collect()
        })
        .unwrap_or_default();
    features.sort();
    assert!(features.len() >= 9, "{features:?}");
    let router = fs::read_to_string(root().join("admin/src/router.rs")).unwrap_or_default();
    assert_eq!(
        features_without_routes(&features, &router),
        Vec::<String>::new()
    );
    // Issue #544: the trait has no default, so the compiler refuses a page that does not say what it needs.
    assert_eq!(screen_needs_problem(&router), None);
}

#[test]
fn a_planted_feature_without_routes_is_found() {
    let features = vec![
        (
            "users".to_string(),
            Some("impl Screen for Route { fn needs(&self) -> Need {} }".to_string()),
        ),
        ("files".to_string(), None),
        ("views".to_string(), Some("pub enum Route {}".to_string())),
        // Issue #544: a feature whose pages do not say what they need.
        (
            "items".to_string(),
            Some("impl Screen for Route { fn needs_nothing() {} }".to_string()),
        ),
        // Only a comment names it: that is no declaration.
        (
            "jobs".to_string(),
            Some("impl Screen for Route {\n    // fn needs(&self) -> Need\n}".to_string()),
        ),
    ];
    let router = "routes! { Users(users), Files(files), Items(items), Jobs(jobs) }";
    assert_eq!(
        features_without_routes(&features, router),
        vec![
            "files: no routes.rs",
            "views: routes.rs does not implement Screen",
            "views: not in the routes! list of router.rs",
            "items: routes.rs does not say what its pages need (`fn needs`)",
            "jobs: routes.rs does not say what its pages need (`fn needs`)",
        ]
    );
}

// Issue #544. The closest test is `a_planted_feature_without_routes_is_found` above; it plants features, and this plants the trait of
// `router.rs`, which `features_without_routes` does not read, so it is a test of its own.
#[test]
fn a_planted_default_for_what_a_page_needs_is_found() {
    let trait_with = |needs: &str| {
        format!("pub trait Screen {{\n    fn path(&self) -> String;\n    {needs}\n}}\n")
    };
    assert_eq!(
        screen_needs_problem(&trait_with("fn needs(&self) -> Need;")),
        None
    );
    assert_eq!(
        screen_needs_problem(&trait_with("fn needs(&self) -> Need { Need::Anyone }")).as_deref(),
        Some("Screen::needs has a default body: a page could leave out what it needs")
    );
    assert_eq!(
        screen_needs_problem(&trait_with("// fn needs(&self) -> Need;")).as_deref(),
        Some("Screen has no `fn needs(&self) -> Need;`")
    );
    // Review of #544: a router whose trait was renamed, moved or made private is a problem, not a pass.
    for router in [
        "trait Screen {\n    fn needs(&self) -> Need;\n}\n",
        "pub trait Page {}\n",
        "",
    ] {
        assert_eq!(
            screen_needs_problem(router).as_deref(),
            Some("router.rs has no Screen trait"),
            "{router:?}"
        );
    }
}

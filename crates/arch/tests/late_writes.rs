//! No task that outlives its component writes a signal of it directly (issue #1234), over the real tree and on planted text.
//! Closest test: `direct_saves.rs`, which refuses one call in one folder wherever it stands; this rule reads only what is inside a
//! `spawn_forever( ... )`, so it gets its own planted text.

use headla_arch::late_writes::{late_writes, HELPER, LIVING};
use headla_arch::source_scan::rust_sources;

fn at(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn a_task_that_outlives_its_component_writes_only_through_the_helper() {
    let sources = rust_sources();
    assert!(sources.iter().any(|(p, _)| p == HELPER), "{HELPER} is gone");
    let found = late_writes(&sources, &LIVING);
    assert!(
        found.is_empty(),
        "write with `set_if_alive` ({HELPER}), and copy what the task reads before the request: {found:#?}"
    );
}

#[test]
fn every_living_signal_is_still_written_by_a_task() {
    let found = late_writes(&rust_sources(), &[]);
    for l in &LIVING {
        let used = found.iter().any(|f| f.starts_with(&format!("{}:", l.path)));
        assert!(
            used,
            "{} of {} needs no line: {}",
            l.signal, l.path, l.reason
        );
    }
}

#[test]
fn a_planted_write_inside_a_task_is_found_and_one_outside_is_not() {
    let page = "admin/src/features/model/pages/x.rs";
    let sources = [
        at(
            page,
            "fn a() {\n    busy.set(true);\n    dioxus::core::spawn_forever(async move {\n        // busy.set(false) is only named here\n        \
             let s = \"a ) in a text\";\n        busy.set(false);\n        error\n            .set(e);\n        *rows.write() = r;\n        \
             n.with_mut(|n| *n += 1);\n        open.toggle();\n        set_if_alive(error, e);\n    });\n    busy.set(false);\n}\n",
        ),
        at("admin/src/components/data/y.rs", "fn b() { spawn_forever(async move { open.set(false) }); }\n"),
        at("admin/src/app/state/z.rs", "fn c() { spawn_forever(async move { toasts.write().clear() }); }\n"),
        at(
            "admin/src/features/model/w.rs",
            "fn d() { spawn(async move { open.set(false) }); }\n#[cfg(test)]\nmod tests {\n    fn t() { spawn_forever(async move { open.set(false) }); }\n}\n",
        ),
    ];
    let mut wanted: Vec<String> = [6, 8, 9, 10, 11].map(|n| format!("{page}:{n}")).into();
    wanted.push("admin/src/components/data/y.rs:1".into());
    assert_eq!(late_writes(&sources, &LIVING), wanted);
}

#[test]
fn a_planted_read_lent_to_a_request_is_found_and_a_copy_is_not() {
    let page = "admin/src/features/auth/pages/x.rs";
    let sources = [at(
        page,
        "spawn_forever(async move {\n    let typed = name.peek().clone();\n    send(&typed).await;\n    send(&name.peek()).await;\n    \
         send(&f.name.read()).await;\n    if a && name.peek().is_empty() {}\n});\n",
    )];
    assert_eq!(
        late_writes(&sources, &LIVING),
        [format!("{page}:4"), format!("{page}:5")]
    );
}

#[test]
fn a_living_signal_is_free_only_in_its_own_file_and_by_its_whole_name() {
    let text = "spawn_forever(async move {\n    *KEPT.write() = a;\n    NOT_KEPT.set(b);\n    st.KEPT.set(c);\n});\n";
    let (own, other) = (LIVING[0].path, "admin/src/features/users/other.rs");
    let sources = [at(own, text), at(other, text)];
    assert_eq!(
        late_writes(&sources, &LIVING),
        [
            format!("{own}:3"),
            format!("{own}:4"),
            format!("{other}:2"),
            format!("{other}:3"),
            format!("{other}:4")
        ]
    );
}

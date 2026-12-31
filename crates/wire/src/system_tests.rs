//! The root and the event counts serialise to the recorded answers of the server.

use super::*;
use serde_json::json;

#[test]
fn the_root_is_written_as_the_server_wrote_it() {
    let about = About {
        name: "Headla headless CMS".into(),
        project: "Corner Shop".into(),
        links: AboutLinks {
            info: "/server/info".into(),
            openapi: "/server/openapi".into(),
        },
    };
    let recorded = json!({"name": "Headla headless CMS", "project": "Corner Shop",
        "links": {"info": "/server/info", "openapi": "/server/openapi"}});
    assert_eq!(serde_json::to_value(&about).unwrap(), recorded);
}

#[test]
fn the_event_counts_are_a_map_of_each_kind_to_its_count() {
    let counts = EventCounts::from_iter([("login_failed", 2), ("rate_limited", 0)]);
    assert_eq!(
        serde_json::to_value(&counts).unwrap(),
        json!({"login_failed": 2, "rate_limited": 0})
    );
    assert_eq!(counts.0.len(), 2);
}

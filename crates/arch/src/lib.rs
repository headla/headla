//! Architecture tests: the rules of the source tree, checked on every pull request.
//!
//! The crate holds no product code. Each rule is a pure function over the source text (so a test can
//! plant a violation in memory and see the rule fail), and each file in `tests/` runs the rules over
//! the real tree. A rule the code does not meet yet has a baseline file in `baselines/` that lists
//! today's offenders; see [`baseline`]. The list can only shrink.

pub mod access_matrix;
pub mod account_checks;
pub mod activity_names;
pub mod address_keys;
pub mod api_reference;
pub mod baseline;
pub mod build_flags;
pub mod comments;
pub mod compat;
pub mod cookie_paths;
pub mod counter_keys;
pub mod crates;
pub mod cryptography;
pub mod date_scan;
pub mod dependency_lines;
pub mod direct_saves;
pub mod docs;
pub mod domains;
pub mod duplication;
pub mod enums;
pub mod env_table;
pub mod fallback_values;
pub mod gated_code;
pub mod hardcoded;
pub mod icon_buttons;
pub mod icon_calls;
pub mod id_types_doc;
pub mod index_definitions;
pub mod isolated_values;
pub mod item_reads;
pub mod item_writes;
pub mod json_key_reads;
pub mod key_kinds;
pub mod late_writes;
pub mod layers;
pub mod limiter_calls;
pub mod limits;
pub mod manifest_reads;
pub mod messages;
pub mod model_routes;
pub mod naming;
pub mod net;
pub mod openapi_inputs;
pub mod page_widths;
pub mod path_lists;
pub mod people_records;
pub mod pinned_icons;
pub mod profile;
pub mod proxy_headers;
pub mod rebuilds;
pub mod reference;
pub mod refresh_cookie;
pub mod registries;
pub mod routes;
pub mod schema_names;
pub mod sent_texts;
pub mod server_activity;
pub mod session_version;
pub mod sizes;
pub mod source_scan;
pub mod step_renewals;
pub mod styles;
pub mod superuser;
pub mod table_grid;
pub mod third_party;
pub mod time;
pub mod tls_provider;
pub mod token_version;

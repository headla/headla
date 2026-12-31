//! The certificate part of the TLS guide (`docs/connections.md`) says only what its sources say and gives
//! commands an operator can run again (issue #955, from the review of #952).
//!
//! The closest test is `security_docs.rs`, which holds other documents to the facts; it is at 287 lines,
//! so these checks cannot be added there without passing the 300-line limit.

// Only `section_of` of the shared helpers is used here.
#[allow(dead_code)]
mod docs_common;

use docs_common::section_of;

/// The text of the guide between the heading `start` and the next heading of the same level or higher.
fn section(start: &str) -> String {
    section_of("docs/connections.md", start)
}

#[test]
fn the_key_types_part_makes_no_browser_date_claim_without_a_source() {
    let part = section("### Certificate key types");
    assert!(
        part.contains("RSA-3072"),
        "the search found the part: {part}"
    );
    for unsourced in ["Chrome stops trusting", "15 Mar 2027"] {
        assert!(!part.contains(unsourced), "unsourced claim: {unsourced}");
    }
}

#[test]
fn the_nist_ir_8547_dates_are_stated_with_their_link() {
    let part = section("### Certificate key types").replace('\n', " ");
    assert!(
        part.contains("https://csrc.nist.gov/pubs/ir/8547/ipd"),
        "{part}"
    );
    for fact in [
        "deprecated after 2030",
        "disallowed after 2035",
        "P-256, P-384 and RSA-3072",
    ] {
        assert!(part.contains(fact), "missing: {fact}");
    }
    assert!(!part.contains("retires small"), "the old wording is gone");
}

#[test]
fn the_chain_a_server_sends_is_saved_with_one_command() {
    let part = section("### Certificate key types");
    let command = "openssl s_client -connect cms.example.com:443 -showcerts </dev/null 2>/dev/null \\\n  | sed -n '/BEGIN CERT/,/END CERT/p' > chain.pem";
    assert!(part.contains(command), "{part}");
    assert!(!part.contains("copy the certificates"), "no step by hand");
}

#[test]
fn the_proxy_note_links_the_proxy_setup_and_nginx_offers_post_quantum_key_exchange() {
    let part = section("### Certificate key types");
    assert!(
        part.contains("(#behind-a-reverse-proxy)"),
        "the note links the proxy setup: {part}"
    );
    let proxy = section("## Behind a reverse proxy");
    assert!(
        proxy.contains("listen 443 ssl;"),
        "the search found nginx: {proxy}"
    );
    assert!(proxy.contains("    ssl_ecdh_curve X25519MLKEM768:X25519;"));
    // `http2 on;` is unknown before nginx 1.25.1 (Ubuntu 24.04 has 1.24): the page says so and gives the old form (issue #2037).
    let nginx = proxy.split("nginx (").nth(1).unwrap_or_default();
    let note = docs_common::flat(nginx.split("```").next().unwrap_or_default());
    assert!(note.contains("before 1.25.1"), "{note}");
    assert!(
        note.contains("leave `http2 on;` out and write `listen 443 ssl http2;`"),
        "{note}"
    );
}

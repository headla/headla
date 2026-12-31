//! axe-core in the self-test (issue #101): the WCAG 2.2 A and AA rules, run in the page.
//!
//! The file is vendored unmodified in `vendor/axe-core` (version 4.14.1, MPL-2.0, listed in
//! `NOTICE`) and pinned by its SHA-256. It is injected only here, into pages the self-test opens;
//! it is never part of the server or the admin.

use crate::driver::Admin;
use serde_json::Value;

/// The vendored axe-core.
const AXE: &str = include_str!("../vendor/axe-core/axe.min.js");

/// The rules run: the WCAG 2.0, 2.1 and 2.2 criteria of levels A and AA (WCAG 2.2 adds the 24 by
/// 24 pixel target size, SC 2.5.8).
const TAGS: &str = "['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']";

/// What axe found: a rule, how many places, and where the first ones are.
#[derive(Debug, PartialEq)]
pub struct Violation {
    pub rule: String,
    pub impact: String,
    pub places: Vec<String>,
}

impl Violation {
    pub fn describe(&self) -> String {
        format!(
            "{} ({}): {}",
            self.rule,
            self.impact,
            self.places.join("; ")
        )
    }
}

/// One node of a violation: its selector, then axe's own summary of why it fails (the sizes it measured), when it gives one.
fn node_place(node: &Value) -> String {
    let target = node["target"].to_string();
    match node["summary"].as_str() {
        Some(summary) if !summary.is_empty() => {
            format!("{target} ({})", summary.replace('\n', " "))
        }
        _ => target,
    }
}

/// The violations in an axe result (`{violations: [{id, impact, nodes: [{target}]}]}`).
pub fn violations_of(result: &Value) -> Vec<Violation> {
    result["violations"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|v| Violation {
                    rule: v["id"].as_str().unwrap_or("?").to_string(),
                    impact: v["impact"].as_str().unwrap_or("?").to_string(),
                    places: v["nodes"]
                        .as_array()
                        .map(|n| n.iter().take(3).map(node_place).collect())
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Admin {
    /// Run axe on the page as it is now. The page is given axe first.
    pub async fn axe(&self) -> Result<Vec<Violation>, String> {
        self.eval::<bool>(&format!(
            "(() => {{ if (!window.axe) {{ {AXE}\n }} return !!window.axe; }})()"
        ))
        .await
        .map_err(|e| format!("could not give the page axe: {e}"))?;
        let run = format!(
            "axe.run(document, {{ runOnly: {{ type: 'tag', values: {TAGS} }} }}).then(r => JSON.stringify({{ violations: r.violations.map(v => ({{ id: v.id, impact: v.impact, nodes: v.nodes.map(n => ({{ target: n.target, summary: n.failureSummary }})) }})) }}))"
        );
        let text: String = self.eval(&run).await?;
        let result: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(violations_of(&result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    #[test]
    fn the_vendored_axe_is_the_pinned_version() {
        let hash: String = Sha256::digest(AXE.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hash,
            "29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c"
        );
        assert!(AXE.starts_with("/*! axe v4.14.1"));
        let readme = include_str!("../vendor/axe-core/README.md");
        assert!(readme.contains("4.14.1") && readme.contains(&hash));
        assert!(include_str!("../vendor/axe-core/LICENSE").contains("Mozilla Public License"));
        // Issue #9: the projects axe-core includes keep their notices (the scan found core-js's copyright in the file).
        let third_party = include_str!("../vendor/axe-core/LICENSE-3RD-PARTY.txt");
        assert!(third_party.contains("core-js-pure") && third_party.contains("MIT License"));
        assert!(include_str!("../../../NOTICE").contains("axe-core 4.14.1"));
    }

    #[test]
    fn axe_is_not_part_of_the_server_or_the_admin() {
        // Only this crate, the self-test, includes the file.
        let admin = include_str!("../../../admin/Cargo.toml");
        assert!(!admin.contains("axe"));
    }

    #[test]
    fn violations_are_read_from_a_result() {
        let result = json!({"violations": [{"id": "color-contrast", "impact": "serious",
            "nodes": [{"target": ["a.btn"]}, {"target": ["p"]}]}]});
        let found = violations_of(&result);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule, "color-contrast");
        assert_eq!(found[0].places.len(), 2);
        assert!(violations_of(&json!({"violations": []})).is_empty());
    }
}

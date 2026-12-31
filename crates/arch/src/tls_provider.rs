//! One TLS crypto provider (issue #951): every TLS connection Headla makes or accepts offers the hybrid post-quantum
//! group X25519MLKEM768 first, which only the aws-lc-rs provider of rustls has (`ring` has no ML-KEM). The rule fails
//! when the `ring` provider comes back: a manifest that depends on `ring` or turns on a feature that selects it, a
//! workspace `rustls` without `aws_lc_rs` and `prefer-post-quantum`, a `deny.toml` that no longer bans `ring` (the ban
//! catches what reaches it through other crates), or code that builds a config from rustls's ring provider.

/// A feature that selects the ring provider: `ring` itself, sqlx's `tls-rustls` (an alias of its ring feature) and
/// `tls-rustls-ring-*`, and lettre's `*rustls-tls`.
fn selects_ring(feature: &str) -> bool {
    feature == "ring"
        || feature == "tls-rustls"
        || feature.starts_with("tls-rustls-ring")
        || feature.ends_with("rustls-tls")
}

/// The dependency key of a manifest line (`rustls = …`, `rustls.workspace = true`), or nothing for other lines.
fn key(line: &str) -> Option<&str> {
    let key = line.split(['=', '.']).next()?.trim();
    let named = !key.is_empty() && !key.starts_with(['[', '#']);
    named.then_some(key)
}

/// The features a manifest line turns on: the quoted words inside `features = [ … ]`.
fn features(line: &str) -> Vec<&str> {
    let Some(start) = line.find("features") else {
        return vec![];
    };
    let rest = &line[start..];
    let list = rest.find('[').and_then(|open| {
        rest[open..]
            .find(']')
            .map(|close| &rest[open + 1..open + close])
    });
    list.map(|l| l.split(',').map(|w| w.trim().trim_matches('"')).collect())
        .unwrap_or_default()
}

/// The problems of one manifest.
fn manifest(path: &str, text: &str, found: &mut Vec<String>) {
    for line in text.lines().map(str::trim) {
        let Some(key) = key(line) else { continue };
        for feature in features(line).into_iter().filter(|f| selects_ring(f)) {
            found.push(format!(
                "{path}: {key} turns on the ring provider (feature {feature})"
            ));
        }
        if key == "ring" {
            found.push(format!("{path}: depends on ring"));
        }
        let post_quantum = ["aws_lc_rs", "prefer-post-quantum"]
            .iter()
            .all(|f| features(line).contains(f));
        if path == "Cargo.toml" && key == "rustls" && !post_quantum {
            found.push(format!(
                "{path}: rustls must have the features aws_lc_rs and prefer-post-quantum"
            ));
        }
    }
}

/// Whether `deny.toml` bans the `ring` crate.
fn bans_ring(text: &str) -> bool {
    let bans = text
        .split("\n[")
        .find(|s| s.trim_start_matches('[').starts_with("bans]"));
    bans.is_some_and(|b| b.contains("deny = [") && b.contains("crate = \"ring\""))
}

/// Problems found in the inputs (path relative to the root, text), one message each.
pub fn problems(inputs: &[(String, String)]) -> Vec<String> {
    let ring_provider = ["crypto::", "ring"].concat();
    let mut found = vec![];
    for (path, text) in inputs {
        if path == "deny.toml" {
            if !bans_ring(text) {
                found.push(format!("{path}: ring is not banned"));
            }
        } else if path.ends_with("Cargo.toml") {
            manifest(path, text, &mut found);
        } else if path.ends_with(".rs")
            && !path.starts_with("crates/arch/")
            && text.contains(&ring_provider)
        {
            found.push(format!("{path}: uses the ring provider of rustls"));
        }
    }
    found
}

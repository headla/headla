//! The purposes that the code makes keys for: the texts given to `derive_key` and `SecretBox`, and what each version of the sealed format
//! puts behind them for a key of its own (issue #1920).

use crate::activity_names::arguments;
use std::collections::BTreeSet;

/// The call that makes a key itself, not through a `SecretBox`.
const DERIVE: &str = "derive_key(";

/// The calls whose second argument is the purpose of a key.
const CALLS: [&str; 3] = [DERIVE, "SecretBox::new(", "SecretBox::with_keys("];

/// The file that defines these calls and hands the purpose of its caller on. It also has the versions of the sealed format, which may put
/// a text of their own behind that purpose.
const DEFINED_IN: &str = "crates/secrets/src/secret_box.rs";

/// The texts that `argument` can stand for: the literal itself, or the values of every constant of that name (a constant may name another
/// one). None when it is something else, such as a variable.
fn values(argument: &str, code: &[(&str, String)]) -> BTreeSet<String> {
    let (mut found, mut seen) = (BTreeSet::new(), BTreeSet::new());
    let mut open = vec![argument.to_string()];
    while let Some(value) = open.pop() {
        if !seen.insert(value.clone()) {
            continue;
        }
        if let Some(text) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            found.insert(text.to_string());
            continue;
        }
        let name = value.rsplit("::").next().unwrap_or(&value);
        let start = format!("const {name}: &str =");
        for (_, text) in code {
            let after = text.split(&start).skip(1);
            open.extend(after.filter_map(|a| Some(a.split(';').next()?.trim().to_string())));
        }
    }
    found
}

/// What the versions of the sealed format put behind a sealed purpose for a key of their own, such as `-v3`; a derivation that cannot be
/// read goes to `problems`.
fn endings(code: &[(&str, String)], problems: &mut Vec<String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let texts = code.iter().filter(|(path, _)| *path == DEFINED_IN);
    for (path, text) in texts {
        // Each pair is what stands before and behind one `derive_key(`; behind `fn ` it is the definition, not a call.
        let pieces: Vec<&str> = text.split(DERIVE).collect();
        for pair in pieces.windows(2).filter(|p| !p[0].ends_with("fn ")) {
            let given = arguments(pair[1]);
            let purpose = given.get(1).copied().unwrap_or_default();
            match ending(purpose) {
                Some(text) => found.extend((!text.is_empty()).then(|| text.to_string())),
                None => problems.push(format!(
                    "{path}: the purpose {purpose} of a key is not `purpose` with a fixed text behind it"
                )),
            }
        }
    }
    found
}

/// The fixed text that `argument` puts behind `purpose`, empty when it is `purpose` itself; None when it is something else.
fn ending(argument: &str) -> Option<&str> {
    if argument == "purpose" {
        return Some("");
    }
    let text = argument.strip_prefix("&format!(\"{purpose}")?;
    let text = text.strip_suffix("\")")?;
    (!text.contains(['{', '}', '"', '\\'])).then_some(text)
}

/// The purposes of the keys in the code; one that cannot be read goes to `problems`. A sealed purpose stands for one key more with each
/// version of the sealed format that has a key of its own.
pub(super) fn purposes(code: &[(&str, String)], problems: &mut Vec<String>) -> BTreeSet<String> {
    let (endings, mut found) = (endings(code, problems), BTreeSet::new());
    for (path, text) in code.iter().filter(|(p, _)| *p != DEFINED_IN) {
        for call in CALLS {
            for rest in text.split(call).skip(1) {
                let given = arguments(rest);
                let purpose = given.get(1).copied().unwrap_or_default();
                let read = values(purpose, code);
                if read.is_empty() {
                    problems.push(format!(
                        "{path}: the purpose \"{purpose}\" of a key is neither a text nor a constant"
                    ));
                }
                for ending in endings.iter().filter(|_| call != DERIVE) {
                    found.extend(read.iter().map(|p| format!("{p}{ending}")));
                }
                found.extend(read);
            }
        }
    }
    found
}

/// The files that use HKDF anywhere but in `derive_key`, whose callers name the purpose of their key.
pub(super) fn other_derivations(code: &[(&str, String)]) -> Vec<String> {
    let uses = |text: &str| {
        let mut words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
        words.any(|word| matches!(word, "hkdf" | "Hkdf"))
    };
    let outside = |path: &str, text: &str| {
        let define = text
            .split_once("fn derive_key(")
            .filter(|_| path == DEFINED_IN);
        let Some((before, rest)) = define else {
            return uses(text);
        };
        let after = rest.split_once("\n}").map_or(rest, |(_, after)| after);
        uses(&before.replacen("use hkdf::Hkdf;", "", 1)) || uses(after)
    };
    code.iter()
        .filter(|(path, text)| outside(path, text))
        .map(|(path, _)| {
            format!("{path}: HKDF is used outside derive_key, so the purpose of the key is not compared")
        })
        .collect()
}

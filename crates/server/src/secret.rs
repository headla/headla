//! The server secret: `HEADLA_SECRET`, or the random one the project made for itself. It signs
//! nothing directly: keys for access tokens, the SMTP password, two-factor secrets and queued
//! messages are derived from it (HKDF, RFC 5869), each for its own purpose.
//!
//! A value from the environment must be at least 32 bytes (256 bits) of random data, such as
//! 64 hexadecimal characters from `openssl rand -hex 32`: RFC 8725 section 3.5 says that
//! "human-memorizable passwords MUST NOT be directly used as the key to a keyed-MAC algorithm
//! such as HS256", and RFC 7518 section 3.2 asks for a key as long as the hash output. The check
//! cannot prove randomness; it refuses what is clearly not random enough (too short, or made of
//! very few different characters).

/// Shortest secret accepted, in bytes (256 bits).
pub const MIN_BYTES: usize = 32;
/// Fewest different characters a secret must have (a random hex string has 16).
const MIN_DISTINCT: usize = 10;

use headla_core::transport::{host_of, is_local_host};
use headla_secrets::Keyring;

/// Why the secret `value` of the setting `name` is refused, or None when it can be used.
pub fn problem_of(name: &str, value: &str) -> Option<String> {
    if value.len() < MIN_BYTES {
        return Some(format!(
            "{name} has {} bytes; it needs at least {MIN_BYTES}. Make one with: openssl rand -hex 32",
            value.len()
        ));
    }
    let mut seen: Vec<char> = value.chars().collect();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() < MIN_DISTINCT {
        return Some(format!(
            "{name} uses only {} different characters, so it is not random. Make one with: openssl rand -hex 32",
            seen.len()
        ));
    }
    None
}

/// Why `HEADLA_SECRET` is refused, or None when it can be used.
pub fn problem(value: &str) -> Option<String> {
    problem_of("HEADLA_SECRET", value)
}

/// The secrets the operator gave: the current one and the ones it replaced (newest first).
/// `project` stands for the secret the project made for itself and keeps in its database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    pub current: String,
    pub previous: Vec<String>,
}

/// The word that names the project's own secret in `HEADLA_SECRET_PREVIOUS` and the keyring file.
pub const PROJECT: &str = "project";

/// The secrets the operator gave in the environment or in the keyring file; None when there are none.
pub(crate) fn of(cfg: &crate::Config) -> Result<Option<Given>, crate::StartError> {
    let vars = &cfg.secret;
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| e.to_string());
    given(
        vars.secret.as_deref(),
        vars.previous.as_deref(),
        vars.keyring_file.as_deref(),
        &read,
    )
    .map_err(crate::StartError::Secret)
}

/// What the operator gave, or None when no secret was given (the project's own is used).
///
/// * `HEADLA_SECRET` is the current secret and `HEADLA_SECRET_PREVIOUS` the ones it replaced,
///   separated by commas or spaces, newest first;
/// * `HEADLA_KEYRING_FILE` is a file with one secret a line (the first is current, the others
///   previous; blank lines and lines starting with `#` are skipped) and cannot be combined with
///   the two variables.
///
/// Every secret must pass [`problem_of`]; a previous secret may be `project`.
pub fn given(
    secret: Option<&str>,
    previous: Option<&str>,
    keyring_file: Option<&str>,
    read: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Option<Given>, String> {
    let secret = secret.map(str::trim).filter(|v| !v.is_empty());
    let previous = previous.map(str::trim).filter(|v| !v.is_empty());
    let file = keyring_file.map(str::trim).filter(|v| !v.is_empty());
    let (current, older, names): (String, Vec<String>, (&str, &str)) = match (secret, previous, file) {
        (None, None, None) => return Ok(None),
        (_, _, Some(_)) if secret.is_some() || previous.is_some() => {
            return Err("HEADLA_KEYRING_FILE cannot be combined with HEADLA_SECRET or HEADLA_SECRET_PREVIOUS: give the keys one way".into())
        }
        (_, _, Some(path)) => {
            let text = read(path).map_err(|e| format!("HEADLA_KEYRING_FILE {path}: {e}"))?;
            let mut lines = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(String::from);
            let first = lines.next().ok_or_else(|| format!("HEADLA_KEYRING_FILE {path} holds no secret"))?;
            (first, lines.collect(), ("the first secret of HEADLA_KEYRING_FILE", "a later secret of HEADLA_KEYRING_FILE"))
        }
        (None, Some(_), None) => {
            return Err("HEADLA_SECRET_PREVIOUS needs HEADLA_SECRET: the secret that replaced it".into())
        }
        (Some(c), p, None) => (
            c.to_string(),
            p.map(|p| p.split(|ch: char| ch == ',' || ch.is_whitespace()).filter(|v| !v.is_empty()).map(String::from).collect())
                .unwrap_or_default(),
            ("HEADLA_SECRET", "HEADLA_SECRET_PREVIOUS"),
        ),
    };
    if let Some(why) = problem_of(names.0, &current) {
        return Err(why);
    }
    for old in older.iter().filter(|v| v.as_str() != PROJECT) {
        if let Some(why) = problem_of(names.1, old) {
            return Err(why);
        }
    }
    Ok(Some(Given {
        current,
        previous: older,
    }))
}

/// What the operator is told at every start while the secret lies in the database it protects (issue #1503; OWASP ASVS 5.0.0 V13.3.1 and
/// V13.3.2), or None when a secret was given or only this machine reaches the server. Others reach it at the `host` it listens on, or at
/// `public_url` or through one of the `proxies` it believes.
pub fn kept_with_the_data(
    given: Option<&Given>,
    host: &str,
    public_url: &str,
    proxies: &str,
) -> Option<String> {
    let here =
        is_local_host(host) && is_local_host(&host_of(public_url)) && proxies.trim().is_empty();
    (given.is_none() && !here).then(|| {
        "The server secret is kept in the database it protects, so whoever gets a copy of the database can read what is sealed with it \
         and sign in as anyone. Set `HEADLA_SECRET` to a new secret (`openssl rand -hex 32`) and `HEADLA_SECRET_PREVIOUS=project`, restart, \
         run `headla secret rotate` once, then remove `HEADLA_SECRET_PREVIOUS` and restart (see `docs/connections.md`)."
            .to_string()
    })
}

/// The keys to use: the ones the operator gave (`project` standing for the project's own secret) or,
/// when none was given, the project's own alone. A secret given for the current key is never silently
/// replaced by the project's.
pub fn keyring(given: Option<Given>, project: &str) -> Keyring {
    let Some(g) = given else {
        return Keyring::single(project.as_bytes());
    };
    let older: Vec<&[u8]> = g
        .previous
        .iter()
        .map(|v| {
            if v == PROJECT {
                project.as_bytes()
            } else {
                v.as_bytes()
            }
        })
        .collect();
    Keyring::new(g.current.as_bytes(), &older)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "3f9a1c7e5b2d8046a1f3c9e7b5d2a8406c1e9f3a7b5d2c8e4f6a0b1d3c5e7f92";

    #[test]
    fn a_short_secret_is_refused_with_how_to_make_a_good_one() {
        let why = problem("0123456789abcdef").unwrap_or_default();
        assert!(
            why.contains("16 bytes") && why.contains("openssl rand -hex 32"),
            "{why}"
        );
        assert!(problem(&GOOD[..31]).is_some(), "31 bytes");
        assert!(problem(&GOOD[..32]).is_none(), "32 bytes");
        assert!(problem(GOOD).is_none());
    }

    #[test]
    fn a_long_secret_of_a_few_characters_is_refused() {
        assert!(problem(&"a".repeat(64)).is_some());
        assert!(problem(&"abab".repeat(16)).is_some());
    }

    fn no_file(_: &str) -> Result<String, String> {
        Err("no file".into())
    }

    const OLD: &str = "9d1c4e7a2b5f8036c1e9f3a7b5d2c8e4f6a0b1d3c5e7f92a3f9a1c7e5b2d8046";

    #[test]
    fn nothing_given_means_the_project_secret_and_the_current_secret_is_never_replaced() {
        assert_eq!(given(None, None, None, &no_file), Ok(None));
        assert_eq!(
            given(Some(" "), Some(""), None, &no_file),
            Ok(None),
            "empty means not set"
        );
        let project = "p".repeat(64);
        assert_eq!(keyring(None, &project).ids().len(), 1);
        let got = given(Some(GOOD), None, None, &no_file).unwrap_or(None);
        assert_eq!(keyring(got, &project).current().secret(), GOOD.as_bytes());
        assert!(
            given(Some("short"), None, None, &no_file).is_err(),
            "no fallback to the project secret"
        );
    }

    // Closest test: the one above, about which secret is used; this is about what the operator is told of the one in the database.
    #[test]
    fn only_a_server_that_others_can_reach_is_warned_of_the_secret_in_its_database() {
        let local = "http://127.0.0.1:8800";
        let warned = |host: &str, url: &str| kept_with_the_data(None, host, url, "");
        for (host, url) in [
            ("0.0.0.0", local),
            ("::", local),
            ("192.168.1.20", "http://192.168.1.20:8800"),
            // A proxy on this machine hands the requests of other machines on.
            ("127.0.0.1", "https://cms.example.com"),
            // `headla worker` listens nowhere.
            ("", "https://cms.example.com"),
        ] {
            let why = warned(host, url).unwrap_or_default();
            for way in [
                "`HEADLA_SECRET`",
                "`HEADLA_SECRET_PREVIOUS=project`",
                "`headla secret rotate`",
                "docs/connections.md",
            ] {
                assert!(why.contains(way), "{host} {url}: {why}");
            }
        }
        for host in ["127.0.0.1", "localhost", "::1", ""] {
            assert_eq!(warned(host, local), None, "{host}");
            assert_eq!(kept_with_the_data(None, host, local, " "), None, "{host}");
        }
        // A trusted proxy brings other machines, also while `HEADLA_PUBLIC_URL` is not set.
        assert!(kept_with_the_data(None, "127.0.0.1", local, "127.0.0.1").is_some());
        let own = given(Some(GOOD), Some(PROJECT), None, &no_file).unwrap_or(None);
        assert!(own.is_some());
        let url = "https://cms.example.com";
        assert_eq!(
            kept_with_the_data(own.as_ref(), "0.0.0.0", url, "10.0.0.1"),
            None
        );
    }

    #[test]
    fn previous_secrets_follow_the_current_one_and_project_names_the_databases_own() {
        let g = given(Some(GOOD), Some(&format!("{OLD}, project")), None, &no_file).unwrap_or(None);
        let project = format!("{}{}", "q".repeat(32), "r".repeat(32));
        let ring = keyring(g, &project);
        assert_eq!(ring.all().len(), 3);
        assert_eq!(ring.previous()[0].secret(), OLD.as_bytes());
        assert_eq!(ring.previous()[1].secret(), project.as_bytes());
        let why = given(Some(GOOD), Some("weak"), None, &no_file).unwrap_err();
        assert!(
            why.contains("HEADLA_SECRET_PREVIOUS") && why.contains("4 bytes"),
            "{why}"
        );
        let why = given(None, Some(OLD), None, &no_file).unwrap_err();
        assert!(why.contains("needs HEADLA_SECRET"), "{why}");
    }

    #[test]
    fn a_keyring_file_gives_the_keys_one_to_a_line_and_cannot_be_mixed_with_the_variables() {
        let file = |_: &str| Ok(format!("# newest first\n\n{GOOD}\n  {OLD}  \nproject\n"));
        let g = given(None, None, Some("/etc/headla/keys"), &file).unwrap_or(None);
        assert_eq!(g.as_ref().map(|g| g.previous.len()), Some(2));
        assert_eq!(g.map(|g| g.current), Some(GOOD.to_string()));
        let mixed = given(Some(GOOD), None, Some("/etc/headla/keys"), &file).unwrap_err();
        assert!(
            mixed.contains("HEADLA_KEYRING_FILE") && mixed.contains("cannot be combined"),
            "{mixed}"
        );
        let empty = given(None, None, Some("k"), &|_| Ok("# nothing\n".to_string())).unwrap_err();
        assert!(empty.contains("holds no secret"), "{empty}");
        let weak = given(None, None, Some("k"), &|_| Ok("short\n".to_string())).unwrap_err();
        assert!(
            weak.contains("first secret of HEADLA_KEYRING_FILE"),
            "{weak}"
        );
        let missing = given(None, None, Some("/nope"), &no_file).unwrap_err();
        assert!(missing.contains("/nope"), "{missing}");
    }
}

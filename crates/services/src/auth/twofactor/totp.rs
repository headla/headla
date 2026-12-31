//! TOTP (RFC 6238) with the `totp-rs` crate: a secret in base32, the `otpauth://` link, the QR
//! code as an SVG and a check of a typed code. Codes have six digits and last 30 seconds; the
//! check accepts only the current step, so a code is valid for 30 seconds at most (OWASP ASVS
//! 5.0.0 V6.5.5; RFC 6238 section 5.2 only says a verifier "SHOULD" allow a delay window, and
//! the person can type the next code a moment later). It returns the step it matched, so the
//! caller can refuse a step that was already used (a time-based code works once, V6.5.1).

use headla_core::{ApiError, ApiResult};
use qrcode::render::svg;
use qrcode::QrCode;
use totp_rs::{Builder, Secret, Totp};

/// Seconds a code lasts.
pub const STEP_SECS: u64 = 30;
/// Steps before and after the current one that are still accepted: none, so that a code
/// lives for 30 seconds at most.
const SKEW: u16 = 0;

/// What the setup page shows: the key to type, the link authenticator apps read, and the QR
/// code of that link.
#[derive(Clone, PartialEq, Eq)]
pub struct Enrollment {
    pub secret: String,
    pub uri: String,
    pub qr_svg: String,
}

// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
crate::redacted_debug!(Enrollment: secret => hidden, uri => hidden, qr_svg => hidden);

/// A new random secret (160 bits) as base32.
pub fn new_secret() -> String {
    Secret::generate().to_base32()
}

fn totp(secret: &str, issuer: &str, account: &str) -> ApiResult<Totp> {
    let secret = Secret::try_from_base32(secret)
        .map_err(|e| ApiError::internal(format!("bad two-factor secret: {e}")))?;
    // A colon is not allowed in these parts of the link.
    let clean = |s: &str| s.replace(':', " ");
    Builder::new()
        .with_secret(secret)
        .with_skew(SKEW)
        .with_step_duration(STEP_SECS)
        .with_issuer(Some(clean(issuer)))
        .with_account_name(clean(account))
        .build()
        .map_err(|e| ApiError::internal(format!("bad two-factor settings: {e}")))
}

/// The setup data for `secret`: `issuer` is the project's name, `account` the person's email.
pub fn enrollment(secret: &str, issuer: &str, account: &str) -> ApiResult<Enrollment> {
    let uri = totp(secret, issuer, account)?
        .to_url()
        .map_err(|e| ApiError::internal(format!("no otpauth link: {e}")))?;
    let code =
        QrCode::new(uri.as_bytes()).map_err(|e| ApiError::internal(format!("no QR code: {e}")))?;
    let qr_svg = code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build();
    Ok(Enrollment {
        secret: secret.to_string(),
        uri,
        qr_svg,
    })
}

/// A typed code without spaces and dashes ("123 456" and "123-456" are fine).
pub fn clean_code(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect()
}

/// Whether `typed` looks like an authenticator code (six digits) and not a recovery code.
pub fn looks_like_totp(typed: &str) -> bool {
    let c = clean_code(typed);
    c.len() == 6 && c.chars().all(|d| d.is_ascii_digit())
}

/// The step `typed` is the code of at time `now` (seconds): the step `now` is in.
pub fn check(secret: &str, typed: &str, now: u64) -> Option<i64> {
    let t = totp(secret, "Headla", "check").ok()?;
    let step = t.check(&clean_code(typed), now)?;
    i64::try_from(step).ok()
}

/// The code for a moment (tests, and the self-test, which plays the authenticator app).
pub fn code_at(secret: &str, now: u64) -> Option<String> {
    let t = totp(secret, "Headla", "check").ok()?;
    Some(t.generate(now).to_string())
}

/// The code of the current step, for tests and the self-test (they play the authenticator app).
/// When fewer than three seconds of the step are left it waits for the next one, so the code
/// cannot run out before it is used.
pub async fn current_code(secret: &str) -> Option<String> {
    let left = STEP_SECS - crate::shared::clock::now_secs() % STEP_SECS;
    if left <= 3 {
        tokio::time::sleep(std::time::Duration::from_secs(left)).await;
    }
    code_at(secret, crate::shared::clock::now_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 bytes, "12345678901234567890" in base32 (the RFC 6238 test secret).
    const SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
    const T: u64 = 1_700_000_010;

    fn step(t: u64) -> i64 {
        i64::try_from(t / STEP_SECS).unwrap_or(0)
    }

    #[test]
    fn the_current_code_is_accepted_and_names_its_step() {
        let code = code_at(SECRET, T).unwrap_or_default();
        assert_eq!(code.len(), 6);
        assert_eq!(check(SECRET, &code, T), Some(step(T)));
    }

    /// RFC 4226 Appendix D: the HOTP values of the secret "12345678901234567890" for the
    /// counters 0 to 9. TOTP (RFC 6238 section 1.2) is HOTP with the counter `time / step`, so
    /// the code of the moment `counter * 30` seconds must be the HOTP value of that counter.
    #[test]
    fn codes_match_the_rfc_4226_hotp_test_vectors() {
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, want) in expected.iter().enumerate() {
            let at = counter as u64 * STEP_SECS;
            assert_eq!(
                code_at(SECRET, at).as_deref(),
                Some(*want),
                "counter {counter}"
            );
            // The whole 30 seconds of a step give the same code.
            assert_eq!(
                code_at(SECRET, at + 29).as_deref(),
                Some(*want),
                "counter {counter} + 29 s"
            );
        }
    }

    #[test]
    fn a_code_lives_for_its_own_30_seconds_and_no_longer() {
        // ASVS 5.0.0 V6.5.5: a TOTP code has a lifetime of 30 seconds at most.
        let code = code_at(SECRET, T).unwrap_or_default();
        let start = T - T % STEP_SECS;
        assert_eq!(
            check(SECRET, &code, start),
            Some(step(T)),
            "first second of its step"
        );
        assert_eq!(
            check(SECRET, &code, start + STEP_SECS - 1),
            Some(step(T)),
            "last second"
        );
        assert_eq!(
            check(SECRET, &code, start + STEP_SECS),
            None,
            "the next step"
        );
        assert_eq!(check(SECRET, &code, start - 1), None, "the step before");
        assert_eq!(check(SECRET, &code, T + 90), None);
    }

    #[test]
    fn a_wrong_or_malformed_code_is_refused() {
        let good = code_at(SECRET, T).unwrap_or_default();
        let wrong = if good == "000000" { "000001" } else { "000000" };
        assert_eq!(check(SECRET, wrong, T), None);
        for bad in ["", "12345", "1234567", "abcdef", "12 34"] {
            assert_eq!(check(SECRET, bad, T), None, "{bad}");
        }
    }

    #[test]
    fn spaces_and_dashes_in_a_typed_code_are_ignored() {
        let code = code_at(SECRET, T).unwrap_or_default();
        let spaced = format!("{} {}", &code[..3], &code[3..]);
        let dashed = format!("{}-{}", &code[..3], &code[3..]);
        assert_eq!(check(SECRET, &spaced, T), Some(step(T)));
        assert_eq!(check(SECRET, &dashed, T), Some(step(T)));
        assert!(looks_like_totp(&spaced));
        assert!(!looks_like_totp("abcd-efgh-jklm"));
    }

    #[test]
    fn the_enrollment_has_the_key_the_link_and_a_qr_code() {
        let e = enrollment(SECRET, "Headla: Demo", "ann@example.com").ok();
        let e = e.unwrap_or_else(|| Enrollment {
            secret: String::new(),
            uri: String::new(),
            qr_svg: String::new(),
        });
        assert_eq!(e.secret, SECRET);
        assert!(e.uri.starts_with("otpauth://totp/"), "{}", e.uri);
        assert!(e.uri.contains(&format!("secret={SECRET}")), "{}", e.uri);
        assert!(e.uri.contains("issuer=Headla"), "{}", e.uri);
        assert!(e.qr_svg.starts_with("<?xml") || e.qr_svg.contains("<svg"));
    }

    /// ASVS 5.0.0 V1.2.1 and V3.2.2: the one piece of HTML the admin sets from a string is this
    /// picture, so it holds drawing elements only and none of the text it was made from, whatever the
    /// issuer or the account says.
    #[test]
    fn the_qr_picture_is_drawing_only_and_holds_none_of_the_text_it_encodes() {
        let hostile = "<script>alert(1)</script>\"onload=\"x";
        let e = enrollment(SECRET, hostile, hostile).unwrap_or_else(|_| Enrollment {
            secret: String::new(),
            uri: String::new(),
            qr_svg: String::new(),
        });
        let svg = e.qr_svg.to_lowercase();
        assert!(svg.contains("<svg"), "{svg}");
        for bad in [
            "<script",
            "javascript:",
            "onload",
            "onerror",
            "foreignobject",
            "alert(1)",
            SECRET.to_lowercase().as_str(),
        ] {
            assert!(!svg.contains(bad), "the picture holds {bad}");
        }
        let tags: std::collections::BTreeSet<&str> = svg
            .split('<')
            .skip(1)
            .filter_map(|t| {
                t.split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                    .next()
            })
            .filter(|t| !t.is_empty() && !t.starts_with('?') && !t.starts_with('!'))
            .collect();
        assert!(
            tags.iter()
                .all(|t| ["svg", "path", "rect", "g", "title", "desc", "defs"].contains(t)),
            "{tags:?}"
        );
    }

    #[test]
    fn new_secrets_are_long_and_different() {
        let (a, b) = (new_secret(), new_secret());
        assert!(a.len() >= 32 && a != b, "{a} {b}");
        assert!(enrollment(&a, "P", "x@example.com").is_ok());
    }

    /// RFC 6238, Appendix B (SHA-1 rows). The RFC lists 8-digit codes; a 6-digit
    /// code is the same value modulo 10^6 (RFC 4226, section 5.3), i.e. its last 6 digits.
    #[test]
    fn codes_match_the_rfc_6238_test_vectors() {
        let vectors: [(u64, &str); 6] = [
            (59, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ];
        for (time, rfc) in vectors {
            let expected = &rfc[rfc.len() - 6..];
            assert_eq!(
                code_at(SECRET, time).as_deref(),
                Some(expected),
                "T = {time}"
            );
        }
    }
}

//! Email addresses as the mail crate sends to them. An address is checked with `lettre::Address`,
//! the parser the SMTP transport uses for the recipient, so what is stored can be sent to
//! (RFC 5322 section 3.4.1 `addr-spec`; OWASP ASVS 5.0.0 V2.2.1, V1.3.11), plus the limits of
//! RFC 5321 section 4.5.3.1: the local part (before the last `@`) is at most 64 octets and the
//! whole address at most 254 (a path of 256 octets includes the angle brackets).
//!
//! Control characters (CR, LF, tab, NUL …) never pass, so an address cannot inject a header into
//! a message. The address is stored in lower case as a whole. RFC 5321 section 2.4 says the local
//! part is case-sensitive, but a server that treats `Ann@` and `ann@` as two people is rare and
//! lower case keeps one person to one account; the domain is case-insensitive anyway.

use lettre::Address;

/// Longest address in octets (RFC 5321 section 4.5.3.1.3, path of 256 minus the brackets).
pub const MAX_ADDRESS_LEN: usize = 254;
/// Longest local part in octets (RFC 5321 section 4.5.3.1.1).
pub const MAX_LOCAL_LEN: usize = 64;

/// The address as it is stored: trimmed, lower case and valid; or what is wrong with it, in words
/// for the person.
pub fn normalize(email: &str) -> Result<String, String> {
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        return Err("Enter an email address.".into());
    }
    if email.chars().any(char::is_control) {
        return Err("An email address cannot contain control characters or line breaks.".into());
    }
    if email.len() > MAX_ADDRESS_LEN {
        return Err(format!(
            "An email address can have at most {MAX_ADDRESS_LEN} characters."
        ));
    }
    let local = email.rsplit_once('@').map_or("", |(local, _)| local);
    if local.len() > MAX_LOCAL_LEN {
        return Err(format!(
            "The part before the @ can have at most {MAX_LOCAL_LEN} characters."
        ));
    }
    email
        .parse::<Address>()
        .map(|_| email.clone())
        .map_err(|_| "This is not a valid email address (for example name@example.com).".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_address_is_trimmed_and_lower_cased_and_a_tag_and_a_subdomain_pass() {
        assert_eq!(
            normalize(" Ann@Example.COM ").as_deref(),
            Ok("ann@example.com")
        );
        assert_eq!(
            normalize("ann+news.2026@mail.eu.example.com").as_deref(),
            Ok("ann+news.2026@mail.eu.example.com")
        );
    }

    #[test]
    fn what_is_not_an_addr_spec_is_refused() {
        for bad in [
            "a b@c",
            "x@",
            "@@",
            "@",
            "nobody",
            "a@b@c.com",
            "@example.com",
            ".a@b.com",
            "a..b@c.com",
            "a@",
            "a@b c.com",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
        assert_eq!(normalize("  ").unwrap_err(), "Enter an email address.");
    }

    #[test]
    fn control_characters_never_pass() {
        for bad in [
            "a@example.com\r\nBcc: x@y.z",
            "a@exam\nple.com",
            "a\t@example.com",
            "a\u{0}@example.com",
            "a@exa\u{7f}mple.com",
        ] {
            let why = normalize(bad).unwrap_err();
            assert!(why.contains("control characters"), "{bad:?}: {why}");
        }
    }

    #[test]
    fn the_length_limits_of_rfc_5321_hold() {
        let local = |n: usize| "a".repeat(n);
        assert!(normalize(&format!("{}@example.com", local(64))).is_ok());
        let why = normalize(&format!("{}@example.com", local(65))).unwrap_err();
        assert!(why.contains("before the @"), "{why}");
        // 254 characters pass, 255 do not (labels of at most 63 characters).
        let domain = |total: usize| {
            let mut d = String::new();
            while d.len() + 64 < total {
                d.push_str(&"b".repeat(63));
                d.push('.');
            }
            d.push_str(&"c".repeat(total - d.len() - 4));
            d.push_str(".com");
            d
        };
        let at = |len: usize| format!("a@{}", domain(len - 2));
        assert_eq!(at(254).len(), 254);
        assert!(
            normalize(&at(254)).is_ok(),
            "{}",
            normalize(&at(254)).unwrap_err()
        );
        let why = normalize(&at(255)).unwrap_err();
        assert!(why.contains("at most 254"), "{why}");
    }
}

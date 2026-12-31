//! The check of a web address that an operator gives as a setting (issue #1317): a scheme, a host and perhaps a port and a path. Headla
//! puts its own paths behind such an address, so it has no query and no fragment. Pure code: it reads text, it opens no connection.

use super::origins::host_and_port;

/// What is wrong with `text` as a web address, or None. The words follow the name of the setting and never repeat the value, which may
/// hold a password.
pub fn web_address_fault(text: &str) -> Option<&'static str> {
    check(text).err()
}

fn check(text: &str) -> Result<(), &'static str> {
    let rest = text
        .split_once("://")
        .filter(|(scheme, _)| ["https", "http"].contains(&scheme.to_ascii_lowercase().as_str()))
        .map(|(_, rest)| rest)
        .ok_or("does not start with https:// or http://")?;
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    if authority.contains('@') {
        return Err("has a user name or a password in it");
    }
    host_and_port(&authority.to_ascii_lowercase())?;
    if path.contains(['?', '#']) {
        return Err("has a query or a fragment");
    }
    if !path.chars().all(stands_in_a_path) || !escapes_are_whole(path) {
        return Err("has a path with a character that has to be written as % and two hexadecimal digits (a % itself as %25)");
    }
    Ok(())
}

/// The characters of a path (RFC 3986 section 3.3), with the `/` between its parts and the `%` of an escape.
fn stands_in_a_path(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~!$&'()*+,;=:@/%".contains(c)
}

/// Whether two hexadecimal digits follow each `%` (RFC 3986 section 2.1).
fn escapes_are_whole(path: &str) -> bool {
    path.split('%').skip(1).all(|after| {
        let digits = after.as_bytes().get(..2);
        digits.is_some_and(|d| d.iter().all(u8::is_ascii_hexdigit))
    })
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;

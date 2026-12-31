//! Whether the address this admin is open at is the address the providers send people back to (issue #263). The redirect address of
//! a provider is the public address of the project; when the admin is open at another address, its card warns, so no one signs in
//! at a page the provider will not return to.

/// The origin (`https://host:port`) of an address: the part before its path, without the default port of its scheme (`:443` for
/// https, `:80` for http), as the browser's `location.origin` writes it (issue #433).
pub fn origin_of(url: &str) -> &str {
    let Some(scheme) = url.find("://") else {
        return url;
    };
    let rest = &url[scheme + 3..];
    let origin = &url[..scheme + 3 + rest.find('/').unwrap_or(rest.len())];
    let default = if url[..scheme].eq_ignore_ascii_case("https") {
        ":443"
    } else if url[..scheme].eq_ignore_ascii_case("http") {
        ":80"
    } else {
        return origin;
    };
    origin.strip_suffix(default).unwrap_or(origin)
}

/// The address in pieces for the screen: the scheme with its `//` is one piece, and every other piece ends at a slash, so the
/// address can only break after a `/` (never inside a word such as `callback`).
pub fn segments(url: &str) -> Vec<&str> {
    match url.find("://") {
        Some(scheme) => {
            let cut = scheme + 3;
            let mut pieces = vec![&url[..cut]];
            pieces.extend(url[cut..].split_inclusive('/'));
            pieces.retain(|p| !p.is_empty());
            pieces
        }
        None => url.split_inclusive('/').collect(),
    }
}

/// True when the redirect address is at another origin than the page the admin is open at.
pub fn differs(page_origin: &str, redirect: &str) -> bool {
    let page = origin_of(page_origin.trim_end_matches('/'));
    !page.is_empty() && !origin_of(redirect).eq_ignore_ascii_case(page)
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;

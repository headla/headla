//! A readable name for a browser or app from its `User-Agent` header: "Firefox on Linux".
//! Used on the list of sessions. The check is simple and on purpose not exact: the header
//! is only a hint, and an unknown one is shown as "Unknown browser".

/// The browser or tool named in the header.
fn browser(ua: &str) -> &'static str {
    // Order matters: most browsers also say "Safari", Chrome-based ones say "Chrome".
    let table = [
        ("Edg/", "Edge"),
        ("EdgA/", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Chromium/", "Chromium"),
        ("Safari/", "Safari"),
        ("curl/", "curl"),
        ("python-requests", "Python"),
        ("Go-http-client", "Go"),
    ];
    table
        .iter()
        .find(|(needle, _)| ua.contains(needle))
        .map_or("Unknown browser", |(_, name)| name)
}

/// The operating system named in the header.
fn system(ua: &str) -> Option<&'static str> {
    // "iPhone" and "Android" first: their headers also say "Mac OS X" or "Linux".
    let table = [
        ("iPhone", "iOS"),
        ("iPad", "iPadOS"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS X", "macOS"),
        ("Macintosh", "macOS"),
        ("CrOS", "ChromeOS"),
        ("Linux", "Linux"),
        ("X11", "Linux"),
    ];
    table
        .iter()
        .find(|(needle, _)| ua.contains(needle))
        .map(|(_, name)| *name)
}

/// "Chrome on macOS", "curl", or "Unknown browser" for an empty header.
pub fn device_name(user_agent: &str) -> String {
    let ua = user_agent.trim();
    if ua.is_empty() {
        return "Unknown browser".into();
    }
    match system(ua) {
        Some(os) => format!("{} on {os}", browser(ua)),
        None => browser(ua).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_known_browsers_are_named_with_their_system() {
        let cases = [
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36", "Chrome on macOS"),
            ("Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0", "Firefox on Linux"),
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36 Edg/124.0.0.0", "Edge on Windows"),
            ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1", "Safari on iOS"),
            ("Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Mobile Safari/537.36", "Chrome on Android"),
            ("curl/8.4.0", "curl"),
        ];
        for (ua, want) in cases {
            assert_eq!(device_name(ua), want, "{ua}");
        }
    }

    #[test]
    fn an_empty_or_strange_header_is_unknown() {
        assert_eq!(device_name(""), "Unknown browser");
        assert_eq!(device_name("   "), "Unknown browser");
        assert_eq!(device_name("MyApp/1.0"), "Unknown browser");
    }
}

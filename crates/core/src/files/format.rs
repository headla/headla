//! The format of a transformed picture as a query asks for it (issue #287): a name (`format=webp`, or `auto`), checked here only for its
//! spelling (which names are known is the registry of picture codecs in `headla-services`), the `quality` of the answer, and whether a
//! browser's `Accept` header names a type (`format=auto` answers a type only to a browser that names it).

/// The quality of an answer when the query names none.
pub const DEFAULT_QUALITY: u8 = 80;

/// The name `format=auto` uses: the best format the browser accepts, else the picture's own.
pub const AUTO: &str = "auto";

/// A format name as a query writes it: 1 to 16 lowercase letters or digits.
pub fn name(text: &str) -> Result<String, String> {
    let ok = (1..=16).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    ok.then(|| text.to_string())
        .ok_or_else(|| "format has to be the name of a picture format, or auto.".into())
}

/// The quality a query names: a whole number from 1 to 100.
pub fn quality(text: &str) -> Result<u8, String> {
    text.parse::<u8>()
        .ok()
        .filter(|q| (1..=100).contains(q))
        .ok_or_else(|| "quality has to be a whole number from 1 to 100.".into())
}

/// Does this `Accept` header name `media` (`image/webp`) itself, with a weight above zero? A family (`image/*`) or `*/*` is not enough:
/// browsers that cannot draw a WebP send those too.
pub fn accepts(accept: &str, media: &str) -> bool {
    // The weight of every item that names the type: true when it is above zero.
    let mut named = accept.split(',').filter_map(|item| {
        let mut parts = item.split(';').map(|p| p.trim().to_ascii_lowercase());
        parts.next().filter(|name| name == media)?;
        let refused = parts.any(|p| {
            p.strip_prefix("q=")
                .and_then(|q| q.parse::<f64>().ok())
                .is_some_and(|q| q <= 0.0)
        });
        Some(!refused)
    });
    named.next().is_some_and(|first| first && named.all(|n| n))
}

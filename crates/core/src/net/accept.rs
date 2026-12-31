//! The weights of a header that lists what a client accepts (`Accept`, `Accept-Language`; RFC 9110, section 12.4.2).

/// A weight as RFC 9110 (section 12.4.2) writes it: 0 to 1 with at most three decimals; None for anything else.
pub fn qvalue(q: &str) -> Option<f32> {
    let (whole, decimals) = q.split_once('.').unwrap_or((q, ""));
    let digits = decimals.len() <= 3 && decimals.bytes().all(|b| b.is_ascii_digit());
    let in_range = match whole {
        "0" => true,
        "1" => decimals.bytes().all(|b| b == b'0'),
        _ => false,
    };
    (digits && in_range).then(|| q.parse().ok()).flatten()
}

/// How much `accept` wants the media type `media`, which it has to name (`*/*` names none): the highest weight it gives it, 1 when it
/// gives none, and 0 when it does not name the type, refuses it (`q=0`) or writes a weight that is none.
pub fn weight_of(accept: &str, media: &str) -> f32 {
    accept
        .split(',')
        .filter_map(|item| {
            let mut parts = item.split(';').map(str::trim);
            parts.next().filter(|n| n.eq_ignore_ascii_case(media))?;
            let weight = parts.find_map(|p| p.strip_prefix("q=").or(p.strip_prefix("Q=")));
            weight.map_or(Some(1.0), qvalue)
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "accept_tests.rs"]
mod tests;

//! The texts that a request says of itself and that Headla stores: its id and the name of the program that sent it. Whoever sends a request
//! chooses both, a visitor too, so each has a largest length, and this is the one place that says it (issue #1860).

/// The longest id of a request (`x-request-id`).
pub const MAX_REQUEST_ID_LEN: usize = 64;

/// The most characters that are kept of the name of a program (`User-Agent`).
pub const MAX_AGENT_LEN: usize = 300;

/// May `text` be the id of a request? It has 1 to [`MAX_REQUEST_ID_LEN`] characters of `A-Z a-z 0-9 . _ -`.
pub fn is_request_id(text: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
    (1..=MAX_REQUEST_ID_LEN).contains(&text.len()) && text.bytes().all(fits)
}

/// What is kept of the id of a request: a second guard, for an id that did not pass [`is_request_id`].
pub fn kept_request_id(id: &str) -> String {
    id.chars().take(MAX_REQUEST_ID_LEN).collect()
}

/// What is kept of the name of a program.
pub fn kept_agent(agent: &str) -> String {
    agent.chars().take(MAX_AGENT_LEN).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `an_id_of_the_client_is_kept_only_when_it_has_the_form_of_one` of `headla-api`, which sends ids as headers; a header
    // cannot hold a line break, and this rule has to refuse one too.
    #[test]
    fn an_id_has_1_to_64_characters_of_a_short_list() {
        for good in ["a", "Z", "0", "a.b_c-9", &"x".repeat(64)] {
            assert!(is_request_id(good), "{good}");
        }
        let over = "x".repeat(65);
        for bad in ["", "a b", "a\nb", "a\r\nb", "a/b", "a:b", "\u{e9}", &over] {
            assert!(!is_request_id(bad), "{bad:?}");
        }
    }
}

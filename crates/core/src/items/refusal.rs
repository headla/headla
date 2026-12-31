//! How a refusal repeats a text that a client sent: cut, because the text may come from a body of many megabytes and the refusal goes
//! back in the answer (issues #1685, #1705, #1713 and #1794). Every message that quotes such a text does it through this module;
//! `crates/arch/tests/sent_texts.rs` finds one that does not.

/// The most characters of a sent text that a refusal repeats: every key of a field fits, and the text may come from a body of many megabytes.
pub(crate) const TOLD_CHARS: usize = 64;

/// The most choices, or names, that a refusal lists (issue #1754): a field may have a million.
const TOLD_CHOICES: usize = 20;

/// The `text` a client sent as a refusal repeats it: whole, or its first [`TOLD_CHARS`] characters and `…`.
pub fn told(text: &str) -> String {
    told_within(text, TOLD_CHARS)
}

/// The `text` as [`told`] says it, cut after `most` characters.
pub(crate) fn told_within(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// The choices a value may have, in a list, each as [`told`] says it: a new field can come with a default that is none of its own choices.
/// Of more than [`TOLD_CHOICES`] it lists the first ones and says how many more there are.
pub fn told_each(texts: &[String]) -> String {
    listed(texts, told)
}

/// The names of stored things (roles, policies) in a list, each in quotes, cut and counted as [`told_each`] does it: such a name has no
/// limit of its own (issue #1794).
pub fn told_names<T: AsRef<str>>(names: &[T]) -> String {
    listed(names, |name| format!("\"{}\"", told(name)))
}

/// The first [`TOLD_CHOICES`] of `texts`, each as `say` says it, and how many more there are.
fn listed<T: AsRef<str>>(texts: &[T], say: impl Fn(&str) -> String) -> String {
    let first = texts.iter().take(TOLD_CHOICES);
    let list: Vec<String> = first.map(|text| say(text.as_ref())).collect();
    let list = list.join(", ");
    match texts.len().saturating_sub(TOLD_CHOICES) {
        0 => list,
        more => format!("{list} and {more} more"),
    }
}

/// What is wrong with JSON of the wrong shape, with the text of the client in it cut as [`told`] cuts it (issue #1685): the JSON library
/// repeats a wrong text, field or variant in full. That text stands in the first quotes. The library writes `expected` after them, so
/// they end at the last quote before that word, whatever the text holds; an error of our own types ends them at its last quote.
pub fn shape_refusal(e: &serde_json::Error) -> String {
    let said = e.to_string();
    let Some(open) = said.find(['"', '`']) else {
        return said;
    };
    let (before, rest) = said.split_at(open + 1);
    let quote = &before[open..];
    let of_library = said.starts_with("invalid ") || said.starts_with("unknown ");
    let expected = of_library.then(|| rest.rfind(&format!("{quote}, expected ")));
    match expected.flatten().or_else(|| rest.rfind(quote)) {
        Some(end) => format!("{before}{}{}", told(&rest[..end]), &rest[end..]),
        None => said,
    }
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;

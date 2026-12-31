//! A sentence of the server with its commands and names shown as code (issue #1503): what the server marks with backticks, as it does in the
//! terminal, is in the code font here and the marks are gone.

use dioxus::prelude::*;

/// The parts of `text` in order, each with whether it is code. A mark without a second one is a character like any other.
fn parts(text: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((before, (code, after))) = rest
        .split_once('`')
        .and_then(|(before, after)| Some((before, after.split_once('`')?)))
    {
        out.extend([(false, before.to_string()), (true, code.to_string())]);
        rest = after;
    }
    out.push((false, rest.to_string()));
    out.retain(|(_, words)| !words.is_empty());
    out
}

#[component]
pub fn CodeWords(text: String) -> Element {
    rsx! {
        for (is_code, words) in parts(&text) {
            if is_code {
                code { "{words}" }
            } else {
                "{words}"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: those of the markdown view, which read a whole document with blocks and links; this is one plain sentence.
    #[test]
    fn what_stands_between_two_marks_is_code_and_a_single_mark_is_text() {
        let read = |text: &str| -> String {
            let shown = parts(text).into_iter();
            shown
                .map(|(code, w)| if code { format!("<{w}>") } else { w })
                .collect()
        };
        assert_eq!(
            read("Run `a b` once, then `c`."),
            "Run <a b> once, then <c>."
        );
        assert_eq!(read("`a``b`"), "<a><b>");
        assert_eq!(read("no code"), "no code");
        assert_eq!(read("a ` b"), "a ` b");
        assert_eq!(read("`a` and ` b"), "<a> and ` b");
        assert_eq!(parts("`a`").len(), 1, "no empty parts");
        assert!(parts("").is_empty());
    }
}

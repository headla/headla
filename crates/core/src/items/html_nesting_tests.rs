//! Tests of what may stand in what in rich text: what ends early, what stays nested, and the formatting that goes on.

use super::*;

/// HTML says what may stand in what, and a browser that reads anything else moves it (HTML Standard, 13.2.6.4.7 "in body"). The expected
/// values are what a browser shows. Closest existing test: `what_is_on_the_list_stays_and_is_closed`, which is about elements left open and
/// stays as it is, because this is a rule of its own with a line for each element it names. The self-test step `rich-text-browser` compares
/// every element in every other one with a real browser.
#[test]
fn an_element_that_cannot_stand_where_it_is_ends_what_is_open_first() {
    for block in ["ul", "ol", "h2", "h3", "h4", "blockquote", "pre", "p"] {
        assert_eq!(
            sanitize_html(&format!("<p>a<b>b<{block}>c</{block}>d</p>")),
            format!("<p>a<b>b</b></p><{block}><b>c</b></{block}><b>d</b>"),
            "a paragraph holds no block, and the bold goes on"
        );
    }
    assert_eq!(sanitize_html("<p>a<hr>b</p>"), "<p>a</p><hr>b");
    assert_eq!(sanitize_html("<p>a<li>b"), "<p>a</p><li>b</li>");
    let link = "<a rel=\"noopener noreferrer\">";
    assert_eq!(
        sanitize_html("<a>a<b>b<a>c</a>d"),
        format!("{link}a<b>b</b></a><b>{link}c</a>d</b>"),
        "a link holds no link, however deep"
    );
    assert_eq!(
        sanitize_html("<h2>a<h3>b</h3>"),
        "<h2>a</h2><h3>b</h3>",
        "a heading ends the heading it stands in"
    );
    assert_eq!(
        sanitize_html("<ul><li>a<li><p><b>b<li>c</ul>"),
        "<ul><li>a</li><li><p><b>b</b></p></li><li><b>c</b></li></ul>",
        "an entry of a list ends the one before it"
    );
    let full = "<b>".repeat(DEPTH - 1);
    assert_eq!(
        sanitize_html(&format!("{full}<p>a<p>b")),
        format!("{full}<p>a</p><p>b</p>{}", "</b>".repeat(DEPTH - 1)),
        "what ends makes room at the deepest level"
    );
}

/// The other side of the test above: what a browser leaves where it is stays there.
#[test]
fn elements_that_may_stand_in_each_other_stay_nested() {
    let link = "<a rel=\"noopener noreferrer\">";
    for same in [
        "<ul><li>a<ul><li>b</li></ul></li></ul>".to_string(),
        "<ol><li>a<ol><li>b</li></ol></li></ol>".to_string(),
        "<li><blockquote><li>a</li></blockquote></li>".to_string(),
        "<li><pre><li>a</li></pre></li>".to_string(),
        "<li><h2><li>a</li></h2></li>".to_string(),
        "<li><h3><li>a</li></h3></li>".to_string(),
        "<li><h4><li>a</li></h4></li>".to_string(),
        "<h2><b><h3>a</h3></b></h2>".to_string(),
        "<blockquote><p>a</p><h2>b</h2><pre>c</pre><hr></blockquote>".to_string(),
        "<p>a<br><b><i>b</i></b><code>c</code></p>".to_string(),
        format!("{link}<h2>a</h2></a>{link}b</a>"),
    ] {
        assert_eq!(sanitize_html(&same), same);
    }
}

/// A browser goes on with bold, italics and their relatives when the element around them ends early, until their own end tag. Closest
/// existing test: `an_element_that_cannot_stand_where_it_is_ends_what_is_open_first`, which has one element of formatting and is about
/// what ends; this one is about what goes on, and where that stops.
#[test]
fn formatting_goes_on_after_the_element_it_stood_in_has_ended() {
    for name in ["b", "strong", "em", "i", "u", "s", "code"] {
        assert_eq!(
            sanitize_html(&format!("<p><{name}>a<ul><li>b</li></ul>c</{name}>d</p>")),
            format!(
                "<p><{name}>a</{name}></p><ul><li><{name}>b</{name}></li></ul><{name}>c</{name}>d"
            )
        );
    }
    for (typed, written) in [
        // In the order it had, and only what has no end tag of its own.
        (
            "<p><b><i>a<u>b</u><h2>c</b>d",
            "<p><b><i>a<u>b</u></i></b></p><h2><b><i>c</i></b><i>d</i></h2>",
        ),
        // Twice the same is once.
        ("<p><b>a<b>b<p>c", "<p><b>a<b>b</b></b></p><p><b>c</b></p>"),
        // An end tag before the next word: there is nothing left to go on with, and the bold around it stays.
        ("<b><p><b>a<p></b>b", "<b><p><b>a</b></p><p>b</p></b>"),
        // A gap between two elements, or an element without words, is no word.
        (
            "<p><b>a<ul>\n<li>\t<li>b",
            "<p><b>a</b></p><ul>\n<li>\t</li><li><b>b</b></li></ul>",
        ),
        ("<p><b>a<hr>", "<p><b>a</b></p><hr>"),
        // An entity and a `<` that is no tag are words, and an element in a line goes into the formatting.
        ("<p><b>a<p>&amp;", "<p><b>a</b></p><p><b>&amp;</b></p>"),
        ("<p><b>a<p>& b", "<p><b>a</b></p><p><b>&amp; b</b></p>"),
        ("<p><b>a<p>< b", "<p><b>a</b></p><p><b>&lt; b</b></p>"),
        (
            "<p><b>a<p><del>b",
            "<p><b>a</b></p><p><b><del>b</del></b></p>",
        ),
        // Struck text and a link end for good.
        ("<p><del>a<p>b", "<p><del>a</del></p><p>b</p>"),
        (
            "<p><a>a<p>b",
            "<p><a rel=\"noopener noreferrer\">a</a></p><p>b</p>",
        ),
        // Formatting ended by an entry goes on in the next one in its old order, also what had gone on before.
        (
            "<p><b>a<ul><li>b<p><i>c<li>d",
            "<p><b>a</b></p><ul><li><b>b<p><i>c</i></p></b></li><li><b><i>d</i></b></li></ul>",
        ),
    ] {
        let clean = sanitize_html(typed);
        assert_eq!(clean, written, "{typed}");
        assert_eq!(sanitize_html(&clean), clean, "a second pass of {typed}");
    }
}

/// What goes on counts as open elements do. Closest existing test: `nesting_is_limited_and_long_text_is_fine`, which nests one element by
/// hand and ends none early.
#[test]
fn formatting_that_goes_on_stays_within_the_depth_and_does_not_pile_up() {
    let full = "<blockquote>".repeat(DEPTH - 2);
    let end = "</blockquote>".repeat(DEPTH - 2);
    assert_eq!(
        sanitize_html(&format!("{full}<p><b>a<ul><li>b</ul>c")),
        format!("{full}<p><b>a</b></p><ul><li>b</li></ul><b>c</b>{end}"),
        "no room in the entry, and room again after the list"
    );
    let typed = format!("<p>{}{}", "<b>".repeat(60), "<p>x".repeat(1000));
    let clean = sanitize_html(&typed);
    assert!(clean.len() < 6 * typed.len(), "{} bytes", clean.len());
}

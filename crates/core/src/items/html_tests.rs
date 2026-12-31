//! Tests of the rich text sanitiser: what stays, what goes, and the known ways round a filter.

use super::*;
use headla_testkit::hostile_html::TRICKS;

#[test]
fn what_is_on_the_list_stays_and_is_closed() {
    assert_eq!(
        sanitize_html("<p>Hi <strong>there</strong></p>"),
        "<p>Hi <strong>there</strong></p>"
    );
    assert_eq!(
        sanitize_html("<h3>T</h3><ul><li>a</li><li>b</li></ul>"),
        "<h3>T</h3><ul><li>a</li><li>b</li></ul>"
    );
    assert_eq!(sanitize_html("a<br>b<hr>"), "a<br>b<hr>");
    assert_eq!(
        sanitize_html("<P><B>x"),
        "<p><b>x</b></p>",
        "names are read in any case and open elements are closed"
    );
    assert_eq!(
        sanitize_html("x</p></b>y"),
        "xy",
        "an end tag that closes nothing is dropped"
    );
    assert_eq!(
        sanitize_html("<p><b>x</p>y"),
        "<p><b>x</b></p>y",
        "an end tag closes what is inside it"
    );
    assert_eq!(sanitize_html(""), "");
    assert_eq!(
        sanitize_html("a<p"),
        "a<p></p>",
        "a tag that the text ends in"
    );
}

#[test]
fn text_is_escaped_and_entities_that_are_well_formed_are_kept() {
    assert_eq!(sanitize_html("1 < 2 & 3 > 2"), "1 &lt; 2 &amp; 3 &gt; 2");
    assert_eq!(
        sanitize_html("a &amp; b &lt;i&gt; &#60; &#x3c; &copy;"),
        "a &amp; b &lt;i&gt; &#60; &#x3c; &copy;"
    );
    assert_eq!(
        sanitize_html("&notanentity &#; &#xZ; &"),
        "&amp;notanentity &amp;#; &amp;#xZ; &amp;"
    );
    assert_eq!(sanitize_html("say \"hi\""), "say &quot;hi&quot;");
    assert_eq!(sanitize_html("<"), "&lt;");
    assert_eq!(sanitize_html("<3 you"), "&lt;3 you");
}

#[test]
fn a_link_keeps_only_a_safe_address_and_always_has_rel() {
    let rel = " rel=\"noopener noreferrer\"";
    assert_eq!(
        sanitize_html("<a href=\"https://example.com/a?b=1&c=2\">x</a>"),
        format!("<a href=\"https://example.com/a?b=1&amp;c=2\"{rel}>x</a>")
    );
    assert_eq!(
        sanitize_html("<a href='mailto:a@b.co' onclick=x>x</a>"),
        format!("<a href=\"mailto:a@b.co\"{rel}>x</a>")
    );
    // A link may open in a new tab; any other target is dropped, so a name cannot reach a window of the admin.
    assert_eq!(
        sanitize_html("<a href='https://example.com' target=_blank>x</a>"),
        format!("<a href=\"https://example.com\" target=\"_blank\"{rel}>x</a>")
    );
    assert_eq!(
        sanitize_html("<a href='https://example.com' target=admin>x</a>"),
        format!("<a href=\"https://example.com\"{rel}>x</a>")
    );
    assert_eq!(
        sanitize_html("<a href=tel:+4930123>x</a>"),
        format!("<a href=\"tel:+4930123\"{rel}>x</a>")
    );
    for bad in [
        "javascript:alert(1)",
        "  JaVaScRiPt:alert(1)",
        "java\tscript:alert(1)",
        "java\nscript:alert(1)",
        "jav&#x09;ascript:alert(1)",
        "&#106;avascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:x",
        "//evil.example",
        "/relative",
        "",
    ] {
        let out = sanitize_html(&format!("<a href=\"{bad}\">x</a>"));
        assert_eq!(out, format!("<a{rel}>x</a>"), "{bad:?}");
    }
    assert_eq!(sanitize_html("<a>x</a>"), format!("<a{rel}>x</a>"));
    // An entity in an address is written once: a second pass must not encode its `&` again (it did before).
    assert_eq!(
        sanitize_html("<a href=\"https://a.example/?b=1&amp;c=2\">x</a>"),
        format!("<a href=\"https://a.example/?b=1&amp;c=2\"{rel}>x</a>")
    );
    assert_eq!(
        sanitize_html("<a href=\"https://a.example&\">x</a>"),
        format!("<a href=\"https://a.example&amp;\"{rel}>x</a>")
    );
    let once = sanitize_html("<a href=\"https://a.example&amp;&\">x</a>");
    assert_eq!(sanitize_html(&once), once);
}

#[test]
fn script_styles_frames_forms_images_and_handlers_are_gone() {
    assert_eq!(
        sanitize_html("<script>alert(1)</script>ok"),
        "ok",
        "the content of a script goes with it"
    );
    assert_eq!(
        sanitize_html("<SCRIPT SRC=//evil.example/x.js></SCRIPT>ok"),
        "ok"
    );
    assert_eq!(sanitize_html("<style>p{color:red}</style>ok"), "ok");
    assert_eq!(
        sanitize_html("<iframe src=\"https://evil.example\">in</iframe>ok"),
        "ok"
    );
    assert_eq!(sanitize_html("<img src=x onerror=alert(1)>ok"), "ok");
    assert_eq!(
        sanitize_html("<form action=/x><input name=a>go</form>"),
        "go",
        "unknown elements go, their text stays"
    );
    assert_eq!(
        sanitize_html("<p onclick=\"alert(1)\" style=\"x\" class=a id=b>x</p>"),
        "<p>x</p>"
    );
    assert_eq!(
        sanitize_html("<svg onload=alert(1)><script>alert(2)</script></svg>ok"),
        "ok"
    );
    assert_eq!(sanitize_html("<math><mtext>x</mtext></math>ok"), "ok");
    assert_eq!(
        sanitize_html("<script>alert(1)"),
        "",
        "an unclosed script takes the rest with it"
    );
}

#[test]
fn the_known_ways_round_a_filter_do_not_work() {
    for &(dirty, forbidden) in TRICKS {
        let clean = sanitize_html(dirty).to_lowercase();
        assert!(!clean.contains(forbidden), "{dirty:?} gave {clean:?}");
        assert!(
            !clean.contains("<img")
                && !clean.contains("<script")
                && !clean.contains("onerror")
                && !clean.contains("<svg")
                && !clean.contains("<style"),
            "{dirty:?} gave {clean:?}"
        );
    }
}

#[test]
fn what_is_written_has_only_listed_elements_and_no_attribute_but_a_link_address() {
    let nasty = "<p a=1 b='2'>x<b c>y</b><a href=\"https://a.example\" d=e>z</a><u><i><s>w</s></i></u><pre><code>c</code></pre><blockquote>q</blockquote><del>d</del></p><ul><li>1</li></ul><ol><li>2</li></ol><h2>h</h2><h4>h</h4>";
    let clean = sanitize_html(nasty);
    for part in clean.split('<').skip(1) {
        let name: String = part
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        assert!(TAGS.contains(&name.as_str()), "{name} in {clean}");
        if name != "a" && !part.starts_with('/') {
            assert!(
                part.starts_with(&format!("{name}>")),
                "an attribute on {name}: {part}"
            );
        }
    }
    assert_eq!(
        sanitize_html(&clean),
        clean,
        "sanitising what is clean changes nothing"
    );
}

#[test]
fn nesting_is_limited_and_long_text_is_fine() {
    let deep = "<b>".repeat(500) + "x";
    let clean = sanitize_html(&deep);
    assert!(
        clean.matches("<b>").count() <= DEPTH
            && clean.matches("</b>").count() == clean.matches("<b>").count()
    );
    let long = format!("<p>{}</p>", "word ".repeat(50_000));
    assert_eq!(sanitize_html(&long), long);
}

#[test]
fn escaped_text_shows_as_it_is_in_words_and_between_quotes() {
    assert_eq!(
        escape_html(r#"Tom & "Jerry" <b>it's</b>"#),
        "Tom &amp; &quot;Jerry&quot; &lt;b&gt;it&#39;s&lt;/b&gt;"
    );
    assert_eq!(escape_html("plain words, é"), "plain words, é");
    assert_eq!(escape_html("&amp;"), "&amp;amp;");
}

//! The built-in emails use the brand of issue #209: the cornflower button with white text (4.7:1), near-black ink and
//! a secondary text that reaches 7:1 on white; the old teal is gone.

use std::fs;

fn html_templates() -> Vec<(String, String)> {
    let dir =
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("src/templates/builtin");
    let mut out = vec![];
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path().join("en.html");
        if let Ok(text) = fs::read_to_string(&path) {
            out.push((entry.file_name().to_string_lossy().into_owned(), text));
        }
    }
    // Every test below loops over this list, so an empty one would pass them all for nothing.
    assert!(
        out.len() >= 8,
        "only {} built-in HTML templates were found; the folder moved or the files were renamed",
        out.len()
    );
    out
}

#[test]
fn there_are_html_templates_to_check() {
    assert!(html_templates().len() >= 8, "fewer than 8 templates");
}

#[test]
fn no_email_uses_the_old_teal_or_the_old_greys() {
    for (name, html) in html_templates() {
        for old in ["#0f9e8e", "#0e9f8e", "#212529", "#6c757d"] {
            assert!(!html.to_lowercase().contains(old), "{name} still has {old}");
        }
    }
}

#[test]
fn every_button_is_the_cornflower_with_white_text() {
    for (name, html) in html_templates() {
        if html.contains("display: inline-block") {
            assert!(
                html.contains("background: #2f6fe0; color: #ffffff"),
                "{name}"
            );
        }
    }
}

/// Issue #212. A new test next to `every_button_is_the_cornflower_with_white_text`, which reads the same files but checks
/// only templates with a button; the mark belongs in every one. The header is a one-row table: the mark (the PNG sent
/// with the message, `cid:`, no fetch from the server, size set, empty `alt` because the wordmark beside it says the
/// same) and the live text "Headla" in the brand ink. With images blocked the text stays; no broken-image icon shows.
#[test]
fn every_email_shows_the_mark_with_the_wordmark_beside_it() {
    let header = concat!(
        r#"<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin: 0 0 16px;"><tr>"#,
        r#"<td style="padding: 0 12px 0 0; vertical-align: middle;"><img src="cid:headla-mark" width="48" height="56" alt="" style="display: block; border: 0;"></td>"#,
        r#"<td style="padding: 0; vertical-align: middle; font-size: 22px; font-weight: 700; color: #0b0f17;">Headla</td>"#,
        "</tr></table>"
    );
    for (name, html) in html_templates() {
        let body = html.split_once("<body").map(|(_, b)| b).unwrap_or("");
        let first = body
            .split_once('>')
            .map(|(_, b)| b.trim_start())
            .unwrap_or("");
        assert!(
            first.starts_with(header),
            "{name} does not start with the header"
        );
        assert_eq!(html.matches("cid:headla-mark").count(), 1, "{name}");
    }
}

/// Issue #616. A new test next to `every_email_shows_the_mark_with_the_wordmark_beside_it`, which checks the markup but
/// not the words that describe it: this one reads the accessibility doc and the changelog entry, which are not templates.
/// The mark has an empty `alt`; the live word "Headla" beside it names the brand.
#[test]
fn the_docs_describe_the_mark_as_the_markup_has_it() {
    assert!(
        html_templates()
            .iter()
            .all(|(_, h)| h.contains(r#"alt="""#)),
        "a template shows the mark with an alt text"
    );
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    let doc = fs::read_to_string(root.join("docs/accessibility.md")).unwrap_or_default();
    assert!(
        !doc.contains(r#"text alternative "Headla""#),
        "the accessibility doc still names a text alternative"
    );
    // Only the sentence about the mark counts: "decorative" or "wordmark" elsewhere in the doc must not satisfy this.
    let sentence = doc
        .replace('\n', " ")
        .split(". ")
        .find(|s| s.contains("start with the mark"))
        .unwrap_or_default()
        .to_string();
    assert!(
        sentence.contains("decorative") && sentence.contains("wordmark"),
        "the sentence about the mark in docs/accessibility.md lacks \"decorative\" or \"wordmark\": {sentence:?}"
    );
    // A release moves the entry from its own file into CHANGELOG.md.
    let log = fs::read_to_string(root.join("changelog.d/212-email-mark.added.md"))
        .or_else(|_| fs::read_to_string(root.join("CHANGELOG.md")))
        .unwrap_or_default();
    let log = log
        .split("\n- ")
        .find(|entry| entry.contains("(#212)"))
        .unwrap_or_default();
    assert!(
        !log.contains("in its place"),
        "the change log entry is out of date"
    );
    assert!(
        log.contains("beside the mark"),
        "the change log entry does not say the wordmark is beside the mark"
    );
}

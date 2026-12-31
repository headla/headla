//! The Headla mark in an email (issue #212). Mail clients do not draw SVG, many block `data:` addresses, and a picture
//! fetched from the server needs the project's public address and tells the server when a message is opened. So the
//! mark travels with the message: a small PNG (`brand/headla-mark.png`, drawn from the brand file by
//! `.github/scripts/mail-mark-png.py`) attached inline and shown by `cid:` from the HTML. A message whose HTML does not
//! name it (a template from a folder that left it out) carries no picture.

use crate::MailError;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, MultiPart, SinglePart};

/// The Content-ID of the mark: the HTML shows it as `<img src="cid:headla-mark" …>`.
pub const MARK_CID: &str = "headla-mark";

/// The mark: 96 × 112 pixels, shown at 48 × 56, on white, cropped to the mark so its left edge is the picture's edge.
pub const MARK_PNG: &[u8] = include_bytes!("brand/headla-mark.png");

/// Whether `html` shows the mark.
pub fn shows_mark(html: &str) -> bool {
    html.contains(&format!("cid:{MARK_CID}"))
}

/// The content type named `name`, or [`MailError::Refused`] when it cannot be read: a message never goes out with a
/// wrong type in its place, and the same name fails on every try, so the job is not run again.
fn content_type(name: &str) -> Result<ContentType, MailError> {
    ContentType::parse(name)
        .map_err(|e| MailError::Refused(format!("content type \"{name}\": {e}")))
}

/// The HTML version and the mark as one `multipart/related` part (RFC 2387), for HTML that shows the mark.
pub fn with_mark(html: String) -> Result<MultiPart, MailError> {
    let png = content_type("image/png")?;
    Ok(MultiPart::related()
        .singlepart(SinglePart::html(html))
        .singlepart(Attachment::new_inline(MARK_CID.into()).body(MARK_PNG.to_vec(), png)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_a_96_by_112_png() {
        assert_eq!(&MARK_PNG[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&MARK_PNG[12..16], b"IHDR");
        assert_eq!(&MARK_PNG[16..24], &[0, 0, 0, 96, 0, 0, 0, 112]);
        assert!(MARK_PNG.len() < 8 * 1024, "{} bytes", MARK_PNG.len());
    }

    #[test]
    fn only_html_that_names_the_mark_shows_it() {
        assert!(shows_mark(r#"<img src="cid:headla-mark" alt="Headla">"#));
        assert!(!shows_mark("<p>Hello</p>"));
    }

    // Closest test: `only_html_that_names_the_mark_shows_it` covers the other half of this file; it has no part to
    // read, so the new cases need their own.
    #[test]
    fn a_content_type_that_cannot_be_read_is_an_error() {
        // A wrong type is the same on every try, so it is `Refused`, which the job is not run again for.
        let wrong = content_type("not a type");
        assert!(matches!(wrong, Err(MailError::Refused(_))), "{wrong:?}");
        let job = wrong.map_err(headla_jobs::JobError::from);
        assert!(!matches!(job, Err(headla_jobs::JobError::Retry(_))));
    }

    #[test]
    fn the_mark_goes_out_as_image_png() -> Result<(), MailError> {
        let part = with_mark("<p>Hi</p>".into())?;
        let message = lettre::Message::builder()
            .from(
                "a@example.com"
                    .parse()
                    .map_err(|_| MailError::Write("from".into()))?,
            )
            .to("b@example.com"
                .parse()
                .map_err(|_| MailError::Write("to".into()))?)
            .multipart(part)
            .map_err(|e| MailError::Write(e.to_string()))?;
        let text = String::from_utf8_lossy(&message.formatted()).to_lowercase();
        assert!(text.contains("content-type: image/png"), "{text}");
        assert!(!text.contains("text/plain"), "{text}");
        Ok(())
    }
}

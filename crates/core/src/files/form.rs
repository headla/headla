//! The body of an upload (issue #3): one `multipart/form-data` part named `file`, built for the admin and for the self-test, which send files
//! as bytes. The boundary is chosen so that it is in none of the bytes.

/// Is `needle` somewhere in `hay`?
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// The body of an upload and its `Content-Type`: the file in the field `file`, in one part whose boundary is in none of the bytes.
pub fn multipart(filename: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let mut boundary = String::from("----headla-upload-boundary");
    while contains(bytes, boundary.as_bytes()) {
        boundary.push('x');
    }
    // A name never ends the header early: quotes and line breaks go.
    let name: String = filename
        .chars()
        .map(|c| {
            if matches!(c, '"' | '\r' | '\n' | '\\') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_has_one_part_named_file_and_the_bytes_are_untouched() {
        let bytes = [0u8, 255, 13, 10, 45, 45, 7];
        let (kind, body) = multipart("a \"b\".png", &bytes);
        assert!(kind.starts_with("multipart/form-data; boundary=----headla-upload-boundary"));
        let text = String::from_utf8_lossy(&body);
        assert!(
            text.contains("name=\"file\"; filename=\"a _b_.png\""),
            "{text}"
        );
        assert!(contains(&body, &bytes));
        assert!(text.ends_with("--\r\n"));
    }

    #[test]
    fn a_boundary_that_is_in_the_bytes_is_made_longer() {
        let (kind, _) = multipart("a.bin", b"xx----headla-upload-boundaryyy");
        assert!(kind.ends_with("boundaryx"), "{kind}");
        assert!(!contains(b"", b"a") && contains(b"abc", b"bc"));
    }
}

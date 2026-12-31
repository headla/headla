//! Signing a webhook delivery: HMAC-SHA256 (RFC 2104 with SHA-256, FIPS 198-1) over
//! `{timestamp}.{body}`, written as lower-case hexadecimal. The receiver recomputes it with the
//! shared secret and compares; the timestamp, which is sent as a header too, lets it refuse an old
//! delivery that someone records and plays again. Written here with `sha2` (already a dependency)
//! instead of adding a crate for fifteen lines; the tests are the vectors of RFC 4231. (Moved from the server's
//! log export, which now uses it from here.)

use sha2::{Digest, Sha256};

const BLOCK: usize = 64;

/// HMAC-SHA256 of `message` under `key`.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// Lower-case hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The `X-Headla-Signature` value for a delivery sent at `timestamp` (Unix seconds) with `body`:
/// `sha256=<hex>`.
pub fn signature(secret: &str, timestamp: u64, body: &str) -> String {
    let signed = format!("{timestamp}.{body}");
    format!(
        "sha256={}",
        hex(&hmac_sha256(secret.as_bytes(), signed.as_bytes()))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_gives_the_vectors_of_rfc_4231() {
        // Test case 1.
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // Test case 2.
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Test case 6: a key longer than the block is hashed first.
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn the_signature_covers_the_time_and_the_body_and_depends_on_the_secret() {
        let s = signature("a secret of some length", 1_700_000_000, "{\"entries\":[]}");
        assert!(s.starts_with("sha256=") && s.len() == 7 + 64, "{s}");
        assert_eq!(
            s,
            signature("a secret of some length", 1_700_000_000, "{\"entries\":[]}")
        );
        assert_ne!(
            s,
            signature(
                "another secret of length",
                1_700_000_000,
                "{\"entries\":[]}"
            )
        );
        assert_ne!(
            s,
            signature("a secret of some length", 1_700_000_001, "{\"entries\":[]}")
        );
        assert_ne!(
            s,
            signature(
                "a secret of some length",
                1_700_000_000,
                "{\"entries\":[1]}"
            )
        );
    }
}

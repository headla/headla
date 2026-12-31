//! The vectors of the AWS documentation ("Signature Calculations for the Authorization Header: Transferring Payload in a Single Chunk",
//! Amazon S3 API Reference, section "Examples"): access key `AKIAIOSFODNN7EXAMPLE`, the example secret, 24 May 2013, `us-east-1`,
//! bucket `examplebucket`. A signature that matches them is one a real server accepts.

use super::*;

const SECRET: &str = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const HOST: &str = "examplebucket.s3.amazonaws.com";
const WHEN: &str = "20130524T000000Z";

fn keys() -> Keys<'static> {
    Keys {
        access_key: "AKIAIOSFODNN7EXAMPLE",
        secret_key: SECRET,
        region: "us-east-1",
    }
}

fn headers(more: &[(&str, &str)], payload: &str) -> Vec<(String, String)> {
    let mut all = vec![
        ("host".to_string(), HOST.to_string()),
        ("x-amz-content-sha256".to_string(), payload.to_string()),
        ("x-amz-date".to_string(), WHEN.to_string()),
    ];
    all.extend(more.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    all
}

fn signature_of(authorization: &str) -> &str {
    authorization
        .rsplit("Signature=")
        .next()
        .unwrap_or_default()
}

#[test]
fn a_get_of_an_object_gives_the_signature_of_the_aws_documentation() {
    let headers = headers(&[("range", "bytes=0-9")], EMPTY);
    let request = Request {
        method: "GET",
        path: "/test.txt",
        query: &[],
        headers: &headers,
        payload_hash: EMPTY,
    };
    let auth = authorization(&keys(), WHEN, &request);
    assert_eq!(
        signature_of(&auth),
        "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
    );
    assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, Signature="), "{auth}");
}

#[test]
fn a_put_with_a_body_and_a_key_that_needs_encoding_gives_the_signature_of_the_aws_documentation() {
    let body = sha256_hex(b"Welcome to Amazon S3.");
    assert_eq!(
        body,
        "44ce7dd67c959e0d3524ffac1771dfbba87d2b6b4b4e99e42034a8b803f8b072"
    );
    let headers = headers(
        &[
            ("date", "Fri, 24 May 2013 00:00:00 GMT"),
            ("x-amz-storage-class", "REDUCED_REDUNDANCY"),
        ],
        &body,
    );
    let path = format!("/{}", uri_encode("test$file.text", false));
    let request = Request {
        method: "PUT",
        path: &path,
        query: &[],
        headers: &headers,
        payload_hash: &body,
    };
    assert_eq!(
        signature_of(&authorization(&keys(), WHEN, &request)),
        "98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd"
    );
}

#[test]
fn a_listing_with_a_query_gives_the_signature_of_the_aws_documentation() {
    let headers = headers(&[], EMPTY);
    let query = [
        ("prefix".to_string(), "J".to_string()),
        ("max-keys".to_string(), "2".to_string()),
    ];
    let request = Request {
        method: "GET",
        path: "/",
        query: &query,
        headers: &headers,
        payload_hash: EMPTY,
    };
    assert_eq!(
        signature_of(&authorization(&keys(), WHEN, &request)),
        "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
    );
}

#[test]
fn another_secret_gives_another_signature() {
    let headers = headers(&[], EMPTY);
    let request = Request {
        method: "GET",
        path: "/test.txt",
        query: &[],
        headers: &headers,
        payload_hash: EMPTY,
    };
    let wrong = Keys {
        secret_key: "not-the-secret",
        ..keys()
    };
    assert_ne!(
        authorization(&keys(), WHEN, &request),
        authorization(&wrong, WHEN, &request)
    );
    // The keys print the key id and the region, never the secret.
    assert_eq!(
        format!("{:?}", keys()),
        "Keys { access_key: \"AKIAIOSFODNN7EXAMPLE\", region: \"us-east-1\", .. }"
    );
    assert!(!format!("{wrong:#?}").contains("not-the-secret"));
}

#[test]
fn the_time_is_written_the_way_the_signature_wants_it_and_values_are_encoded_strictly() {
    assert_eq!(amz_date(1_369_353_600), WHEN);
    assert_eq!(amz_date(0), "19700101T000000Z");
    assert_eq!(uri_encode("a b/c~d+e=", true), "a%20b%2Fc~d%2Be%3D");
    assert_eq!(uri_encode("a/b", false), "a/b");
}

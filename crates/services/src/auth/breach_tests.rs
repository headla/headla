//! Tests of the breached-password check without a network: a fake source plays the service.

use super::*;
use std::sync::Mutex;

/// Answers with a fixed body and remembers what it was asked.
struct Fake {
    body: Result<String, String>,
    asked: Mutex<Vec<String>>,
    slow: bool,
}

impl Fake {
    fn new(body: Result<String, String>) -> Fake {
        Fake {
            body,
            asked: Mutex::default(),
            slow: false,
        }
    }
    fn asked(&self) -> Vec<String> {
        self.asked.lock().map(|a| a.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl RangeSource for Fake {
    async fn range(&self, prefix: &str) -> Result<String, String> {
        if let Ok(mut a) = self.asked.lock() {
            a.push(prefix.to_string());
        }
        if self.slow {
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
        self.body.clone()
    }
}

#[test]
fn the_digest_is_the_sha_1_of_the_password() {
    // The documented example of the Pwned Passwords service: "password".
    assert_eq!(
        digest("password"),
        "5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8"
    );
}

#[tokio::test]
async fn only_five_characters_of_the_digest_leave_and_a_listed_suffix_is_found() {
    let full = digest("password");
    let body = format!(
        "0018A45C4D1DEF81644B54AB7F969B88D65:3\r\n{}:9545824\r\n",
        &full[5..]
    );
    let source = Fake::new(Ok(body));
    assert_eq!(is_breached(&source, "password").await, Ok(true));
    assert_eq!(source.asked(), vec!["5BAA6".to_string()], "the prefix only");
}

#[tokio::test]
async fn a_suffix_that_is_not_listed_or_has_a_count_of_zero_is_not_breached() {
    let full = digest("a passphrase of lower case words");
    let padded = format!(
        "{}:0\r\n1D2DA4053E34E76F6576ED1DA63134B5E2A:2\r\n",
        &full[5..]
    );
    assert_eq!(
        is_breached(&Fake::new(Ok(padded)), "a passphrase of lower case words").await,
        Ok(false),
        "a padding line with count 0 is not a hit"
    );
    assert_eq!(
        is_breached(&Fake::new(Ok(String::new())), "anything at all").await,
        Ok(false)
    );
    assert_eq!(
        is_breached(&Fake::new(Ok("garbage without a colon\n".into())), "x y z").await,
        Ok(false)
    );
}

#[tokio::test]
async fn a_failing_source_is_an_error_for_the_caller_to_fail_open_on() {
    let source = Fake::new(Err("connection refused".into()));
    assert_eq!(
        is_breached(&source, "whatever it is").await,
        Err("connection refused".into())
    );
    assert!(is_breached(&NoSource, "x").await.is_err());
}

#[tokio::test]
async fn a_source_that_does_not_answer_in_time_is_an_error() {
    let mut slow = Fake::new(Ok(String::new()));
    slow.slow = true;
    let why = is_breached_within(&slow, "waiting for nothing", Duration::from_millis(50)).await;
    assert!(
        matches!(&why, Err(m) if m.contains("no answer in 50 ms")),
        "{why:?}"
    );
}

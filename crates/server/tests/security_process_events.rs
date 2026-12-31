//! The security events of the process and the JSON form of the log (issue #78; ASVS 5.0.0 V16.3.4,
//! V16.2.4): start-up, shut-down, a failed connection and a failed TLS handshake are events, and the JSON
//! log is one object a line with a UTC time.

mod common;

use common::capture::{capture, Sink, TURN};
use serde_json::Value;

#[tokio::test]
async fn the_process_writes_start_up_shut_down_and_connection_failures_as_events() {
    let (sink, _guard) = capture().await;
    headla::security::started("serve", true, true);
    headla::security::stopping("serve");
    headla::security::connect_failed("postgres", "refused\r\nWARN forged");
    headla::security::handshake_failed(&"203.0.113.9:5000".parse().unwrap(), "peer sent no data");
    // An IPv4 client of a listener for both families is named by its IPv4 address, as in every other event.
    headla_api::http::middleware::headers_too_slow("::ffff:203.0.113.8".parse().unwrap());
    let events = sink.events();
    let names: Vec<&str> = [
        "sys_startup",
        "sys_shutdown",
        "sys_connect_fail",
        "sys_tls_handshake_fail",
        "slow_client",
    ]
    .to_vec();
    assert_eq!(events.len(), 5, "{events:?}");
    for (line, name) in events.iter().zip(names) {
        assert!(line.contains(&format!("event={name}")), "{name}: {line}");
    }
    assert!(events[0].contains("tls=true") && events[3].contains("client=203.0.113.9"));
    assert!(events[4].contains("client=203.0.113.8 "), "{}", events[4]);
    assert!(!sink.text().contains("\nWARN forged"), "{}", sink.text());
}

/// A log line that another thread, which listens to nothing, reaches first is still captured here: tests run side by side.
#[tokio::test]
async fn a_line_another_thread_reaches_first_is_captured() {
    fn line() {
        tracing::warn!(target: "headla::security", event = "reached_twice");
    }
    let (sink, _guard) = capture().await;
    std::thread::spawn(line).join().unwrap();
    line();
    assert_eq!(sink.events().len(), 1, "{}", sink.text());
}

#[tokio::test]
async fn a_json_log_line_is_one_object_a_processor_can_parse_with_a_utc_time() {
    use headla::logging::{subscriber, LogFormat};
    let sink = Sink::default();
    let filter = tracing_subscriber::EnvFilter::new(headla::logging::DEFAULT_FILTER);
    let turn = TURN.lock().await;
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, filter, sink.clone()));
    headla::security::started("serve", false, true);
    headla::security::connect_failed("postgres", "refused\r\nWARN forged");
    drop(guard);
    drop(turn);
    let text = sink.text();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text:?}");
    for line in &lines {
        let v: Value = serde_json::from_str(line).unwrap();
        assert!(
            v["timestamp"].as_str().is_some_and(|t| t.ends_with('Z')),
            "{line}"
        );
        assert_eq!(v["target"], "headla::security");
        assert!(
            v["fields"]["event"]
                .as_str()
                .is_some_and(|e| e.starts_with("sys_")),
            "{line}"
        );
    }
    assert!(
        lines[1].contains("refused\\\\r\\\\nWARN forged"),
        "{}",
        lines[1]
    );
}

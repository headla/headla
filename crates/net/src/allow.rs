//! The allow-list of services that may be reached without encryption (`HEADLA_ALLOW_PLAINTEXT`): a name
//! such as `export` or `pwned`, or a host. The rules are written once, in `headla_core::transport`, where
//! the database, the cache and the mail server use them too; the outbound clients take their answers from
//! here so that one list decides for every call that leaves the machine.

pub use headla_core::transport::{is_local_host, Allowed};

/// May `service` (for example `export`) at `host` be reached without encryption: the host is this machine,
/// or the operator named the service or the host?
pub fn plaintext_ok(allowed: &Allowed, service: &str, host: &str) -> bool {
    is_local_host(host) || allowed.names(service, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_and_what_the_operator_named_may_be_reached_in_plaintext() {
        let none = Allowed::default();
        assert!(plaintext_ok(&none, "export", "127.0.0.1"));
        assert!(plaintext_ok(&none, "export", "localhost"));
        assert!(!plaintext_ok(&none, "export", "logs.example.com"));
        let named = Allowed::parse("export,pwned.example.com");
        assert!(plaintext_ok(&named, "export", "logs.example.com"));
        assert!(plaintext_ok(&named, "pwned", "pwned.example.com"));
        assert!(!plaintext_ok(&named, "pwned", "other.example.com"));
    }
}

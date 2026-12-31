//! The clean-up of the `reauth-field` step (issue #852): lift the re-authentication lock the step reached on purpose, and prove
//! it is gone. Only a server in the process can be lifted; a remote run says that the browser's address is still counted.

use headla::libs::core::PER_IP;
use headla::libs::services::auth::Limiter;

/// The outcome of the clean-up: its text, or why it failed.
pub(super) type Lifted = Result<String, String>;

/// Lift the lock of the browser's `address` and of the person `id` in `scope` on the server in the process (`limiter`), and
/// check that a new try is let through. `None` for `limiter` is a remote server.
pub(super) async fn lift(limiter: Option<&Limiter>, scope: &str, address: Option<&str>, id: &str) -> Lifted {
    match (limiter, address) {
        (Some(limiter), Some(ip)) => lifted(limiter, scope, ip, id).await,
        (Some(_), None) => Err("the lock was not lifted: the browser's address is not in the person's sessions".into()),
        (None, ip) => Ok(still_counted(ip)),
    }
}

/// Lift on the server in the process, then prove the lock is gone.
async fn lifted(limiter: &Limiter, scope: &str, ip: &str, id: &str) -> Lifted {
    limiter.self_test_lift(scope, ip, id).await;
    proved(limiter, scope, ip, id).await
}

/// Read the two locks the lift cleared, the address and the person, and nothing else: the flood guard is not touched, so the
/// proof spends no try of the browser before the administrator signs in again. A lock still there fails the clean-up.
async fn proved(limiter: &Limiter, scope: &str, ip: &str, id: &str) -> Lifted {
    let checked = match limiter.check_address(scope, ip).await {
        Ok(()) => limiter.check_person(scope, id).await,
        refused => refused,
    };
    match checked {
        Ok(()) => Ok("the account was removed, its lock lifted (a new try from its address is let through) and the \
                      administrator signed in again"
            .into()),
        Err(e) => Err(format!("the lock was lifted but the limiter still refuses a try from {ip}: {e}")),
    }
}

/// What a remote run leaves behind: the address keeps the run's wrong tries for one hour, and enough of them lock it.
fn still_counted(ip: Option<&str>) -> String {
    let who = ip.map_or_else(|| "the browser's address".to_string(), |ip| format!("the browser's address {ip}"));
    format!(
        "the account was removed and the administrator signed in again; on a remote server no lock is lifted, so {who} is \
         still counted: it keeps this run's wrong tries for one hour, and {} wrong tries in one hour lock it",
        PER_IP.free + 1
    )
}

#[cfg(test)]
#[path = "reauth_lift_tests.rs"]
mod tests;

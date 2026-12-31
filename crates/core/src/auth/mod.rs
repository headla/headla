//! Sign-in rules: API tokens, the password policy and the common passwords, the rate limit of sign-in tries, the account lock, the
//! session settings, the device name read from a user agent and the rules for linking sign-in providers. Pure rules; the services apply them.

pub mod account_lock;
pub mod api_tokens;
pub mod common_passwords;
pub mod identity;
pub mod password_policy;
pub mod ratelimit;
pub mod resources;
pub mod session_settings;
pub mod user_agent;

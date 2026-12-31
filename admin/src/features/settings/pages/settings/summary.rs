//! What the right panel of Settings adds to the form beside it (issues #341, #423): whether sending email is set up, the one fact the
//! Project tab does not show.

use crate::i18n::t;
use headla_wire::settings::Settings;

/// Whether sending email is set up, as a (label, words) pair; None when the mail host may not be read.
pub fn email_fact(saved: &Settings) -> Option<(String, String)> {
    let on = !saved.smtp_host.as_ref()?.trim().is_empty();
    let words = if on {
        t!("settings-summary-email-on")
    } else {
        t!("settings-summary-email-off")
    };
    Some((t!("settings-summary-email"), words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_email_status_is_said_in_words_and_left_out_when_the_mail_host_may_not_be_read() {
        let off = Settings {
            smtp_host: Some(String::new()),
            ..Settings::default()
        };
        assert_eq!(
            email_fact(&off),
            Some(("Sending email".to_string(), "Not set up".to_string()))
        );
        let on = Settings {
            smtp_host: Some("smtp.example.com".into()),
            ..Settings::default()
        };
        assert_eq!(
            email_fact(&on).map(|f| f.0),
            Some("Sending email".to_string())
        );
        assert_eq!(email_fact(&Settings::default()), None);
    }
}

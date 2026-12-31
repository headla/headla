//! The offer to require two-factor sign-in for administrators (issue #1513): its answer is a project setting, kept in the database.
//!
//! The closest test is `settings_save_and_load_through_one_row` (`settings.rs`); that file is at the 300-line limit, so this one case
//! has a file of its own.

use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::json;

#[tokio::test]
async fn the_answer_to_the_offer_is_kept_and_only_a_person_with_the_right_may_give_it() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let settings = &env.services.settings;
        // A demo project makes no offer: its administrator has no setup of their own to finish.
        assert!(
            settings
                .get(&admin)
                .await
                .unwrap()
                .0
                .two_factor_offer_closed
        );
        let open =
            headla_core::SettingsPatch::from_json(&json!({"two_factor_offer_closed": false}))
                .unwrap();
        settings.update(&open, &admin).await.unwrap();
        assert!(
            !settings
                .get(&admin)
                .await
                .unwrap()
                .0
                .two_factor_offer_closed,
            "open until somebody answers"
        );
        let closed =
            headla_core::SettingsPatch::from_json(&json!({"two_factor_offer_closed": true}))
                .unwrap();
        settings.update(&closed, &admin).await.unwrap();
        assert!(
            settings
                .get(&admin)
                .await
                .unwrap()
                .0
                .two_factor_offer_closed,
            "kept with the project"
        );
        // A person with no right to change settings cannot answer for the project.
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        assert!(settings.update(&open, &editor).await.is_err());
        assert!(
            settings
                .get(&admin)
                .await
                .unwrap()
                .0
                .two_factor_offer_closed,
            "the refused change stored nothing"
        );
    })
    .await;
}

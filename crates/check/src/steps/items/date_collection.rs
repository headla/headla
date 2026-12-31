//! The collection of the date steps (`date_buttons`, `date_phone`): its date fields in the writing column or, as the controls place them by
//! default, in the details rail (issue #495).

use crate::target::Target;
use serde_json::json;

pub(super) const COLLECTION: &str = "date_buttons_check";
pub(super) const NEW: &str = "/admin/content/date_buttons_check/new";

/// The collection with its date fields in `place` (`main`: the writing column in two columns, so the form is not one long column that leaves
/// the pickers no room below the boxes; `None`: the default of each control, which puts a date in the details rail, issue #495): a day, a time
/// with a picker of quarter hours, a day and time, a time between 08:00 and 18:00, a plain time.
async fn build(t: &Target, token: &str, place: Option<&str>) -> Result<(), String> {
    let field = |name: &str, control: &str, options: serde_json::Value| {
        let mut meta = json!({"control": control, "control_options": options});
        if let Some(place) = place {
            meta["place"] = json!(place);
        }
        json!({"field": name, "type": "dateTime", "meta": meta})
    };
    let body = json!({"collection": COLLECTION, "fields": [{"field": "name", "type": "string"},
        field("day", "date", json!({})), field("at", "time", json!({"step": 15})), field("starts", "datetime", json!({})),
        field("shift", "time", json!({"step": 15, "min": "08:00", "max": "18:00"})), field("clock", "time", json!({}))]});
    t.make_collection(token, body).await?;
    Ok(())
}

/// The collection with its date fields in the writing column.
pub(super) async fn make(t: &Target, token: &str) -> Result<(), String> {
    build(t, token, Some("main")).await
}

/// The collection with the default place of each date control (the details rail).
pub(super) async fn make_in_rail(t: &Target, token: &str) -> Result<(), String> {
    build(t, token, None).await
}

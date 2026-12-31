//! The one-to-one (issue #125): members that have at most one profile. The relation is made in the data model dialog (with the
//! SQL preview that shows the `UNIQUE`), a profile is made and linked from the member's form, a second link is refused with a
//! message that names the field, the linked item is opened and unlinked from the form, and a many-to-one becomes a one-to-one
//! from the dialog of its field only after the data is checked (the items that share a target are listed first).

use super::ui;
use crate::steps::prelude::*;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[StepInfo] = &[StepInfo::new("one-to-one", 392)];

/// The relation through the dialog: the preview says `UNIQUE`, then it is saved.
async fn build(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    for (name, field) in [("members", "name"), ("profiles", "bio")] {
        // Number keys: this step opens items by their counter (1, 2, …); a collection without an ID type gets random UUIDs (issue #286).
        let body = json!({"collection": name, "meta": {"id_type": "number"}, "fields": [{"field": field, "type": "string"}]});
        t.data(token, "POST", "/collections", body).await;
    }
    for name in ["Ada", "Bo"] {
        t.data(token, "POST", "/items/members", json!({ "name": name })).await;
    }
    t.data(token, "POST", "/items/profiles", json!({"bio": "spare"})).await;
    a.goto("/admin/model/profiles").await?;
    a.wait("[data-testid=fields-table]").await?;
    let (said, sql) =
        ui::relation(a, "o2o", "members", Some(("relation-field-o2o", "member"))).await?;
    if !said.contains("profiles.member points to members.id and is unique")
        || !sql.contains("UNIQUE")
    {
        return Err(format!(
            "the one-to-one dialog says \"{said}\" with SQL {sql}"
        ));
    }
    a.type_into("[data-testid=relation-alias-o2o]", "profile")
        .await?;
    ui::save(a).await?;
    let key = t.data(token, "GET", "/fields/profiles/member", Value::Null).await;
    if key["meta"]["kind"] != json!(["o2o"]) || key["schema"]["is_unique"] != true {
        return Err(format!("the key field is {key}"));
    }
    Ok(format!(
        "the dialog said \"{said}\" and its preview showed UNIQUE"
    ))
}

/// Ada's form: make her profile in the dialog of the control and save; the API has it from both sides.
async fn make_in_the_form(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/content/members/1").await?;
    a.wait("[data-testid=field-profile-create]").await?;
    a.click("[data-testid=field-profile-create]").await?;
    a.wait("[data-testid=linked-item-modal]").await?;
    a.type_into(
        "[data-testid=linked-item-modal] [data-testid=field-bio]",
        "Ada bio",
    )
    .await?;
    a.click("[data-testid=field-profile-create-save]").await?;
    a.wait("[data-testid=field-profile-draft]").await?;
    a.click("[data-testid=save]").await?;
    for _ in 0..60 {
        let read = t.data(token,
            "GET",
            "/items/members/1?fields=name,profile.bio",
            Value::Null,
        )
        .await;
        if read == json!({"name": "Ada", "profile": {"bio": "Ada bio"}}) {
            let back = t.data(token,
                "GET",
                "/items/profiles?fields=bio,member.name&filter[bio][_eq]=Ada bio",
                Value::Null,
            )
            .await;
            if back == json!([{"bio": "Ada bio", "member": {"name": "Ada"}}]) {
                return Ok("a profile made in the dialog of the control was saved with Ada, and reads back from both sides".into());
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("the profile made in the form was not saved with the member".into())
}

/// The spare profile's form: choosing Ada is refused with a message under the field; choosing Bo works.
async fn second_link(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/content/profiles/1").await?;
    a.wait("[data-testid=field-member]").await?;
    a.choose("[data-testid=field-member]", "1").await?;
    a.click("[data-testid=save]").await?;
    // The refusal names the field (issue #256): it is said under the field, not in a banner.
    a.wait("[data-testid=field-member-error]").await?;
    let refused = a.text("[data-testid=field-member-error]").await?;
    if !refused.to_lowercase().contains("member") || refused.to_lowercase().contains("violates") {
        return Err(format!("the refusal says: {refused}"));
    }
    a.choose("[data-testid=field-member]", "2").await?;
    a.click("[data-testid=save]").await?;
    for _ in 0..60 {
        let read = t.data(token,
            "GET",
            "/items/profiles/1?fields=member.name",
            Value::Null,
        )
        .await;
        if read == json!({"member": {"name": "Bo"}}) {
            return Ok(format!("linking Ada's profile to a second member was refused (\"{}\"), Bo took the spare one", refused.replace("Something went wrong", "").trim()));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("the spare profile was not linked to Bo".into())
}

/// The profiles filtered by the member whose key the address spells `02`: a one-to-one is a link to one item, so its chip and its value box
/// name Bo, whose key is 2 (issue #1165). Before, the chip read `Member is “02”`.
async fn filter_by_member(a: &Admin) -> Result<String, String> {
    let chip = "(document.querySelector('[data-testid=filter-chip-edit]')?.innerText ?? 'no chip').trim()";
    let value = "(document.querySelector('[data-testid=filter-value]')?.innerText ?? 'no value box').trim()";
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.goto("/admin/content/profiles?filter=member~_eq~02").await?;
        if a.wait_until("Bo in the chip", &format!("{chip} === 'Member is Bo'")).await.is_err() {
            return Err(format!("the chip of a one-to-one reads {:?}", a.eval::<String>(chip).await?));
        }
        a.wait_until("Bo's profile only", "document.querySelectorAll('[data-testid=item-row]').length === 1").await?;
        a.click("[data-testid=filter-chip-edit]").await?;
        if a.wait_until("Bo in the value box", &format!("{value} === 'Bo'")).await.is_err() {
            return Err(format!("the value box of a one-to-one reads {:?}", a.eval::<String>(value).await?));
        }
        a.settled().await?;
        a.screenshot(&std::path::PathBuf::from(format!("shots/review-1165/one-to-one-{w}.png"))).await?;
        a.click("[data-testid=filter-done]").await?;
    }
    Ok("a filter on the one-to-one names the member in its chip and its value box, also for another spelling of the key".into())
}

/// Open the linked item from Ada's form, then unlink it and save.
async fn open_and_unlink(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/content/members/1").await?;
    a.wait("[data-testid=field-profile-open]").await?;
    a.click("[data-testid=field-profile-open]").await?;
    a.wait_until(
        "the profile form",
        "/\\/admin\\/content\\/profiles\\/\\d+$/.test(location.pathname)",
    )
    .await?;
    let opened = a.path().await;
    a.goto("/admin/content/members/1").await?;
    a.wait("[data-testid=field-profile-unlink]").await?;
    a.click("[data-testid=field-profile-unlink]").await?;
    a.click("[data-testid=save]").await?;
    for _ in 0..60 {
        let read = t.data(token,
            "GET",
            "/items/members/1?fields=profile",
            Value::Null,
        )
        .await;
        if read == json!({"profile": null}) {
            return Ok(format!(
                "Open went to {opened}; Unlink and Save left Ada with no profile"
            ));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("the profile is still linked after Unlink".into())
}

/// A many-to-one whose items share a target: the dialog lists them and changes nothing; after the fix it converts.
async fn convert(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    for (name, field) in [("orders", "number"), ("invoices", "label")] {
        let body = json!({"collection": name, "meta": {"id_type": "number"}, "fields": [{"field": field, "type": "string"}]});
        t.data(token, "POST", "/collections", body).await;
    }
    let link =
        json!({"kind": "m2o", "collection": "invoices", "related": "orders", "field": "order"});
    t.data(token, "POST", "/relations", link).await;
    t.data(token, "POST", "/items/orders", json!({"number": "A-1"})).await;
    for label in ["one", "two"] {
        t.data(token,
            "POST",
            "/items/invoices",
            json!({"label": label, "order": 1}),
        )
        .await;
    }
    a.goto("/admin/model/invoices").await?;
    a.wait("[data-testid=field-edit-order]").await?;
    a.click("[data-testid=field-edit-order]").await?;
    a.wait("[data-testid=convert-o2o]").await?;
    a.click("[data-testid=convert-o2o]").await?;
    a.wait("[data-testid=error-alert]").await?;
    let listed = a.text("[data-testid=error-alert]").await?;
    if !listed.contains("order 1 is held by items 1, 2") {
        return Err(format!("the dialog lists: {listed}"));
    }
    t.data(token,
        "PATCH",
        "/items/invoices/2",
        json!({"order": null}),
    )
    .await;
    a.click("[data-testid=convert-o2o]").await?;
    a.wait_toast("Now one-to-one").await?;
    let field = t.data(token, "GET", "/fields/invoices/order", Value::Null).await;
    if field["meta"]["kind"] != json!(["o2o"]) {
        return Err(format!("the field is {field}"));
    }
    Ok("the dialog listed the two invoices that share an order and changed nothing; after one was cleared it made the link one-to-one".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.then_drop(&["profiles", "members", "invoices", "orders"], async |token| {
        let made = build(a, t, token).await?;
        let form = make_in_the_form(a, t, token).await?;
        let second = second_link(a, t, token).await?;
        let filtered = filter_by_member(a).await?;
        let open = open_and_unlink(a, t, token).await?;
        let converted = convert(a, t, token).await?;
        Ok(format!("{made}; {form}; {second}; {filtered}; {open}; {converted}"))
    })
    .await
}

pub(crate) async fn one_to_one(a: &Admin, t: &Target, r: &mut Report) {
    let done = run(a, t).await;
    a.resize(1280, 800).await.ok();
    match done {
        Ok(d) => r.record("one-to-one", true, d),
        Err(e) => r.record("one-to-one", false, format!("{e} (at {})", a.path().await)),
    }
}

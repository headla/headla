//! What a changed grant or row policy names is still there when its turn comes (issue #501): a rename can have taken a key away since the
//! change was checked, and it moves only the permissions that are stored. A block of a field under its old key would block nothing, and
//! no database policy can be made from a condition on one, so whoever asked hears it instead.

use crate::query::condition_sql;
use headla_core::items::told;
use headla_core::{resources, ApiError, ApiResult, Grant, RowPolicy, Snapshot};

/// The collection or system area of the grant, and the fields its column list and its presets name.
pub(super) fn grant(snap: &Snapshot, g: &Grant) -> ApiResult<()> {
    let coll = &g.collection;
    if resources::is_resource(coll) {
        return Ok(());
    }
    let refuse = |why: String| Err(ApiError::invalid_payload(why));
    let Some(c) = snap.collection(coll) else {
        return refuse(format!(
            "\"{coll}\" is not a collection or system resource.",
            coll = told(coll)
        ));
    };
    let columns = g.columns.iter().flatten();
    let presets = g.presets.iter().flat_map(|p| p.keys());
    match columns.chain(presets).find(|f| c.field(f).is_none()) {
        Some(gone) => refuse(format!(
            "Field \"{gone}\" doesn't exist in \"{coll}\".",
            gone = told(gone),
            coll = told(coll)
        )),
        None => Ok(()),
    }
}

/// The collection of the row policy and every field its conditions name.
pub(super) fn row_policy(snap: &Snapshot, p: &RowPolicy) -> ApiResult<()> {
    for rule in [&p.using_expr, &p.check_expr].into_iter().flatten() {
        condition_sql(snap, &p.collection, rule)
            .map_err(|e| ApiError::invalid_payload(e.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::model::{Collection, Field, FieldType};
    use serde_json::{json, Value};

    fn model() -> Snapshot {
        Snapshot {
            collections: vec![Collection {
                collection: "posts".into(),
                fields: vec![Field::new("headline", FieldType::String)],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    /// Each part of a grant alone: its collection, its column list and its presets.
    #[test]
    fn a_grant_names_only_what_the_data_model_has() {
        let none = Value::Null;
        for (coll, column, presets, fits) in [
            ("posts", "headline", json!({"headline": "New"}), true),
            ("articles", "headline", none.clone(), false),
            ("posts", "title", none.clone(), false),
            ("posts", "headline", json!({"title": "New"}), false),
            ("headla:users", "email", none, true),
        ] {
            let asked = Grant {
                columns: Some(vec![column.into()]),
                presets: presets.as_object().cloned(),
                ..Grant::whole("r1", coll, "insert", "allow")
            };
            let answer = grant(&model(), &asked).map_err(|e| e.status());
            let expected = if fits { Ok(()) } else { Err(400) };
            assert_eq!(answer, expected, "{coll} {column} {presets}");
        }
    }

    #[test]
    fn both_conditions_of_a_row_policy_name_only_fields_of_the_collection() {
        let (now, gone) = (
            json!({"headline": {"_eq": 1}}),
            json!({"title": {"_eq": 1}}),
        );
        for (using, check, fits) in [
            (&now, &now, true),
            (&gone, &now, false),
            (&now, &gone, false),
        ] {
            let asked = RowPolicy {
                id: 0,
                role_id: "r1".into(),
                collection: "posts".into(),
                privilege: "update".into(),
                name: "Own".into(),
                using_expr: Some(using.clone()),
                check_expr: Some(check.clone()),
            };
            let answer = row_policy(&model(), &asked).map_err(|e| e.status());
            let expected = if fits { Ok(()) } else { Err(400) };
            assert_eq!(answer, expected, "{using} {check}");
        }
    }
}

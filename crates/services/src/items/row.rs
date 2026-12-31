//! Turning an item payload into checked column values (pure, no database).

use super::write::nested::resolve;
use headla_core::error::reason;
use headla_core::items::unknown;
use headla_core::model::recipes::m2m;
use headla_core::*;
use serde_json::{Map, Value};

/// The payload as an object, or 400.
pub fn payload(data: &Value) -> ApiResult<&Map<String, Value>> {
    data.as_object()
        .ok_or_else(|| ApiError::invalid_payload("Payload must be an object."))
}

/// The explicit `id` of a new item, if one was sent: a key of the collection's kind (a whole number, a UUID or a text key) that `caller` may
/// give. Every key a request gives is read here, so nobody but an administrator chooses a number key (issue #1851).
fn explicit_id(
    obj: &Map<String, Value>,
    c: &Collection,
    caller: &Caller,
) -> ApiResult<Option<Key>> {
    let v = match obj.get("id") {
        Some(Value::Null) | None => return Ok(None),
        Some(v) => v,
    };
    let kind = c.id_spec().key_kind();
    let message = || format!("\"id\" must be {}.", kind.described());
    let key = (kind.spec().read(v))
        .ok_or_else(|| ApiError::field_because("id", message(), reason::INVALID_VALUE))?;
    kind.spec().may_be_given(key, caller.superuser)?;
    Ok(Some(key))
}

/// The key of a new item of `c` that `caller` makes: the one the payload gives (`obj`; None for a row Headla makes itself), else a new one of the ID type.
/// None leaves the key to the database (numbers). A collection whose keys the person gives (text keys) refuses a new item without one.
pub fn new_item_key(
    obj: Option<&Map<String, Value>>,
    c: &Collection,
    caller: &Caller,
) -> ApiResult<Option<Key>> {
    let given = match obj {
        Some(obj) => explicit_id(obj, c, caller)?,
        None => None,
    };
    let spec = c.id_spec();
    match given {
        Some(k) => Ok(Some(k)),
        None if spec.given_by_person() => Err(ApiError::field_because(
            "id",
            format!("\"id\" is required: {}.", spec.key_kind().described()),
            reason::REQUIRED,
        )),
        None => Ok(spec.new_key()),
    }
}

/// The field to watch and the value it has to become, when `f` is filled in with the time when another field becomes a value (issue #317) and the
/// payload does not give `f` itself. The watched field has to be a short text of the collection.
fn publishing<'a>(
    c: &'a Collection,
    f: &'a Field,
    obj: &Map<String, Value>,
) -> Option<(&'a str, &'a str)> {
    let (watched, value) = f.set_when()?;
    let is_text = c
        .field(watched)
        .is_some_and(|w| w.field_type.api_name() == "string");
    (is_text && obj.get(&f.field).is_none_or(Value::is_null)).then_some((watched, value))
}

/// Every non-key column of a new item (a field with no column is written by the planner of nested changes): automatic values, else the payload value or the default.
pub fn insert_row(c: &Collection, obj: &Map<String, Value>) -> ApiResult<Row> {
    if let Some(key) = obj.keys().find(|k| c.field(k).is_none()) {
        let missing = unknown::written_field(key, &c.collection);
        return Err(ApiError::invalid_payload(missing));
    }
    let mut row = Row::new();
    for f in c.fields.iter().filter(|f| !f.is_pk() && f.has_column()) {
        let published = publishing(c, f, obj).is_some_and(|(watched, value)| {
            let given = obj
                .get(watched)
                .or_else(|| c.field(watched).map(|w| &w.default_value));
            given.and_then(Value::as_str) == Some(value)
        });
        let v = match f.kind.as_deref() {
            _ if published => ColumnValue::Now,
            Some("date-created") | Some("date-updated") => ColumnValue::Now,
            Some("user-created") | Some("user-updated") => ColumnValue::CurrentUser,
            Some("uuid") => ColumnValue::NewUuid,
            // The order of a junction's links: Headla writes it, whatever the payload says (issue #286).
            _ if m2m::is_link_order(c, f) => m2m::new_link_order(),
            _ => {
                let raw = obj
                    .get(&f.field)
                    .cloned()
                    .unwrap_or_else(|| f.default_value.clone());
                ColumnValue::Value(coerce(&c.collection, f, resolve(f, raw)?)?.into())
            }
        };
        row.push((f.clone(), v));
    }
    Ok(row)
}

/// The changed columns of an update, plus automatic "updated" columns.
/// The key, automatic fields and the `link_order` of a junction can't be set by hand and are ignored.
pub fn update_row(c: &Collection, obj: &Map<String, Value>) -> ApiResult<Row> {
    let mut row = Row::new();
    for (key, raw) in obj {
        let f = c
            .field(key)
            .ok_or_else(|| ApiError::invalid_payload(unknown::written_field(key, &c.collection)))?;
        // The order of a junction's links is Headla's to write, like the automatic fields (issue #286).
        if !f.is_auto() && !m2m::is_link_order(c, f) && f.has_column() {
            row.push((
                f.clone(),
                ColumnValue::Value(coerce(&c.collection, f, resolve(f, raw.clone())?)?.into()),
            ));
        }
    }
    for f in &c.fields {
        // A field that fills in with the time when another becomes a value: only an update that sets that other field to the value asks.
        if let Some((watched, value)) = publishing(c, f, obj) {
            if obj.get(watched).and_then(Value::as_str) == Some(value) {
                let (field, value) = (watched.to_string(), value.to_string());
                row.push((f.clone(), ColumnValue::NowWhenFirst { field, value }));
            }
        }
        match f.kind.as_deref() {
            Some("date-updated") => row.push((f.clone(), ColumnValue::Now)),
            Some("user-updated") => row.push((f.clone(), ColumnValue::CurrentUser)),
            _ => {}
        }
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn articles() -> Collection {
        let mut status = Field::new("status", FieldType::String);
        status.default_value = json!("draft");
        let mut updated = Field::new("date_updated", FieldType::DateTime);
        updated.kind = Some("date-updated".into());
        Collection {
            collection: "articles".into(),
            fields: vec![
                Field::primary_key(),
                status,
                Field::new("views", FieldType::Integer),
                updated,
            ],
            ..Default::default()
        }
    }

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn inserts_fill_defaults_and_automatic_values() {
        let row = insert_row(&articles(), &obj(json!({"views": "3"}))).unwrap_or_default();
        let values: Vec<(&str, &ColumnValue)> =
            row.iter().map(|(f, v)| (f.field.as_str(), v)).collect();
        assert_eq!(
            values,
            vec![
                ("status", &ColumnValue::Value(json!("draft").into())),
                ("views", &ColumnValue::Value(json!(3).into())),
                ("date_updated", &ColumnValue::Now),
            ]
        );
        assert!(insert_row(&articles(), &obj(json!({"nope": 1}))).is_err());
        assert!(insert_row(&articles(), &obj(json!({"views": "x"}))).is_err());
    }

    #[test]
    fn updates_skip_automatic_fields() {
        let row = update_row(
            &articles(),
            &obj(json!({"id": 9, "views": 4, "date_updated": "2020-01-01"})),
        )
        .unwrap_or_default();
        let names: Vec<&str> = row.iter().map(|(f, _)| f.field.as_str()).collect();
        assert_eq!(names, vec!["views", "date_updated"]);
        assert_eq!(row[1].1, ColumnValue::Now);
        let (sys, anon) = (Caller::system(None), Caller::anon());
        let given = |id: Value, who| explicit_id(&obj(json!({ "id": id })), &articles(), who);
        assert_eq!(given(json!(5), &sys), Ok(Some(Key::Number(5))));
        assert!(given(json!("x"), &sys).is_err());
        // Only an administrator gives a number key (issue #1851); an empty one is none.
        let refused = given(json!(5), &anon).map_err(|e| e.field_errors()[0].code);
        assert_eq!(refused, Err(reason::ADMINISTRATOR_ONLY));
        assert_eq!(given(Value::Null, &anon), Ok(None));
        assert!(payload(&json!([1])).is_err());
        // A collection of text keys refuses a new item without its key; a number collection leaves the key to the database.
        let pages = Collection {
            id_type: "text".into(),
            ..articles()
        };
        assert!(new_item_key(Some(&obj(json!({"views": 1}))), &pages, &sys).is_err());
        assert_eq!(new_item_key(None, &articles(), &anon).ok(), Some(None));
    }

    /// `articles()` with a date that is filled in when the status becomes published (issue #317).
    fn with_publish_date() -> Collection {
        let mut published = Field::new("published_on", FieldType::DateTime);
        published.control_options =
            json!({"set_when_field": "status", "set_when_value": "published"});
        let mut c = articles();
        c.fields.push(published);
        c
    }

    // The closest test is `inserts_fill_defaults_and_automatic_values`; it cannot be extended because it asserts every column of the rows of
    // `articles()`, which has no date with the options, and the update of a date that fills in is a case of its own.
    #[test]
    fn a_date_fills_in_when_the_status_becomes_published_and_not_when_it_was_given() {
        let c = with_publish_date();
        let at = |row: &Row| {
            row.iter()
                .find(|(f, _)| f.field == "published_on")
                .map(|(_, v)| v.clone())
        };
        let made = |v: Value| insert_row(&c, &obj(v)).unwrap_or_default();
        assert_eq!(
            at(&made(json!({"status": "published"}))),
            Some(ColumnValue::Now)
        );
        assert_eq!(
            at(&made(json!({"status": "draft"}))),
            Some(ColumnValue::Value(Value::Null.into()))
        );
        let given = made(json!({"status": "published", "published_on": "2026-01-02T03:04:00Z"}));
        assert!(matches!(at(&given), Some(ColumnValue::Value(v)) if *v != Value::Null));
        let publish = ColumnValue::NowWhenFirst {
            field: "status".into(),
            value: "published".into(),
        };
        let changed = |v: Value| update_row(&c, &obj(v)).unwrap_or_default();
        assert_eq!(at(&changed(json!({"status": "published"}))), Some(publish));
        assert_eq!(at(&changed(json!({"status": "draft"}))), None);
        assert_eq!(at(&changed(json!({"views": 3}))), None);
    }

    // The closest test is `inserts_fill_defaults_and_automatic_values`, whose collection has no links; a junction is a collection of its own.
    #[test]
    fn a_link_order_is_headlas_in_a_junction_and_a_persons_elsewhere() {
        let link = |name: &str| Field::new(name, FieldType::M2o);
        let order = Field::new(m2m::LINK_ORDER, FieldType::Uuid);
        let mut c = Collection {
            collection: "articles_tags".into(),
            fields: vec![Field::primary_key(), link("a"), link("b"), order],
            ..Default::default()
        };
        let sent = json!("8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60");
        let obj = obj(json!({ "link_order": sent }));
        let value = |row: ApiResult<Row>| {
            let row = row.unwrap_or_default().into_iter();
            row.filter(|(f, _)| f.field == m2m::LINK_ORDER)
                .map(|x| x.1)
                .next()
        };
        let own = Some(ColumnValue::Value(sent.into()));
        assert_eq!(value(insert_row(&c, &obj)), own);
        assert_eq!(value(update_row(&c, &obj)), own);
        c.indexes.push(Index {
            name: "pair".into(),
            fields: vec!["a".into(), "b".into()],
            unique: true,
        });
        let made = value(insert_row(&c, &obj));
        assert!(made.is_some() && made != own, "{made:?}");
        assert_eq!(value(update_row(&c, &obj)), None);
    }
}

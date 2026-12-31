//! What a click on a column header asks the API to sort by (issue #257): a plain column sorts as it is; a relation sorts by the label field of
//! the related item (`author.name`), so a list of articles reads in the order of their authors' names and not of the keys of the links.

use crate::app::state::{CollectionInfo, Schema};

/// The `sort` the API gets for the sort of a column (`author`, `-author`, `title`).
pub fn sort_for_api(
    info: &CollectionInfo,
    schema: &Schema,
    sort: Option<String>,
) -> Option<String> {
    let sort = sort?;
    let (minus, key) = match sort.strip_prefix('-') {
        Some(key) => ("-", key),
        None => ("", sort.as_str()),
    };
    let label = info
        .fields
        .iter()
        .find(|f| f.field == key && f.points_at_one())
        .and_then(|f| f.related.as_deref())
        .and_then(|name| schema.collection(name))
        .and_then(|c| c.label_field());
    Some(match label {
        Some(label) => format!("{minus}{key}.{label}"),
        None => sort,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::FieldInfo;

    fn field(name: &str, kind: &str, related: Option<&str>) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            kind: kind.into(),
            related: related.map(String::from),
            ..Default::default()
        }
    }

    fn library() -> (CollectionInfo, Schema) {
        let articles = CollectionInfo {
            name: "articles".into(),
            fields: vec![
                field("title", "string", None),
                field("author", "m2o", Some("authors")),
                field("tags", "m2m", Some("tags")),
            ],
            ..Default::default()
        };
        let authors = CollectionInfo {
            name: "authors".into(),
            fields: vec![field("id", "integer", None), field("name", "string", None)],
            ..Default::default()
        };
        let schema = Schema {
            collections: vec![articles.clone(), authors],
            ..Default::default()
        };
        (articles, schema)
    }

    #[test]
    fn a_relation_sorts_by_the_name_of_the_related_item_and_not_by_the_key_of_the_link() {
        let (info, schema) = library();
        let sort = |s: &str| sort_for_api(&info, &schema, Some(s.to_string()));
        assert_eq!(sort("author").as_deref(), Some("author.name"));
        assert_eq!(sort("-author").as_deref(), Some("-author.name"));
        assert_eq!(
            sort("title").as_deref(),
            Some("title"),
            "a plain column sorts as it is"
        );
        assert_eq!(sort("-title").as_deref(), Some("-title"));
        assert_eq!(sort("nope").as_deref(), Some("nope"));
        assert_eq!(sort_for_api(&info, &schema, None), None);
    }

    #[test]
    fn a_relation_whose_collection_has_no_label_sorts_by_its_key() {
        let (info, mut schema) = library();
        schema.collections[1].fields.retain(|f| f.kind != "string");
        assert_eq!(
            sort_for_api(&info, &schema, Some("author".into())).as_deref(),
            Some("author")
        );
    }
}

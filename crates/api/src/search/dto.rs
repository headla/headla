//! The project-wide search's DTOs: what a request asks (`search`, `limit`) and the groups of hits as the wire shapes of `headla-wire`.

use headla_core::search::everywhere::{per_collection, Group};
use headla_wire::search as wire;
use serde_json::Value;

/// The parameters of `GET /search` as the OpenAPI document describes them. Only a description: [`SearchAsked::read`] reads them.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQueryParams {
    /// What to look for: words (each has to be found), a phrase in double quotes, a UUID, a number, a day or yes or no, as in the `search` of a list.
    pub search: Option<String>,
    /// The most hits of each collection, 1 to 20 (5 when left out).
    #[param(minimum = 1, maximum = 20, default = 5)]
    pub limit: Option<u32>,
    /// The locale of the person (`en-US`, `de`): a day with the year last (`11/29/2026`) is read in the order it writes days in. When left out, the
    /// language the signed-in person chose; with neither, only the days that cannot be mixed up (`2026-11-29`, `2026/11/29`, `29.11.2026`) are read.
    pub locale: Option<String>,
}

/// What a request asks: the text and the hits of each collection.
#[derive(Debug, PartialEq)]
pub struct SearchAsked {
    pub search: String,
    pub per: usize,
    /// The locale the request names (a language tag), if any.
    pub locale: Option<String>,
}

impl SearchAsked {
    /// Read `search`, `limit` and `locale` from the query pairs (a request gives each once: `middleware::given_once`); a wrong `limit` or `locale` is a 400.
    pub fn read(pairs: &[(String, String)]) -> headla_core::ApiResult<SearchAsked> {
        let last = |key: &str| {
            pairs
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        let search = last("search").unwrap_or_default();
        headla_core::items::check_words(search)?;
        Ok(SearchAsked {
            search: search.to_string(),
            per: per_collection(last("limit"))?,
            locale: headla_core::users::language::locale_asked(last("locale").unwrap_or_default())?,
        })
    }
}

/// The groups as the API sends them; a group that cannot be written as JSON is an internal error, never an empty answer.
pub fn groups_json(groups: &[Group]) -> headla_core::ApiResult<Value> {
    let shapes: Vec<wire::Group> = groups
        .iter()
        .map(|g| wire::Group {
            collection: g.collection.clone(),
            matching: g.matching,
            hits: g
                .hits
                .iter()
                .map(|h| wire::Hit {
                    key: h.key.clone(),
                    title: h.title.clone(),
                    snippet: h.snippet.clone(),
                })
                .collect(),
        })
        .collect();
    serde_json::to_value(shapes)
        .map_err(|e| headla_core::ApiError::internal(format!("the search hits as JSON: {e}")))
}

#[cfg(test)]
mod tests {
    use super::SearchAsked;

    /// A query pair; the query readers of `headla-core` share a helper for this, but it exists only in that crate's tests.
    fn pair(key: &str, value: &str) -> (String, String) {
        (key.into(), value.into())
    }

    #[test]
    fn each_parameter_is_read_from_its_own_key_and_the_last_one_counts() {
        let asked = SearchAsked::read(&[
            pair("search", "first"),
            pair("limit", "3"),
            pair("search", "launch"),
            pair("fields", "id"),
            pair("locale", "de"),
            pair("locale", "en-GB"),
        ]);
        let want = SearchAsked {
            search: "launch".into(),
            per: 3,
            locale: Some("en-GB".into()),
        };
        assert_eq!(asked.ok(), Some(want));
        let plain = SearchAsked::read(&[pair("fields", "id")]);
        let want = SearchAsked {
            search: String::new(),
            per: 5,
            locale: None,
        };
        assert_eq!(plain.ok(), Some(want), "neither asked");
        // Issue #292: a locale that is not a language tag is refused, as in the search of a list.
        assert!(SearchAsked::read(&[pair("locale", "en_US")]).is_err());
        // Issue #1861: as many words as the search of a list may have.
        let words = |n: usize| SearchAsked::read(&[pair("search", &"a ".repeat(n))]);
        assert!(words(100).is_ok());
        let refused = words(101).unwrap_err();
        assert_eq!(refused.code(), "INVALID_QUERY_PARAMETER");
    }
}

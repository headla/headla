//! Query parameters of the items API: fields, filter, search, locale, sort, limit,
//! offset, page, count and aggregate.

use super::cursor::Cursor;
use super::json_once::json_param;
use super::max_limit::MaxLimit;
use super::told;
use crate::error::{ApiError, ApiResult};
use crate::time::DateOrder;
use serde_json::{json, Map, Value};

/// Default number of items returned when `limit` is not given.
pub const DEFAULT_LIMIT: i64 = 100;
/// The largest `limit`, and the most items one answer holds, unless the server sets another number (issue #1490).
pub const MAX_LIMIT: i64 = 10_000;
/// The most parts a parameter in brackets may have (`filter[a][_eq]` has two): as deep as `serde_json` reads the JSON form of a filter
/// (issue #1581). What reads the tree calls itself once for each level, so a depth without a limit ends the process.
const MAX_BRACKETS: usize = 127;
const AGGREGATES: [&str; 6] = ["count", "countDistinct", "sum", "avg", "min", "max"];

#[derive(Clone, Debug)]
pub struct Query {
    pub fields: Vec<String>,
    pub filter: Option<Value>,
    pub sort: Vec<String>,
    /// How many items to answer with; -1: as many as an answer holds (a list with more is refused, never cut).
    pub limit: i64,
    /// Did the request give a `limit`? A list the server has whole is answered whole without one ([`Query::page_of`]).
    pub limit_given: bool,
    /// The most items the answer holds, those a field links included.
    pub max_limit: MaxLimit,
    pub offset: usize,
    pub page: Option<usize>,
    pub search: Option<String>,
    /// Keyset paging (issue #525): `after=start` or `after=<cursor>`; the answer then carries the cursor of its next page.
    pub after: Option<Cursor>,
    /// The counts asked for with `count` (the registry [`super::counts`]: `all`, `matching`, `estimate`), or `*` for the
    /// exact ones.
    pub count: Vec<String>,
    /// (function, field) pairs, e.g. ("count", "*") or ("sum", "views").
    pub aggregate: Vec<(String, String)>,
    /// The fields of other collections the search goes through (set by the service from what the caller may read, never read from a request).
    pub search_through: Vec<super::search::Through>,
    /// The locale of the person who searches (`en-US`, `de`): a typed day of the search is read in the order it writes days in (issue #292).
    /// From `locale`, else the language the person chose; none when neither is known.
    pub locale: Option<String>,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            fields: vec!["*".into()],
            filter: None,
            sort: vec![],
            limit: DEFAULT_LIMIT,
            limit_given: false,
            max_limit: MaxLimit::default(),
            offset: 0,
            page: None,
            search: None,
            after: None,
            count: vec![],
            aggregate: vec![],
            search_through: vec![],
            locale: None,
        }
    }
}

fn split_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// `filter[a][b][_eq]` -> ["a", "b", "_eq"]; refused when it has more than [`MAX_BRACKETS`] parts. Every reader of a parameter in
/// brackets asks this one, so they share the limit.
pub(crate) fn bracket_path(key: &str, prefix: &str) -> ApiResult<Option<Vec<String>>> {
    let Some(rest) = key.strip_prefix(prefix) else {
        return Ok(None);
    };
    if !rest.is_empty() && !rest.starts_with('[') {
        return Ok(None);
    }
    let parts = rest.split('[').skip(1);
    if parts.clone().count() > MAX_BRACKETS {
        return Err(ApiError::invalid_query(format!(
            "\"{prefix}\" may have at most {MAX_BRACKETS} parts in brackets."
        )));
    }
    let bare = parts.map(|part| part.trim_end_matches(']').to_string());
    Ok(Some(bare.collect()))
}

fn insert_path(root: &mut Value, path: &[String], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        *root = value;
        return;
    };
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    if let Value::Object(obj) = root {
        insert_path(obj.entry(first.clone()).or_insert(Value::Null), rest, value);
    }
}

fn number<T: std::str::FromStr>(v: &str, message: &str) -> ApiResult<T> {
    v.trim()
        .parse()
        .map_err(|_| ApiError::invalid_query(message))
}

/// The value of `count`: a list of the counts of [`super::counts`] (or `*`); anything else is refused with what is allowed.
fn counts_asked(v: &str) -> ApiResult<Vec<String>> {
    let list = split_list(v);
    let known = |c: &String| c == "*" || super::counts::shared().get(c).is_some();
    if list.iter().all(known) {
        return Ok(list);
    }
    let names: Vec<String> = super::counts::shared()
        .ids()
        .map(|id| format!("\"{id}\""))
        .collect();
    Err(ApiError::invalid_query(format!(
        "\"count\" is a list of {}.",
        names.join(", ")
    )))
}

/// The rows before page `page` of `limit` rows: `(page - 1) * limit`. Pages count from 1 and page 0 is read as page 1
/// (issues #756 and #808); every list that pages uses this one rule. `None` when the product does not fit a `usize`.
pub fn rows_before_page(page: usize, limit: usize) -> Option<usize> {
    page.max(1).saturating_sub(1).checked_mul(limit)
}

impl Query {
    /// The order a typed day of the search is read in: the order of [`Query::locale`], or [`DateOrder::Ymd`] when it is not known.
    pub fn date_order(&self) -> DateOrder {
        self.locale.as_deref().map_or(DateOrder::Ymd, DateOrder::of)
    }

    /// Was this count asked for, by its name or (an exact count) by `*`?
    pub fn wants_count(&self, name: &str) -> bool {
        let in_star = super::counts::shared()
            .get(name)
            .is_some_and(|c| c.in_star());
        self.count
            .iter()
            .any(|m| m == name || (m == "*" && in_star))
    }

    /// The rows to skip: `(page - 1) * limit` when a page and a positive limit are given, else `offset`. Checked
    /// arithmetic (issue #770): an offset that does not fit the database's signed 64-bit OFFSET is an
    /// `INVALID_QUERY_PARAMETER` error, never a panic or a wrapped value. [`Query::parse`] already refuses such a query.
    /// Typed as the database's OFFSET (issue #818), so no caller converts it again.
    pub fn effective_offset(&self) -> ApiResult<i64> {
        let offset = match self.page {
            Some(p) if self.limit > 0 => usize::try_from(self.limit)
                .ok()
                .and_then(|l| rows_before_page(p, l)),
            _ => Some(self.offset),
        };
        offset.and_then(|o| i64::try_from(o).ok()).ok_or_else(|| {
            ApiError::invalid_query("\"page\" times \"limit\", or \"offset\", is too large.")
        })
    }

    /// Parse decoded query-string pairs; an answer holds at most [`MAX_LIMIT`] items.
    pub fn parse(pairs: &[(String, String)]) -> ApiResult<Query> {
        Query::parse_within(pairs, MaxLimit::default())
    }

    /// [`Query::parse`] on a server whose answers hold at most `max` items.
    pub fn parse_within(pairs: &[(String, String)], max: MaxLimit) -> ApiResult<Query> {
        let mut q = Query::within(max);
        let mut fields: Vec<String> = vec![];
        let mut filter_tree = Value::Null;
        for (k, v) in pairs {
            if matches!(k.as_str(), "fields" | "fields[]") {
                fields.extend(split_list(v));
            } else if !q.known(k, v)? {
                q.bracketed(k, v, &mut filter_tree)?;
            }
        }
        if !fields.is_empty() {
            q.fields = fields;
        }
        if !filter_tree.is_null() {
            q.filter = Some(match q.filter.take() {
                Some(f) => json!({"_and": [f, filter_tree]}),
                None => filter_tree,
            });
        }
        if let Some((func, _)) = q
            .aggregate
            .iter()
            .find(|(f, _)| !AGGREGATES.contains(&f.as_str()))
        {
            return Err(ApiError::invalid_query(format!(
                "Unknown aggregate function \"{func}\".",
                func = told(func)
            )));
        }
        q.max_limit.check(q.limit)?;
        q.effective_offset()?;
        q.check_after()?;
        super::query_size::check(&q)?;
        Ok(q)
    }

    /// One plain parameter. Returns false when the key is not one of them.
    fn known(&mut self, k: &str, v: &str) -> ApiResult<bool> {
        match k {
            "sort" | "sort[]" => self.sort.extend(split_list(v)),
            "limit" => {
                self.limit = number(v, "\"limit\" has to be a number.")?;
                self.limit_given = true;
                if self.limit < -1 {
                    return Err(ApiError::invalid_query("\"limit\" has to be -1 or more."));
                }
            }
            "offset" => self.offset = number(v, "\"offset\" has to be a positive number.")?,
            // Pages count from 1; `page=0` is read as page 1, as in release 0.1.0 (see `effective_offset`).
            "page" => {
                let message = "\"page\" has to be a whole number, 0 or more; 0 is read as 1.";
                self.page = Some(number(v, message)?);
            }
            "after" => self.after = Some(Cursor::parse(v)?),
            "search" => self.search = Some(v.to_string()).filter(|s| !s.is_empty()),
            "count" => self.count.extend(counts_asked(v)?),
            "locale" => self.locale = crate::users::language::locale_asked(v)?,
            "filter" => {
                let parsed = json_param("filter", v)?;
                if !parsed.is_object() {
                    return Err(ApiError::invalid_query("\"filter\" has to be an object."));
                }
                self.filter = Some(parsed);
            }
            "aggregate" => self.aggregate_json(&json_param("aggregate", v)?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A page by cursor is not also a page by number, an offset or an aggregate.
    fn check_after(&self) -> ApiResult<()> {
        let mixed = self.page.is_some() || self.offset > 0 || !self.aggregate.is_empty();
        if self.after.is_some() && mixed {
            return Err(ApiError::invalid_query(
                "\"after\" pages by cursor; leave out \"page\", \"offset\" and \"aggregate\".",
            ));
        }
        Ok(())
    }

    /// `aggregate={"sum": ["views"], "count": "*"}`
    fn aggregate_json(&mut self, parsed: &Value) {
        for (func, f) in parsed.as_object().into_iter().flatten() {
            let list = match f {
                Value::Array(a) => a
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect(),
                Value::String(s) => split_list(s),
                _ => vec![],
            };
            for f in list {
                self.aggregate.push((func.clone(), f));
            }
        }
    }

    /// `filter[a][_eq]=x` and `aggregate[sum]=views`.
    fn bracketed(&mut self, k: &str, v: &str, filter_tree: &mut Value) -> ApiResult<()> {
        if let Some(path) = bracket_path(k, "filter")? {
            insert_path(filter_tree, &path, Value::String(v.to_string()));
        } else if let Some(func) = bracket_path(k, "aggregate")?.and_then(|p| p.first().cloned()) {
            for f in split_list(v) {
                self.aggregate.push((func.clone(), f));
            }
        }
        Ok(())
    }
}

/// Query-string pairs as [`Query::parse`] and the other query readers take them; one helper for the tests of all of them.
#[cfg(test)]
pub(crate) fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;

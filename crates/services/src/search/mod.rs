//! SearchService: the project-wide search (issue #29, `GET /search`). It asks the ordinary read of every collection the caller may read
//! (`ItemService::list` with `search`), so the grants, the column grants and the row policies of PostgreSQL decide what is found, exactly as in
//! the list of that collection; the hits of a collection come ranked by that read. Only the key, the title and the searchable text fields the
//! caller may read are asked for.

use crate::items::{display_of, ItemService};
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::visible;
use headla_core::search::everywhere::{hit, Group};
use headla_core::*;
use headla_db::Repositories;
use std::sync::Arc;

pub struct SearchService {
    ctx: Arc<Context>,
    items: ItemService,
}

crate::opaque_debug!(SearchService);

impl CrudService for SearchService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The search service, reading through its own item service.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> SearchService {
    SearchService {
        ctx: ctx.clone(),
        items: crate::items::build(ctx, repos),
    }
}

/// What to ask of one collection (`c` whole, `seen` as the caller may read it): the title field, only when the caller may read it (another column
/// never takes its place), and the fields the search looks at ([`Collection::searched`], so also a hidden field whose search is on) whose type
/// shows a hit as a line of its text.
fn asked_of(c: &Collection, seen: &Collection) -> (Option<String>, Vec<String>) {
    let title = display_of(c)
        .filter(|f| seen.field(&f.field).is_some())
        .map(|f| f.field.clone());
    let texts = seen
        .searched()
        .filter(|f| f.field_type.shown_as_text())
        .map(|f| f.field.clone())
        .collect();
    (title, texts)
}

/// What a search asks of each collection: the input, the locale its days are read in, the most hits and the terms of the input.
#[derive(Clone, Copy)]
struct Asked<'a> {
    input: &'a str,
    locale: Option<&'a str>,
    per: usize,
    terms: &'a [String],
}

impl SearchService {
    /// The hits of `input` in every collection the caller may read, at most `per` of each, best first; a collection with no hit is left out, and
    /// an input with no term finds nothing. A collection whose read fails (a table changed behind Headla's back, a statement that ran out of
    /// time) is left out and logged, so the others are still found. One whose hits hold more text than an answer gives fewer of them.
    pub async fn everywhere(
        &self,
        input: &str,
        locale: Option<&str>,
        per: usize,
        caller: &Caller,
    ) -> ApiResult<Vec<Group>> {
        let terms = headla_core::items::search::terms(input);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let a = self.access().await?;
        let mut groups = Vec::new();
        let readable = a.snap.collections.iter().filter(|c| !c.is_single);
        for c in readable.filter(|c| a.can(caller, &c.collection, "select")) {
            let asked = Asked {
                input,
                locale,
                per,
                terms: &terms,
            };
            match self.group(c, &asked, caller).await {
                Ok(Some(g)) => groups.push(g),
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!(collection = %c.collection, error = %e, "search: a collection could not be read")
                }
            }
        }
        Ok(groups)
    }

    /// The hits of one collection, or None when it has none.
    async fn group(
        &self,
        c: &Collection,
        asked: &Asked<'_>,
        caller: &Caller,
    ) -> ApiResult<Option<Group>> {
        let Asked {
            input,
            locale,
            per,
            terms,
        } = *asked;
        let a = self.access().await?;
        let seen = visible(&a.snap, c, caller, "select");
        if seen.field("id").is_none() {
            return Ok(None);
        }
        let (title, texts) = asked_of(c, &seen);
        let mut fields = vec!["id".to_string()];
        for f in title.iter().chain(&texts) {
            if !fields.contains(f) {
                fields.push(f.clone());
            }
        }
        let q = Query {
            fields,
            search: Some(input.to_string()),
            locale: locale.map(str::to_string),
            limit: i64::try_from(per).unwrap_or(i64::MAX),
            count: vec!["matching".into()],
            ..Query::default()
        };
        let (data, count) = self.items.list_that_fits(&c.collection, &q, caller).await?;
        let matching = count["matching"].as_i64().unwrap_or(0);
        let rows = data.as_array().cloned().unwrap_or_default();
        if matching == 0 || rows.is_empty() {
            return Ok(None);
        }
        let hits = rows
            .iter()
            .map(|r| hit(r, title.as_deref(), &texts, terms))
            .collect();
        Ok(Some(Group {
            collection: c.collection.clone(),
            matching,
            hits,
        }))
    }
}

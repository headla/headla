//! Search across a collection's columns and ORDER BY from `sort`.

use super::full_text::letters_or_words;
use super::types;
use super::{needs_column, tcol};
use headla_core::items::search::{self, Shape, Through};
use headla_core::items::unknown::sort_field;
use headla_core::time::DateOrder;
use headla_core::*;
use sea_query::{
    Alias, Condition, Expr, ExprTrait, NullOrdering, Order, Query, SelectStatement,
    SubQueryStatement,
};

/// A link that a term of a search goes through, and how PostgreSQL may look behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedLink {
    pub link: Through,
    /// Look up the related item of each row by its key, and never read the whole related table: right for few rows. Without it PostgreSQL
    /// chooses, which is faster for many rows (issue #1831).
    pub by_key: bool,
}

/// The search of a list (issue #105): the input is cut into terms (a quoted phrase stays together) and every term has to match some searchable field
/// (AND across terms, OR across fields). A term matches a field by what the field's type can make of it: text anywhere in a text field, a UUID
/// exactly in a UUID field, a number exactly in a number field, a day in a date-and-time field, yes or no in a boolean field; and a field of
/// another collection by the title of the item it links to (`links`: those of each term, in the order of the terms). Only the fields of `c` that are searchable are looked at, and `c` is the
/// collection as the caller may read it, so a column the caller cannot read is never matched. An input with no term finds everything. A day
/// with the year last (`29/11/2026`) is read in `order`, the order the person writes days in (issue #292).
pub fn search_cond(
    c: &Collection,
    alias: &str,
    search: &str,
    links: &[Vec<SearchedLink>],
    order: DateOrder,
) -> Condition {
    let mut all = Condition::all();
    for (at, term) in search::terms(search).iter().enumerate() {
        let links = links.get(at).map_or(&[][..], Vec::as_slice);
        all = all.add(term_cond(c, alias, &search::shape(term, order), links));
    }
    all
}

/// One term: some field has it.
fn term_cond(c: &Collection, alias: &str, term: &Shape, links: &[SearchedLink]) -> Condition {
    let mut any = Condition::any();
    let mut used = false;
    for f in c.searched() {
        let (ty, col) = (types::of(f.field_type), tcol(alias, &f.field));
        let found = ty.search(col.clone(), term, f).map(|letters| {
            if ty.full_text() && f.full_text {
                letters_or_words(letters, col, &term.text, c.language())
            } else {
                letters
            }
        });
        if let Some(e) = found {
            any = any.add(e);
            used = true;
        }
    }
    for link in links.iter().filter(|l| goes_through(c, &l.link)) {
        any = any.add(linked_title(alias, link, term));
        used = true;
    }
    if used {
        any
    } else {
        Condition::all().add(Expr::val(false))
    }
}

/// Does a search of `c` go through `link`: is its field searched, and does it have a column to compare with the key of the related item?
pub fn goes_through(c: &Collection, link: &Through) -> bool {
    c.field(&link.field)
        .is_some_and(|f| f.searchable && f.has_column())
}

/// Is there an item of the related collection of `link` (as `r`) that has `term` in its title, and the key `key` when one is asked for?
fn titled(link: &Through, term: &str, key: Option<Expr>) -> SelectStatement {
    let related = Alias::new("r");
    let title = Expr::col((related.clone(), Alias::new(link.display.as_str())));
    let of_key = key.map(|key| Expr::col((related.clone(), Alias::new("id"))).eq(key));
    let mut sub = Query::select();
    sub.expr(Expr::cust("1"))
        .from_as(Alias::new(link.collection.as_str()), related)
        .and_where_option(of_key)
        .and_where(types::ilike(title, term));
    sub
}

/// Does any item of the related collection of `link` have `term` in its title?
pub fn any_titled(link: &Through, term: &str) -> Expr {
    Expr::exists(titled(link, term, None))
}

/// The item a link points to has the term in its title: one `EXISTS` over the related table, which PostgreSQL answers with the row policies of the
/// caller's role. No index answers it, and one part of an OR without an index makes PostgreSQL read the whole table, so in a large
/// collection it is written only for a term that [`any_titled`] finds (`repositories/items/linked_terms.rs`).
///
/// PostgreSQL may turn an `EXISTS` in an OR into a hash of every related item with the term, which reads the whole related table. It does not do
/// so for a subquery with an `OFFSET`, and `OFFSET 0` changes nothing else, so that is how a link says `by_key`.
fn linked_title(alias: &str, SearchedLink { link, by_key }: &SearchedLink, term: &Shape) -> Expr {
    let mut sub = titled(link, &term.text, Some(tcol(alias, &link.field)));
    if *by_key {
        sub.offset(0);
    }
    Expr::exists(sub)
}

/// ORDER BY: `-field` sorts descending; text sorts ignore case; nulls first when ascending. A relation sorts by a field of the related item
/// when the key is `relation.field` (`author.name`), which [`apply_order_in`] can follow.
pub fn apply_order(
    sel: &mut SelectStatement,
    c: &Collection,
    alias: &str,
    sort: &[String],
) -> ApiResult<()> {
    apply_order_in(sel, c, alias, sort, None)
}

/// The value a key sorts by, and the column it needs: a field of the collection, or (given the `snap` to look in) a field of the item that
/// a relation of the collection links to.
fn sort_expr(c: &Collection, alias: &str, field: &str, snap: Option<&Snapshot>) -> ApiResult<Expr> {
    let unknown = || ApiError::invalid_query(sort_field(field));
    let Some((relation, inner)) = field.split_once('.') else {
        let f = c.field(field).ok_or_else(unknown)?;
        needs_column(f, "sort by")?;
        return Ok(types::of(f.field_type).sort_expr(tcol(alias, &f.field)));
    };
    let link = c
        .field(relation)
        .filter(|f| f.has_column() && f.field_type.is_relation());
    let target = link
        .and_then(|f| f.related_collection.as_deref())
        .zip(snap)
        .and_then(|(name, snap)| snap.collection(name));
    let (Some(link), Some(target)) = (link, target) else {
        return Err(unknown());
    };
    let f = target.field(inner).ok_or_else(unknown)?;
    needs_column(f, "sort by")?;
    let value = types::of(f.field_type).sort_expr(tcol("r", &f.field));
    let found = Query::select()
        .expr(value)
        .from_as(Alias::new(target.collection.as_str()), Alias::new("r"))
        .and_where(tcol("r", "id").equals((Alias::new(alias), Alias::new(link.field.as_str()))))
        .limit(1)
        .to_owned();
    Ok(Expr::SubQuery(
        None,
        Box::new(SubQueryStatement::SelectStatement(found)),
    ))
}

/// [`apply_order`], able to sort by a field of a related item (the collections to look in are `snap`).
pub fn apply_order_in(
    sel: &mut SelectStatement,
    c: &Collection,
    alias: &str,
    sort: &[String],
    snap: Option<&Snapshot>,
) -> ApiResult<()> {
    for s in sort {
        let (field, desc) = match s.strip_prefix('-') {
            Some(f) => (f, true),
            None => (s.as_str(), false),
        };
        let expr = sort_expr(c, alias, field, snap)?;
        let order = if desc { Order::Desc } else { Order::Asc };
        if field == "id" {
            // The key is never null: sorted as its primary key index reads it, so the index answers the order (issue #525).
            sel.order_by_expr(expr, order);
        } else {
            let nulls = if desc {
                NullOrdering::Last
            } else {
                NullOrdering::First
            };
            sel.order_by_expr_with_nulls(expr, order, nulls);
        }
    }
    sel.order_by_expr(tcol(alias, "id"), Order::Asc);
    Ok(())
}

//! The full-text part of the search (issue #29, PostgreSQL 16 documentation, chapter 12 "Full Text Search"): a text as a `tsvector` in the search
//! language of its collection (issue #293, `Collection::language`), a term as a `websearch_to_tsquery` of its words in quotes, and the rank
//! of a row. The language is written
//! into the SQL, because the index is used only for the same constant configuration; it is a plain name checked by
//! `headla_core::search::language` (anything else is read as `simple`), never a value of a request, and the term is always bound. The index
//! that answers [`matches`] is made by `repositories::model::full_text` on the same expression as [`vector`].

use super::tcol;
use super::types;
use headla_core::items::search;
use headla_core::search::language;
use headla_core::Collection;
use sea_query::{Expr, ExprTrait};

/// How many letters of a text its words are read from. PostgreSQL refuses a `tsvector` over 1 MB, and a text of 50,000 letters makes at most
/// about 550 kB (11 bytes a letter: four-byte letters in pairs joined by a hyphen, each pair three words), so a text of any length saves, starts
/// and is searched; a word after these letters is still found by its letters ([`letters_or_words`]).
pub const WORDS_FROM: i32 = 50_000;

/// `to_tsvector('<language>'::regconfig, left(col, WORDS_FROM))`: the expression the GIN index of a long text is made on.
pub fn vector(col: Expr, lang: &str) -> Expr {
    let lang = language::or_default(lang);
    Expr::cust_with_exprs(
        format!("to_tsvector('{lang}'::regconfig, left($1, {WORDS_FROM}))"),
        [col],
    )
}

/// `websearch_to_tsquery('<language>'::regconfig, $term)`: the words of a term, in their order. The term goes in double quotes (any quote
/// in it becomes a space), so a term is always its words and never the operators of a web search: "-rust" or "or" is a word, not "without
/// rust" (which, OR-ed with the letters, would find nearly every row).
fn query(text: &str, lang: &str) -> Expr {
    let lang = language::or_default(lang);
    Expr::cust_with_exprs(
        format!("websearch_to_tsquery('{lang}'::regconfig, $1)"),
        [Expr::val(quoted(text))],
    )
}

/// `text` in double quotes, with every double quote in it made a space.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', " "))
}

/// The column has the words of the term in `lang` (the GIN index of [`vector`] answers it).
pub fn matches(col: Expr, text: &str, lang: &str) -> Expr {
    Expr::cust_with_exprs("$1 @@ $2", [vector(col, lang), query(text, lang)])
}

/// A term in a long text of a collection searched in `lang`: what its type finds by the letters (`letters`, an `ILIKE`, so nothing the search
/// found before is lost) or the words through the `tsvector` (its GIN index answers it).
pub fn letters_or_words(letters: Expr, col: Expr, text: &str, lang: &str) -> Expr {
    letters.or(matches(col, text, lang))
}

/// How much the words of the term weigh in the column, with the weight of its kind of text (`A` a short text, `D` a long one); 0 for no value.
pub fn rank(col: Expr, text: &str, weight: char, lang: &str) -> Expr {
    let value = Expr::cust_with_exprs("coalesce($1, '')", [col]);
    Expr::cust_with_exprs(
        format!("ts_rank(setweight($1, '{weight}'), $2)"),
        [vector(value, lang), query(text, lang)],
    )
}

/// The rank of a row for `search` (the sum over its terms and the text columns among the fields the search looks at, [`Collection::searched`], of `c`, which is the collection as the caller may read
/// it); None when there is no term or no text column to rank by.
pub fn rank_expr(c: &Collection, alias: &str, search_input: &str) -> Option<Expr> {
    // A long text whose `full_text` switch is off is found by its letters only, so it is not ranked by its words either (review of #293).
    let fields: Vec<_> = c
        .searched()
        .filter(|f| f.full_text || !types::of(f.field_type).full_text())
        .collect();
    let mut sum: Option<Expr> = None;
    for term in search::terms(search_input) {
        for f in &fields {
            let weight = types::of(f.field_type).rank_weight();
            if let Some(r) = weight.map(|w| rank(tcol(alias, &f.field), &term, w, c.language())) {
                sum = Some(match sum {
                    Some(s) => s.add(r),
                    None => r,
                });
            }
        }
    }
    sum
}

#[cfg(test)]
#[path = "full_text_tests.rs"]
mod tests;

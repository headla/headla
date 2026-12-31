//! Where the person is in a collection's list, kept in the query string of the address (issue #257): the page, the page size, the search, the sort
//! and the filters. Back and reload then bring the person to the same place: `?page=2&search=release&sort=-title&filter=status~_eq~draft`.
//! Pure text in and out, so it is unit-tested; the page reads it once when the list opens and writes it (without a new history entry) when
//! something changes.

use super::filters::Filter;
/// Read a percent-encoded part (`+` is a space).
pub use headla_core::net::percent::decode;
/// Percent-encode a part of a query (everything but letters, digits and `-._~`).
pub use headla_core::net::percent::encode;

/// The place in a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub page: usize,
    /// Rows per page; None: the person's saved choice.
    pub size: Option<usize>,
    pub search: String,
    /// The column sorted by and whether it is descending (`-title`).
    pub sort: Option<(String, bool)>,
    pub filters: Vec<Filter>,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            page: 1,
            size: None,
            search: String::new(),
            sort: None,
            filters: vec![],
        }
    }
}

/// The most rows of a page the address may ask for (the footer offers up to 100).
const MOST: usize = 100;
/// The most filters the address may carry.
const FILTERS: usize = 20;

/// The place an address asks for (`query` with or without its `?`). What is not understood is left out, so a made-up address is the
/// first page of an unfiltered list.
pub fn read(query: &str) -> Place {
    let mut place = Place::default();
    for pair in query
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = decode(value);
        match key {
            "page" => place.page = value.parse().ok().filter(|p| *p >= 1).unwrap_or(1),
            "size" => place.size = value.parse().ok().filter(|n| (1..=MOST).contains(n)),
            "search" => place.search = value,
            "sort" => {
                let desc = value.starts_with('-');
                let key = value.trim_start_matches('-');
                place.sort = (!key.is_empty()).then(|| (key.to_string(), desc));
            }
            "filter" if place.filters.len() < FILTERS => place.filters.extend(filter_of(&value)),
            _ => {}
        }
    }
    place
}

/// `field~op~value` as a filter (the value may hold `~`); `2.field~op~value` is an alternative in group 2 (issue #40).
fn filter_of(text: &str) -> Option<Filter> {
    let mut parts = text.splitn(3, '~');
    let (field, op, value) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
    let (or, field) = match field.split_once('.') {
        Some((n, rest)) if n.parse::<u8>().is_ok() => (n.parse().unwrap_or(0), rest),
        _ => (0, field),
    };
    (!field.is_empty() && !op.is_empty()).then(|| Filter {
        field: field.into(),
        op: op.into(),
        value: value.into(),
        or,
    })
}

/// The query string for a place, with its `?`: empty for the first page of the list as it opens (no search, no sort, no filter, the saved size).
pub fn write(place: &Place) -> String {
    let mut parts: Vec<String> = vec![];
    if place.page > 1 {
        parts.push(format!("page={}", place.page));
    }
    if let Some(size) = place.size {
        parts.push(format!("size={size}"));
    }
    if !place.search.is_empty() {
        parts.push(format!("search={}", encode(&place.search)));
    }
    if let Some((key, desc)) = &place.sort {
        parts.push(format!(
            "sort={}{}",
            if *desc { "-" } else { "" },
            encode(key)
        ));
    }
    for f in &place.filters {
        parts.push(format!(
            "filter={}",
            encode(&format!(
                "{}{}~{}~{}",
                if f.or > 0 {
                    format!("{}.", f.or)
                } else {
                    String::new()
                },
                f.field,
                f.op,
                f.value
            ))
        ));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("?{}", parts.join("&"))
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;

//! The keyboard rules of a listbox, as plain functions (WAI-ARIA Authoring Practices, "Listbox"
//! and "Select-Only Combobox"): which option the arrow keys, Home, End, Page Up and Page Down move
//! to (never onto a disabled one), what type-ahead finds, and how a search narrows the options.

/// A move of the active option.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Next,
    Prev,
    First,
    Last,
    PageDown,
    PageUp,
}

/// The move a key asks for.
pub fn move_of(key: &str) -> Option<Move> {
    Some(match key {
        "ArrowDown" => Move::Next,
        "ArrowUp" => Move::Prev,
        "Home" => Move::First,
        "End" => Move::Last,
        "PageDown" => Move::PageDown,
        "PageUp" => Move::PageUp,
        _ => return None,
    })
}

/// How far Page Up and Page Down jump.
const PAGE: usize = 10;

/// The option reached from `active` by `m`, skipping disabled options (`enabled[i]` is false for
/// them). The ends stop: past the last option the last one stays. None when nothing is enabled.
pub fn step(active: Option<usize>, enabled: &[bool], m: Move) -> Option<usize> {
    let last = enabled.len().checked_sub(1)?;
    let ok = |i: &usize| enabled.get(*i).copied().unwrap_or(false);
    let from = active.unwrap_or(0).min(last);
    let target = match m {
        Move::First => 0,
        Move::Last => last,
        Move::Next => active.map_or(0, |a| (a + 1).min(last)),
        Move::Prev => active.map_or(last, |a| a.saturating_sub(1)),
        Move::PageDown => (from + PAGE).min(last),
        Move::PageUp => from.saturating_sub(PAGE),
    };
    let forward = matches!(m, Move::Next | Move::First | Move::PageDown);
    let order: Vec<usize> = if forward {
        (target..=last).chain((0..target).rev()).collect()
    } else {
        (0..=target).rev().chain(target + 1..=last).collect()
    };
    order.into_iter().find(ok).or(active.filter(ok))
}

/// Type-ahead (select-only combobox): the first option whose label starts with what was typed;
/// the same character typed again cycles through the options that start with it. `from` is the
/// active option; the search starts after it for a repeated character and at it otherwise.
pub fn type_ahead(
    labels: &[&str],
    enabled: &[bool],
    from: Option<usize>,
    typed: &str,
) -> Option<usize> {
    let typed = typed.to_lowercase();
    let first = typed.chars().next()?;
    let same = typed.chars().all(|c| c == first) && typed.chars().count() > 1;
    let (needle, start) = if same {
        (first.to_string(), from.map_or(0, |f| f + 1))
    } else {
        (typed.clone(), from.unwrap_or(0))
    };
    let n = labels.len();
    (0..n)
        .map(|k| (start + k) % n.max(1))
        .find(|&i| {
            enabled.get(i).copied().unwrap_or(false)
                && labels[i].to_lowercase().starts_with(&needle)
        })
        .or_else(|| {
            (!same && typed.chars().count() > 1)
                .then(|| {
                    (0..n).find(|&i| {
                        enabled.get(i).copied().unwrap_or(false)
                            && labels[i].to_lowercase().starts_with(&typed)
                    })
                })
                .flatten()
        })
}

/// The indexes of the options a search keeps: those whose label contains every word typed, in any
/// case. An empty search keeps all.
pub fn filter(labels: &[&str], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    (0..labels.len())
        .filter(|&i| {
            let l = labels[i].to_lowercase();
            words.iter().all(|w| l.contains(w.as_str()))
        })
        .collect()
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;

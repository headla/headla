//! Moving a field up or down in the list of a collection (issue #4): the new order of the names, or none when the field
//! cannot go that way. The primary key stays first.

/// `order` with `field` one place up (or down), or None at the edge or for the primary key.
pub fn moved(order: &[String], field: &str, down: bool) -> Option<Vec<String>> {
    let at = order.iter().position(|f| f == field)?;
    if field == "id" {
        return None;
    }
    let to = if down { at + 1 } else { at.checked_sub(1)? };
    // The primary key keeps the first place.
    if to == 0 || to >= order.len() {
        return None;
    }
    let mut next = order.to_vec();
    next.swap(at, to);
    Some(next)
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;

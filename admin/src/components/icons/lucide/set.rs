//! The Lucide icon set (ISC licence, see `assets/lucide/LICENSE.txt`): look an
//! icon up by name, search by name and keywords, and group by category. Pure
//! logic, so it is unit-tested.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::rc::Rc;

/// One icon: the SVG shapes inside a 24x24 box, keywords and categories.
#[derive(Debug, Clone, PartialEq)]
pub struct IconData {
    pub inner: String,
    pub tags: String,
    pub categories: Vec<String>,
}

/// `{"icons": {"name": ["<path …/>", "keywords", "category category"]}}`
#[derive(Deserialize)]
struct File {
    icons: BTreeMap<String, (String, String, String)>,
}

/// Every icon, shared cheaply between components.
#[derive(Debug, Clone)]
pub struct IconSet(Rc<BTreeMap<String, IconData>>);

/// Two sets are equal when they are the same loaded set (comparing every
/// shape would be slow).
impl PartialEq for IconSet {
    fn eq(&self, other: &IconSet) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl IconSet {
    pub fn parse(json: &str) -> Result<IconSet, String> {
        let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let icons = file
            .icons
            .into_iter()
            .map(|(name, (inner, tags, cats))| {
                let categories = cats.split_whitespace().map(String::from).collect();
                (
                    name,
                    IconData {
                        inner,
                        tags,
                        categories,
                    },
                )
            })
            .collect();
        Ok(IconSet(Rc::new(icons)))
    }

    pub fn get(&self, name: &str) -> Option<&IconData> {
        self.0.get(name)
    }

    /// How many icons the set holds.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Every category, sorted.
    pub fn categories(&self) -> Vec<String> {
        let mut all: Vec<String> = self.0.values().flat_map(|i| i.categories.clone()).collect();
        all.sort();
        all.dedup();
        all
    }

    /// Names that match every word of `query` (in the name or the keywords),
    /// best first: exact name, name starts with, name contains, keyword. Only
    /// icons of `category` when one is given. At most `limit` names.
    pub fn search(&self, query: &str, category: Option<&str>, limit: usize) -> Vec<String> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut hits: Vec<(u8, &String)> = vec![];
        for (name, icon) in self.0.iter() {
            if category.is_some_and(|c| !icon.categories.iter().any(|x| x == c)) {
                continue;
            }
            if let Some(rank) = rank(name, &icon.tags, &words) {
                hits.push((rank, name));
            }
        }
        hits.sort();
        hits.into_iter()
            .take(limit)
            .map(|(_, n)| n.clone())
            .collect()
    }
}

/// How well an icon matches all words (lower is better); None = no match.
fn rank(name: &str, tags: &str, words: &[String]) -> Option<u8> {
    if words.is_empty() {
        return Some(0);
    }
    let mut worst = 0;
    for w in words {
        let r = if name == w {
            0
        } else if name.starts_with(w.as_str()) {
            1
        } else if name.contains(w.as_str()) {
            2
        } else if tags.split_whitespace().any(|t| t.starts_with(w.as_str())) {
            3
        } else {
            return None;
        };
        worst = worst.max(r);
    }
    Some(worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> IconSet {
        let json = r#"{"icons": {
            "file-text": ["<path d=\"M1 1\"/>", "document page", "files text"],
            "file": ["<path d=\"M2 2\"/>", "document", "files"],
            "users": ["<path d=\"M3 3\"/>", "people group", "people account"],
            "user": ["<path d=\"M4 4\"/>", "person account", "people account"]
        }}"#;
        IconSet::parse(json).unwrap_or_else(|_| IconSet(Rc::default()))
    }

    #[test]
    fn the_file_is_parsed_into_icons_with_categories() {
        let s = set();
        assert_eq!(s.count(), 4);
        assert_eq!(
            s.get("users").map(|i| i.categories.clone()),
            Some(vec!["people".into(), "account".into()])
        );
        assert!(s.get("nope").is_none());
        assert_eq!(s.categories(), ["account", "files", "people", "text"]);
        assert!(IconSet::parse("{").is_err());
    }

    #[test]
    fn the_shipped_set_parses_and_has_the_icons_the_demo_uses() {
        let s = IconSet::parse(include_str!("../../../../assets/lucide/icons.json"));
        let s = s.unwrap_or_else(|_| IconSet(Rc::default()));
        assert!(s.count() > 1000, "{} icons", s.count());
        for name in ["file-text", "users", "settings", "folder", "plus"] {
            assert!(s.get(name).is_some(), "{name}");
        }
        assert!(s.categories().contains(&"files".to_string()));
    }

    #[test]
    fn search_ranks_name_before_keyword_and_needs_every_word() {
        let s = set();
        assert_eq!(s.search("user", None, 10), ["user", "users"]);
        assert_eq!(
            s.search("document", None, 10),
            ["file", "file-text"],
            "keywords match"
        );
        assert_eq!(s.search("file text", None, 10), ["file-text"]);
        assert_eq!(s.search("zzz", None, 10), Vec::<String>::new());
        assert_eq!(
            s.search("", None, 2).len(),
            2,
            "no query lists icons up to the limit"
        );
    }

    #[test]
    fn a_category_narrows_the_search() {
        let s = set();
        assert_eq!(s.search("", Some("people"), 10), ["user", "users"]);
        assert_eq!(
            s.search("document", Some("people"), 10),
            Vec::<String>::new()
        );
    }
}

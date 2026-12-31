//! Slugs (issue #278): the part of an address that names a thing, `hello-world-unicode`. A slug is lower-case letters and digits in groups
//! that are joined by single hyphens, with no hyphen at either end. [`slugify`] turns any text into one (accents are written without them,
//! `ß` as `ss`, spaces and symbols become one hyphen); [`slugify_typing`] is the same for text that is being typed, and keeps the hyphen
//! that ends it, so `hello ` can go on as `hello-world`; [`is_slug`] is the pattern the server holds a slug field to. Letters of scripts that have no
//! Latin form here (Cyrillic, Chinese, ...) are symbols to it: they separate and do not stay.

/// The Latin letters with a mark, and the letters that are written with two (`æ`, `ß`), as letters of the slug.
fn fold(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' => "t",
        'þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        // Vietnamese, whose letters carry a second mark.
        '\u{1ea0}'..='\u{1eb7}' => "a",
        '\u{1eb8}'..='\u{1ec7}' => "e",
        '\u{1ec8}'..='\u{1ecb}' => "i",
        '\u{1ecc}'..='\u{1ee3}' => "o",
        '\u{1ee4}'..='\u{1ef1}' => "u",
        '\u{1ef2}'..='\u{1ef9}' => "y",
        _ => return None,
    })
}

/// A mark that is written after its letter (the accent of `u` followed by U+0308): it is part of the letter, not a symbol.
fn is_combining(c: char) -> bool {
    ('\u{0300}'..='\u{036f}').contains(&c)
}

/// The slug of `text`, and whether a hyphen is waiting after its last letter (a symbol was typed after it).
fn convert(text: &str) -> (String, bool) {
    let mut out = String::new();
    let mut waiting = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        let letters: Option<String> = if c.is_ascii_alphanumeric() {
            Some(c.to_string())
        } else {
            fold(c).map(str::to_string)
        };
        match letters {
            Some(l) => {
                if waiting && !out.is_empty() {
                    out.push('-');
                }
                waiting = false;
                out.push_str(&l);
            }
            None if is_combining(c) => {}
            None => waiting = true,
        }
    }
    (out, waiting)
}

/// The slug of `text`: lower case, accents written without them, every run of spaces and symbols one hyphen, no hyphen at either end.
pub fn slugify(text: &str) -> String {
    convert(text).0
}

/// The slug of `text` as it is typed: like [`slugify`], but a hyphen that the end of the text calls for stays (`Hello ` is `hello-`), so the
/// next letter is a new word. It goes when the box is left (`slugify`).
pub fn slugify_typing(text: &str) -> String {
    let (mut slug, waiting) = convert(text);
    if waiting && !slug.is_empty() {
        slug.push('-');
    }
    slug
}

/// Is `text` a slug (or empty)? Letters `a` to `z` and digits in groups joined by single hyphens.
pub fn is_slug(text: &str) -> bool {
    text.is_empty()
        || (!text.starts_with('-')
            && !text.ends_with('-')
            && !text.contains("--")
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

#[cfg(test)]
#[path = "slug_tests.rs"]
mod tests;

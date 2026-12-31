//! Which lengths of a style file are in rem and which stay in px (issue #269). A length is rem, so the text size a person chose grows
//! it. Px is kept for hairlines, for the 44 px touch target with what completes or centres it, for the units of a drawing and for the
//! 16 px under which iOS zooms the page to a field: those are wrong in rem, so rem is a fault there.

use headla_arch::comments::without_css_comments;

/// One `{ ... }` of a style file.
struct Block {
    /// The at-rules around it ("@media (max-width: 600px)").
    around: String,
    selector: String,
    /// Each declaration with the number of the line it ends on.
    declarations: Vec<(usize, String)>,
}

impl Block {
    /// Is there a declaration of one of `names` whose value `fits`?
    fn has(&self, names: &[&str], fits: impl Fn(&str) -> bool) -> bool {
        self.declarations
            .iter()
            .filter_map(|(_, d)| d.split_once(':'))
            .any(|(name, value)| names.contains(&name.trim()) && fits(value))
    }

    /// A target of 44 px across and down.
    fn is_fixed_square(&self) -> bool {
        let fixed = |v: &str| v.trim() == "44px";
        self.has(&["width"], fixed) && self.has(&["height"], fixed)
    }

    /// A small control made a 44 px target on a phone: by a transparent border, with the radius that goes with it.
    fn completes_a_target(&self) -> bool {
        self.has(&["border", "border-color"], |v| v.contains("transparent"))
            || self.has(&["border-radius"], |v| v.contains("var(--radius-md) + "))
    }
}

/// The blocks of `css`, the inner ones of an at-rule included.
fn blocks(css: &str) -> Vec<Block> {
    let (mut done, mut open): (Vec<Block>, Vec<Block>) = (vec![], vec![]);
    let (mut line, mut text) = (1, String::new());
    for c in without_css_comments(css).chars() {
        match c {
            '{' => {
                let around: Vec<&str> = open.iter().map(|b| b.selector.as_str()).collect();
                let around = around.join(" ");
                let selector = std::mem::take(&mut text).trim().to_string();
                open.push(Block {
                    around,
                    selector,
                    declarations: vec![],
                });
            }
            ';' | '}' => {
                let declaration = std::mem::take(&mut text).trim().to_string();
                if let Some(block) = open.last_mut().filter(|_| !declaration.is_empty()) {
                    block.declarations.push((line, declaration));
                }
                if c == '}' {
                    done.extend(open.pop());
                }
            }
            _ => text.push(c),
        }
        line += usize::from(c == '\n');
    }
    done
}

/// The lengths of the style file `path` in the wrong unit, each with its place and the reason.
pub fn faults(path: &str, css: &str) -> Vec<String> {
    let mut found = vec![];
    for block in blocks(css) {
        for (line, declaration) in &block.declarations {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            let (name, value) = (name.trim(), value.trim());
            let why = match must_be_px(path, &block, name, value) {
                Some(false) => None,
                Some(true) => Some("this one is px at every text size"),
                None => rem_fault(&block, name, value),
            };
            if let Some(why) = why {
                found.push(format!("{path}:{line}: {why}: `{declaration}`"));
            }
        }
    }
    found
}

/// The declarations whose px must stay: is this one wrong (`Some(true)`) or right? `None`: an ordinary length.
fn must_be_px(path: &str, block: &Block, name: &str, value: &str) -> Option<bool> {
    let phone = path.ends_with("layout/phone.css");
    let rem = value.contains("rem");
    let field = ["input", "textarea", "select-box", "field-box", "drop-zone"]
        .iter()
        .any(|w| block.selector.contains(w));
    if name == "transform-origin" && block.selector.contains(".loader-ring") {
        // The units of the drawing, whose centre is at 100,100.
        return Some(rem);
    }
    if phone && name == "font-size" && field {
        // iOS Safari zooms the page to a field whose text is under 16 px (issue #258).
        return Some(!value.starts_with("max(16px, "));
    }
    if name.starts_with("margin") && value.contains('-') && block.is_fixed_square() {
        // Half of the fixed target centres it.
        return Some(rem || px_values(value).iter().any(|v| *v != 0.0 && *v != -22.0));
    }
    if phone && name.starts_with("border") && block.completes_a_target() {
        return Some(rem);
    }
    (phone && name == "margin" && value.starts_with('-') && !rem).then_some(false)
}

/// What is wrong with an ordinary length: px that should be rem, or a wide rem minimum that outgrows a phone.
fn rem_fault(block: &Block, name: &str, value: &str) -> Option<&'static str> {
    let wide = |v: &str| {
        v.strip_suffix("rem")
            .and_then(|n| n.parse::<f64>().ok())
            .is_some_and(|n| n > 15.0)
    };
    if name == "min-width" && wide(value) && !block.around.contains("(min-width:") {
        // 15rem is 312 px at Larger, about what a card has inside on a phone 390 px wide.
        return Some("wider than a phone at the Larger size, cap it with min(..., 100%)");
    }
    let drawn = ["shadow", "filter"].iter().any(|w| name.contains(w))
        || ["url(", "gradient("].iter().any(|w| value.contains(w));
    let kept = |v: &f64| v.abs() <= 2.0 || (*v == 44.0 && is_touch_size(block, name, value));
    (!drawn && !px_values(value).iter().all(kept)).then_some("px should be rem")
}

/// Is 44 px here the size of a touch target? A target is 44 px high; its width may be 44 px too. A width alone is a column of words.
fn is_touch_size(block: &Block, name: &str, value: &str) -> bool {
    let high = |v: &str| v.contains("44px") || v.contains("var(--touch");
    match name {
        "height" | "min-height" | "--touch" | "--mini" | "--dt-head-h" => true,
        "width" | "min-width" => {
            value.contains("var(--touch, 44px)") || block.has(&["height", "min-height"], high)
        }
        // The column of a row that holds a target.
        "grid-template-columns" => true,
        _ => false,
    }
}

/// The numbers written before `px` in `text`.
fn px_values(text: &str) -> Vec<f64> {
    let number = |c: char| c.is_ascii_digit() || c == '.';
    let mut out = vec![];
    for (at, _) in text.match_indices("px") {
        let before = &text[..at];
        let start = before.trim_end_matches(number).len();
        let sign = if before[..start].ends_with('-') {
            -1.0
        } else {
            1.0
        };
        let in_a_word = before[..start].ends_with(|c: char| c.is_ascii_alphabetic() || c == '#')
            || text[at + 2..].starts_with(|c: char| c.is_ascii_alphanumeric());
        if let (false, Ok(v)) = (in_a_word, before[start..].parse::<f64>()) {
            out.push(sign * v);
        }
    }
    out
}

const PHONE: &str = "admin/styles/layout/phone.css";

/// How many faults `css` has as the style file `path`.
fn count(path: &str, css: &str) -> usize {
    faults(path, css).len()
}

#[test]
fn a_planted_px_length_is_found_and_the_kept_ones_are_not() {
    let css = "/* 30px in a comment */\n.a { width: 30px; border: 1px solid red; min-height: 44px; box-shadow: 0 0 9px red; }\n@media (max-width: 600px) { .b { gap: 12px; } }\n.c { margin: -8px 0 .5rem; background: url(x.svg) 20px; }";
    let found = faults("t.css", css);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(
        found[0].starts_with("t.css:2:") && found[0].contains("30px"),
        "{found:?}"
    );
    assert!(
        found[1].contains("12px") && found[2].contains("-8px"),
        "{found:?}"
    );
    // The words of a query are no length of the page, also in a query inside another.
    let nested =
        "@media (min-width: 901px) { @container a (min-width: 591px) { .d { gap: 9px; } } }";
    assert_eq!(count("t.css", nested), 1);
}

#[test]
fn only_a_touch_target_keeps_its_44_px() {
    // The label column of a change ("BEFORE") was 44 px wide and cut its words at Larger (review of #269).
    assert_eq!(count("t.css", ".tag { flex: none; width: 44px; }"), 1);
    assert_eq!(count("t.css", ".demo { margin-top: 44px; }"), 1);
    let kept = ".a { width: 44px; height: 44px; } .b { min-width: var(--touch, 44px); } .c { --touch: 44px; }";
    assert_eq!(count("t.css", kept), 0);
}

#[test]
fn what_completes_or_centres_a_touch_target_is_px() {
    let thumb = |m: &str| format!(".t {{ width: 44px; height: 44px; margin: {m} 0 0; }}");
    assert_eq!(count("t.css", &thumb("-22px")), 0);
    assert_eq!(count("t.css", &thumb("-1.375rem")), 1);
    assert_eq!(count("t.css", &thumb("-20px")), 1);
    let touch = ".b { border: 7px solid transparent; } .c { margin: -11px 0; }";
    assert_eq!(count(PHONE, touch), 0);
    assert_eq!(
        count("admin/styles/layout/other.css", touch),
        2,
        "only the phone rules may do it"
    );
    let small = ".b { border-width: 0.4375rem 0; border-color: transparent; }";
    let square = ".b { border-width: 0.4375rem; border-radius: calc(var(--radius-md) + 7px); }";
    assert_eq!((count(PHONE, small), count(PHONE, square)), (1, 1));
}

#[test]
fn a_drawing_a_phone_field_and_a_wide_minimum_have_their_own_rule() {
    let ring = |o: &str| format!(".loader-ring {{ transform-origin: {o} {o}; }}");
    assert_eq!(count("t.css", &ring("100px")), 0);
    assert_eq!(count("t.css", &ring("6.25rem")), 1);
    let field = |s: &str| format!("select, textarea {{ font-size: {s} !important; }}");
    assert_eq!(count(PHONE, &field("max(16px, 1rem)")), 0);
    assert_eq!(count(PHONE, &field("1rem")), 1);
    assert_eq!(count("t.css", ".s { min-width: 17.5rem; }"), 1);
    let fits = ".s { min-width: min(17.5rem, 100%); } .t { min-width: 15rem; } @media (min-width: 601px) { .u { min-width: 25rem; } }";
    assert_eq!(count("t.css", fits), 0);
}

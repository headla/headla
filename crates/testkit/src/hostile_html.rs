//! Hostile HTML for the tests of the rich text sanitiser: the known ways round a filter, the pieces that generated texts are made of, and a
//! generator that gives the same texts for the same start number. The tests of `headla-core` hold the sanitiser to its own reader of HTML with
//! them, and the self-test step `rich-text-browser` to a real browser (issue #1514), so a new trick is one more line of [`TRICKS`] and both try it.
//! A trick that would run script calls `alert`: the test browser notes each call, and that note is the mark of a script that ran.

/// The known ways round a filter, each with a text (in lower case) that must not be in what the sanitiser returns.
pub const TRICKS: &[(&str, &str)] = &[
    ("<scr<script>ipt>alert(1)</scr</script>ipt>", "<script"),
    ("<scri\0pt>alert(1)</scri\0pt>", "<script"),
    ("<IMG SRC=javascript:alert('XSS')>", "javascript"),
    ("<IMG SRC=\"jav&#x09;ascript:alert('XSS');\">", "ascript"),
    ("<BODY ONLOAD=alert('XSS')>", "onload"),
    ("<a href=\"x\" onmouseover=\"alert(1)\">x</a>", "onmouseover"),
    ("<p/onclick=alert(1)>x</p>", "onclick"),
    ("<p title=\">\" onclick=alert(1)>x</p>", "onclick"),
    ("<p title='>' onclick=alert(1)>x</p>", "onclick"),
    ("<!--<script>alert(1)</script>-->x", "alert"),
    ("<!-- unfinished <script>alert(1)</script>", "alert"),
    ("<?php echo 1 ?>x", "php"),
    ("<!DOCTYPE html><html><body>x</body></html>", "html>"),
    ("<math><mtext><table><mglyph><style><!--</style><img title=\"--&gt;&lt;img src=1 onerror=alert(1)&gt;\">", "onerror"),
    ("<svg></p><style><a id=\"</style><img src=1 onerror=alert(1)>\">", "onerror"),
    ("<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\"></noscript>", "onerror"),
    ("<template><script>alert(1)</script></template>", "alert"),
    ("<textarea></textarea><script>alert(1)</script>", "alert"),
    ("<<script>alert(1)//<</script>", "<script"),
    ("<p>x</p\n>", "onerror"),
    // Found in the review of #167: a second href, a slash between attributes, a handler right after a
    // quote, and an end tag in mixed case with a space.
    ("<a href=\"https://a.example\" href=\"javascript:alert(1)\">x</a>", "javascript"),
    ("<a/href=javascript:alert(1)>x</a>", "javascript"),
    ("<a href=\"https://a.example\"onmouseover=alert(1)>x</a>", "onmouseover"),
    ("<script>alert(1)</ScRiPt >ok", "alert"),
    // An address that only a browser reads as script: a tab and a line break inside the scheme, and an entity for its first letter.
    ("<a href=\"java\tscript:alert(1)\">x</a>", "script:"),
    ("<a href=\" java\nscript:alert(1)\">x</a>", "script:"),
    ("<a href=\"&#106;avascript:alert(1)\">x</a>", "avascript"),
    ("<a href=\"data:text/html,<script>alert(1)</script>\">x</a>", "data:"),
    // Handlers that need no person: they run as soon as the element is in the page.
    ("<details open ontoggle=alert(1)>x</details>", "ontoggle"),
    ("<input autofocus onfocus=alert(1)>x", "onfocus"),
    ("<iframe srcdoc=\"<script>parent.alert(1)</script>\"></iframe>x", "srcdoc"),
];

/// Pieces of hostile markup: tags, attributes, schemes, comment and entity marks, quotes and NUL bytes.
pub const PIECES: &[&str] = &[
    "<",
    ">",
    "</",
    "/",
    "<p>",
    "<a href=\"",
    "\"",
    "'",
    "=",
    " ",
    "\t",
    "\n",
    "\0",
    "&",
    "&amp;",
    "&#x3c;",
    "&#60",
    ";",
    "x",
    "script",
    "<script>",
    "</script>",
    "style",
    "<svg>",
    "<img src=x onerror=alert(1)>",
    "javascript:",
    "JaVaScRiPt:",
    "https://a.example",
    "HTTPS://a.example",
    "mailto:a@b.co",
    " target=\"_blank\"",
    "onclick",
    "<!--",
    "-->",
    "<!",
    "<?",
    "<b>",
    "</b>",
    "<li>",
    "<a>",
    "</a>",
    "href",
    "rel",
    "data:",
    "<iframe>",
    "<template>",
    "<h2>",
    "<a/href=",
    "&#106;",
    "</ScRiPt >",
    "<pre>",
    "é",
    "\u{202e}",
];

/// The next number of the generator (SplitMix64).
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A number below `below`.
fn below(state: &mut u64, below: usize) -> usize {
    (next(state) % below as u64) as usize
}

/// `count` hostile texts, always the same ones for the same `seed`: in turn a run of pieces, and a known trick with a piece put in somewhere.
///
/// The numbers pick from [`TRICKS`] and [`PIECES`] by their length, so one new line there changes most of the texts of a `seed`. Repeat a
/// failure from the text it printed, not from its number: after such a line, text N of a start number is another text.
pub fn generated(seed: u64, count: usize) -> Vec<String> {
    let mut state = seed;
    let piece = |state: &mut u64| PIECES[below(state, PIECES.len())];
    (0..count)
        .map(|n| {
            if n % 2 == 0 {
                let length = 1 + below(&mut state, 40);
                return (0..length).map(|_| piece(&mut state)).collect();
            }
            let mut trick: Vec<char> = TRICKS[below(&mut state, TRICKS.len())].0.chars().collect();
            let at = below(&mut state, trick.len() + 1);
            trick.splice(at..at, piece(&mut state).chars());
            trick.into_iter().collect()
        })
        .collect()
}

/// Every element of `elements` in every other one and in itself: the outer one, the inner one, and the outer one again, with a word in each
/// and no end tag. So each element begins where it may not stand, and where it may. The pair comes with its text.
pub fn nested<'a>(elements: &[&'a str]) -> Vec<(&'a str, &'a str, String)> {
    let pairs = elements
        .iter()
        .flat_map(|outer| elements.iter().map(move |inner| (*outer, *inner)));
    pairs
        .map(|(outer, inner)| {
            (
                outer,
                inner,
                format!("<{outer}>one<{inner}>two<{outer}>three"),
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "hostile_html_tests.rs"]
mod tests;

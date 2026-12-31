//! The colour pairs the admin draws text and controls with, each with the smallest contrast it must have. The admin's own
//! contrast test and the check of a custom theme (here, in `custom.rs`) read the same list.

/// (text or control token, background token, smallest ratio, what it is).
pub type Pair = (&'static str, &'static str, f64, &'static str);

/// Every colour pair the admin draws text or a control with.
pub const PAIRS: &[Pair] = &[
    ("--gray-9", "--surface", 4.5, "body text on a card"),
    ("--gray-9", "--page", 4.5, "body text on the page"),
    ("--gray-8", "--surface", 4.5, "navigation text"),
    ("--gray-7", "--surface", 4.5, "table headers"),
    ("--gray-7", "--gray-1", 4.5, "subtle button text"),
    ("--gray-6", "--surface", 4.5, "dimmed text on a card"),
    ("--gray-6", "--page", 4.5, "dimmed text on the page"),
    ("--gray-6", "--gray-0", 4.5, "dimmed text on a hovered row"),
    ("--gray-6", "--gray-1", 4.5, "dimmed text on a chip"),
    ("--primary-text", "--surface", 4.5, "accent text on a card"),
    ("--primary-text", "--page", 4.5, "accent text on the page"),
    (
        "--primary-text",
        "--primary-light",
        4.5,
        "active navigation, light button",
    ),
    (
        "--primary-text",
        "--primary-light-hover",
        4.5,
        "light button hovered",
    ),
    (
        "--primary-text",
        "--gray-1",
        4.5,
        "accent text on a subtle surface",
    ),
    (
        "--on-primary",
        "--primary",
        4.5,
        "filled button, current page",
    ),
    (
        "--on-primary",
        "--primary-hover",
        4.5,
        "filled button hovered",
    ),
    ("white", "--red-filled", 4.5, "danger button"),
    ("--gray-6", "--page", 4.5, "secondary text on the page"),
    (
        "--primary",
        "--surface",
        3.0,
        "accent borders, icons and toggles",
    ),
    ("--primary", "--page", 3.0, "accent controls on the page"),
    ("--surface", "--gray-9", 4.5, "tooltip text"),
    ("--red", "--surface", 4.5, "error text"),
    ("--red", "--red-light", 4.5, "danger badge, deny cell"),
    ("--red", "--red-light-hover", 4.5, "danger button hovered"),
    ("--orange", "--orange-light", 4.5, "orange badge"),
    ("--blue", "--blue-light", 4.5, "blue badge"),
    ("--green", "--green-light", 4.5, "green badge"),
    ("--green", "--surface", 4.5, "a rule that is met"),
    ("--violet", "--violet-light", 4.5, "violet badge"),
    ("--gray-7", "--gray-2", 4.5, "text on a pressed control"),
    ("--gray-9", "--gray-1", 4.5, "chip and active option text"),
    ("--gray-8", "--gray-0", 4.5, "the keys of Kbd"),
    (
        "--primary-text",
        "--gray-0",
        4.5,
        "accent text on a read-only field",
    ),
    (
        "--gray-5",
        "--surface",
        3.0,
        "borders of inputs and checkboxes, sort arrows",
    ),
    ("--gray-5", "--gray-0", 3.0, "borders on a hovered row"),
    ("--focus", "--surface", 3.0, "focus ring on a card"),
    ("--focus", "--page", 3.0, "focus ring on the page"),
    (
        "--primary-text",
        "--surface",
        3.0,
        "active toggles and pins",
    ),
    ("--red", "--surface", 3.0, "invalid input border"),
];

/// Body text and links on the surfaces they sit on, held to 7:1 (WCAG AAA, SC 1.4.6): the brand tones were shifted
/// a little in lightness to reach it (issue #209).
pub const AAA: &[Pair] = &[
    ("--gray-9", "--surface", 7.0, "ink on a card"),
    ("--gray-9", "--page", 7.0, "ink on the page"),
    ("--gray-8", "--surface", 7.0, "navigation text"),
    ("--gray-7", "--surface", 7.0, "table headers"),
    ("--gray-7", "--page", 7.0, "table headers on the page"),
    ("--gray-6", "--surface", 7.0, "secondary text on a card"),
    ("--gray-6", "--page", 7.0, "secondary text on the page"),
    ("--primary-text", "--surface", 7.0, "links on a card"),
    ("--primary-text", "--page", 7.0, "links on the page"),
];

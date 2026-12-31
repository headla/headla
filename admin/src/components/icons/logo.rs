//! The Headla mark. It is drawn by the stylesheet from the logo files (`assets/brand`): the colour-on-light mark in the light
//! theme and the colour-on-dark one in the dark theme (`--logo`), so a theme change needs no code. The mark is
//! decoration next to the word "Headla" (hidden from screen readers; where the word is not shown, the page names itself).

use dioxus::prelude::*;

/// The ring of the mark (two arcs), as a path in a 200 x 200 box: the drawing of the logo files with each arc simplified to 67
/// points. `assets/index.html` draws the same mark for the moment before the admin has loaded.
pub const RING: &str = "M32.54,52.77 L34.44,50.64 L37.3,48.71 L40.84,47.35 L44.47,46.64 L48.57,46.38 L53.78,46.62 L58.75,47.32 L64.86,48.65 L70.52,50.28 L77.3,52.65 L83.43,55.15 L88.8,57.59 L96.06,61.25 L103.36,65.34 L109.73,69.23 L116.9,73.99 L123.02,78.39 L129.78,83.64 L136.21,89.07 L142.24,94.62 L147.81,100.23 L152.26,105.14 L156.8,110.69 L160.27,115.46 L163.23,120.09 L165.97,125.18 L167.98,129.99 L169.13,133.93 L169.74,138.09 L169.64,141.38 L168.81,144.72 L167.46,147.23 L166.88,146.83 L167.66,145.52 L168.37,143.71 L168.9,140.43 L168.74,137.19 L168.01,133.64 L166.71,129.81 L164.85,125.73 L162.45,121.43 L159.06,116.3 L155.56,111.67 L150.99,106.25 L147.2,102.14 L141.69,96.65 L135.72,91.19 L129.36,85.83 L121.83,79.99 L115.76,75.63 L108.66,70.91 L101.47,66.49 L95.16,62.93 L88.89,59.68 L81.84,56.38 L75.84,53.89 L69.22,51.51 L63.71,49.87 L59.23,48.79 L52.98,47.78 L49.17,47.5 L44.58,47.64 L41.07,48.24 L37.66,49.44 L35.23,50.94 L33.12,53.17Z M167.46,147.23 L165.56,149.36 L162.7,151.29 L159.16,152.65 L155.53,153.36 L151.43,153.62 L146.22,153.38 L141.25,152.68 L135.14,151.35 L129.48,149.72 L122.7,147.35 L116.57,144.85 L111.2,142.41 L103.94,138.75 L96.64,134.66 L90.27,130.77 L83.1,126.01 L76.98,121.61 L70.22,116.36 L63.79,110.93 L57.76,105.38 L52.19,99.77 L47.74,94.86 L43.2,89.31 L39.73,84.54 L36.77,79.91 L34.03,74.82 L32.02,70.01 L30.87,66.07 L30.26,61.91 L30.36,58.62 L31.19,55.28 L32.54,52.77 L33.12,53.17 L32.34,54.48 L31.63,56.29 L31.1,59.57 L31.26,62.81 L31.99,66.36 L33.29,70.19 L35.15,74.27 L37.55,78.57 L40.94,83.7 L44.44,88.33 L49.01,93.75 L52.8,97.86 L58.31,103.35 L64.28,108.81 L70.64,114.17 L78.17,120.01 L84.24,124.37 L91.34,129.09 L98.53,133.51 L104.84,137.07 L111.11,140.32 L118.16,143.62 L124.16,146.11 L130.78,148.49 L136.29,150.13 L140.77,151.21 L147.02,152.22 L150.83,152.5 L155.42,152.36 L158.93,151.76 L162.34,150.56 L164.77,149.06 L166.88,146.83Z";

/// The two beams of the mark.
pub const BEAMS: [&str; 2] = [
    "M115.60,78.98 L151.79,28.29 L136.21,19.29 L110.40,75.98Z",
    "M84.40,121.02 L48.21,171.71 L63.79,180.71 L89.60,124.02Z",
];

/// The mark of the header (32 px).
pub fn logo() -> Element {
    rsx! { span { class: "brand-mark", "aria-hidden": "true", "data-testid": "brand-mark" } }
}

/// The mark above a sign-in or setup form (40 px).
pub fn logo_large() -> Element {
    rsx! { span { class: "brand-mark brand-mark-lg", "aria-hidden": "true", "data-testid": "brand-mark" } }
}

/// The mark with its parts named for the styles of the loading indicator: the ring turns, the beams pulse, the star stays.
pub fn loader_mark() -> Element {
    rsx! {
        svg { class: "loader-mark", view_box: "0 0 200 200", "aria-hidden": "true",
            g { class: "loader-ring", path { d: RING } }
            circle { class: "loader-star", cx: "100", cy: "100", r: "27" }
            g { class: "loader-beams", path { d: BEAMS[0] } path { d: BEAMS[1] } }
        }
    }
}

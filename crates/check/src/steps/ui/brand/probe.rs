//! What the brand step looks at in the page: the tokens of the theme, the logo files, the favicons, the stylesheet and the
//! animations. Each is one JavaScript expression with the answer it must give in each theme, so the expectations are
//! plain data that unit tests can read.

use crate::driver::Admin;

/// The colours a theme must have, as written in the token files: (token, light, dark).
pub const TOKENS: [(&str, &str, &str); 5] = [
    ("--primary", "#2f6fe0", "#5a9bfc"),
    ("--page", "#f4f6fa", "#030409"),
    ("--surface", "#ffffff", "#0e131f"),
    ("--gray-9", "#0b0f17", "#e9edf3"),
    ("--logo-ring", "#2f6fe0", "#5a9bfc"),
];

/// The logo file each theme draws, and the file of the space panel (always the one for dark).
pub const MARK_LIGHT: &str = "headla-mark-colour-on-light.svg";
pub const MARK_DARK: &str = "headla-mark-colour-on-dark.svg";

/// What may not appear in the stylesheet any more.
pub const OLD_BRAND: &str = "/teal|#0e9f8e|#0a7a6e|#38d9c4|#087568/i";

/// The value of a token on the page.
fn token_js(name: &str) -> String {
    format!("getComputedStyle(document.documentElement).getPropertyValue('{name}').trim()")
}

/// The file the logo shown for `selector` draws ("" when it has none).
fn mark_js(selector: &str) -> String {
    format!(
        "(() => {{ const e = document.querySelector('{selector}'); if (!e) return ''; \
         const m = getComputedStyle(e).backgroundImage.match(/brand\\/([a-z-]+\\.svg)/); return m ? m[1] : ''; }})()"
    )
}

/// Does fetching `path` answer 200 with an SVG?
fn loads_js(path: &str) -> String {
    format!(
        "fetch('{path}').then(r => r.ok && (r.headers.get('content-type') || '').includes('svg'))"
    )
}

/// The tokens of the theme on the page: the first that is not as it must be.
pub async fn tokens(a: &Admin, dark: bool) -> Result<(), String> {
    for (name, light, night) in TOKENS {
        let want = if dark { night } else { light };
        let got: String = a.eval(&token_js(name)).await?;
        if got != want {
            return Err(format!("{name} is \"{got}\", not {want}"));
        }
    }
    Ok(())
}

/// The mark at `selector` is the file of the theme, and the file loads.
pub async fn mark(a: &Admin, selector: &str, file: &str) -> Result<(), String> {
    let got: String = a.eval(&mark_js(selector)).await?;
    if got != file {
        return Err(format!("{selector} draws \"{got}\", not {file}"));
    }
    let loads: bool = a.eval(&loads_js(&format!("/admin/brand/{file}"))).await?;
    if !loads {
        return Err(format!("/admin/brand/{file} does not load as an SVG"));
    }
    Ok(())
}

/// The page has the two favicons, one for light tabs and one for dark, and both load.
pub async fn favicons(a: &Admin) -> Result<(), String> {
    let got: Vec<String> = a
        .eval("[...document.querySelectorAll('link[rel=icon]')].map(l => (l.getAttribute('media') || '') + ' ' + l.getAttribute('href'))")
        .await?;
    let want = [
        format!("(prefers-color-scheme: light) /admin/brand/{MARK_LIGHT}"),
        format!("(prefers-color-scheme: dark) /admin/brand/{MARK_DARK}"),
    ];
    if got != want {
        return Err(format!("favicons are {got:?}, not {want:?}"));
    }
    for file in [MARK_LIGHT, MARK_DARK] {
        if !a
            .eval::<bool>(&loads_js(&format!("/admin/brand/{file}")))
            .await?
        {
            return Err(format!("favicon {file} does not load"));
        }
    }
    Ok(())
}

/// The stylesheet has none of the old teal, and the page shown before the admin has loaded draws the mark.
pub async fn no_teal_and_a_boot_loader(a: &Admin) -> Result<(), String> {
    let teal: bool = a
        .eval(&format!(
            "fetch('/admin/headla.css').then(r => r.text()).then(t => {OLD_BRAND}.test(t))"
        ))
        .await?;
    if teal {
        return Err("the stylesheet still has teal in it".into());
    }
    let boot: bool = a
        .eval("fetch('/admin/').then(r => r.text()).then(t => t.includes('class=\"boot-loader\"') && t.includes('loader-ring') && t.includes('loader-beams'))")
        .await?;
    if !boot {
        return Err("the page before the admin loads does not draw the mark".into());
    }
    Ok(())
}

/// Animations running in the subtree of `selector` (those that CSS declares and the browser plays).
pub async fn running(a: &Admin, selector: &str) -> Result<usize, String> {
    a.eval(&format!(
        "(() => {{ const e = document.querySelector('{selector}'); return e ? e.getAnimations({{ subtree: true }}).filter(x => x.playState === 'running').length : -1; }})()"
    ))
    .await
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;

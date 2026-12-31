//! Issue #1169: the look faults of the #1061 review pictures that were still open, as measured rules, with a picture of each screen in
//! `shots/review-1169/` at 390 px and 1440 px. The rules are plain functions of the numbers one page gives (`faults`), so a unit test
//! below shows each one failing on bad numbers.
//!
//! The closest steps are `layout-faults` (the sweep of every screen; it measures rows, columns and cut text, not these) and `look-faults`
//! (the item form); both are at their size limit, so these rules have a step of their own.

mod forms;
mod item_panel;
mod lists;
mod more;

use crate::driver::Admin;
use crate::steps::users::language_left::{ended, english_again};
use crate::target::Target;

crate::steps::auto_step!("look-1169", 277, |c, r| {
    let began = std::time::Instant::now();
    // The tokens list has rows (and its role column a value) only with tokens in it.
    let names = ["Newsletter", "Archive"].map(String::from);
    let done = match c.admin {
        Some(a) => english_after(a, c.target, c.target.on_tokens(names, async |_: &str| run(a).await).await).await,
        None => Ok(String::new()),
    };
    match done {
        Ok(text) => r.record_timed("look-1169", true, text, began.elapsed()),
        Err(e) => r.record_timed("look-1169", false, e, began.elapsed()),
    }
});

/// The account without a language and the admin in English again, however the step ended: later steps open a browser in another
/// language, and a language of the account (English too) would win over it.
async fn english_after(a: &Admin, t: &Target, done: Result<String, String>) -> Result<String, String> {
    let token = t.admin_token().await?;
    ended(done, english_again(a, t, &token).await)
}

/// What the screens give, in px.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
struct Numbers {
    /// Height of the title of the tokens page with the right panel open.
    title_height: f64,
    /// From the bottom of the label to the top of the box: a read-only field and a field that is typed in.
    read_gap: f64,
    edit_gap: f64,
    /// The words of the upload button of the library, and its height.
    upload_text: String,
    upload_height: f64,
}

/// The faults of the numbers `n`, each a sentence.
fn faults(n: &Numbers) -> Vec<String> {
    let mut out = vec![];
    if n.title_height > 90.0 {
        out.push(format!("the title of the tokens page is {:.0} px high beside the open panel: it is squeezed", n.title_height));
    }
    if (n.read_gap - n.edit_gap).abs() > 1.0 {
        out.push(format!("a read-only label is {:.0} px above its box, the label of a field that is typed in {:.0} px", n.read_gap, n.edit_gap));
    }
    if n.upload_text != "Upload files" {
        out.push(format!("the library has no \"Upload files\" button (found {:?})", n.upload_text));
    } else if n.upload_height < 28.0 {
        out.push(format!("the Upload files button is {:.0} px high", n.upload_height));
    }
    out
}

const FORM: &str = "(() => { const q = s => document.querySelector(s), r = s => q(s)?.getBoundingClientRect(); const read = q('[data-testid=field-views]');
  return JSON.stringify({ readGap: r('[data-testid=field-views-value]').top - read.querySelector('.label').getBoundingClientRect().bottom,
    editGap: r('[data-testid=field-title]').top - q('[data-testid=field-box-title] label').getBoundingClientRect().bottom }); })()";
const UPLOAD: &str = "(() => { const b = document.querySelector('[data-testid=drop-action]'); return JSON.stringify({ uploadText: b ? b.innerText.trim() : '', uploadHeight: b ? b.getBoundingClientRect().height : 0 }); })()";
const TITLE: &str = "JSON.stringify({ titleHeight: document.querySelector('.page-head .title').getBoundingClientRect().height })";

/// The numbers a script gives, as JSON text.
async fn read<T: serde::de::DeserializeOwned>(a: &Admin, script: &str) -> Result<T, String> {
    let text: String = a.eval(script).await?;
    serde_json::from_str(&text).map_err(|e| format!("{e}: {text}"))
}

/// Open `path` at `w` x `h`, the right panel open when `aside`, and take its picture.
pub(super) async fn open(a: &Admin, (path, name): (&str, &str), (w, h): (u32, u32), aside: bool) -> Result<(), String> {
    a.resize(w, h).await?;
    a.goto(path).await?;
    a.settled().await?;
    let shown: bool = a.eval("!!document.querySelector('.shell.aside-open')").await?;
    if w > 600 && aside && !shown {
        a.click("[data-testid=toggle-aside]").await?;
        a.settled().await?;
    } else if w > 600 && !aside && shown {
        // The panel stays open from page to page: a page that wants the whole width closes it.
        a.close_aside().await?;
        a.settled().await?;
    }
    let dir = crate::shots::review_dir(1169).await?;
    a.screenshot(&dir.join(format!("{name}-{w}.png"))).await
}

async fn run(a: &Admin) -> Result<String, String> {
    let mut found = vec![];
    for size in [(1440u32, 900u32), (390, 844)] {
        let mut n = Numbers::default();
        open(a, ("/admin/files", "library"), size, false).await?;
        let up = read::<Numbers>(a, UPLOAD).await?;
        (n.upload_text, n.upload_height) = (up.upload_text, up.upload_height);
        open(a, ("/admin/content/articles/1", "item"), size, false).await?;
        let f = read::<Numbers>(a, FORM).await?;
        (n.read_gap, n.edit_gap) = (f.read_gap, f.edit_gap);
        open(a, ("/admin/tokens", "tokens"), size, true).await?;
        n.title_height = read::<Numbers>(a, TITLE).await?.title_height;
        found.extend(faults(&n).into_iter().map(|f| format!("at {}x{}: {f}", size.0, size.1)));
    }
    found.extend(screens(a).await?);
    if found.is_empty() {
        Ok("the library, the item page with the panel open (901, 1024, 1440 px), the forms, the lists (Articles, Activity, Users, tokens, library), the components page and the pages in Arabic show none of the faults of the #1061 review, at the widths each one names".into())
    } else {
        Err(found.join("; "))
    }
}

/// The screens that have a module of their own.
async fn screens(a: &Admin) -> Result<Vec<String>, String> {
    let mut found = vec![];
    for w in [901, 1024, 1200, 1280, 1340, 1440] {
        found.extend(item_panel::check(a, w).await?);
    }
    for w in [1440, 390] {
        found.extend(forms::check(a, w).await?);
        found.extend(lists::library(a, w).await?);
    }
    for w in [1280, 1440] {
        found.extend(lists::tables(a, w).await?);
    }
    found.extend(lists::phone(a).await?);
    found.extend(lists::phone_pages(a).await?);
    for w in [1440, 390] {
        found.extend(more::check(a, w).await?);
    }
    found.extend(more::chip_place(a).await?);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `audit_tests` (a page with a fault of each layout rule fails); it checks the generic rules, these are the rules of #1169.
    #[test]
    fn each_rule_fails_on_its_own_bad_number() {
        let good = Numbers { title_height: 40.0, read_gap: 4.0, edit_gap: 4.0, upload_text: "Upload files".into(), upload_height: 28.0 };
        assert!(faults(&good).is_empty());
        let bad = [
            Numbers { title_height: 260.0, ..Numbers { upload_text: "Upload files".into(), upload_height: 28.0, ..Numbers::default() } },
            Numbers { read_gap: 8.0, ..Numbers { upload_text: "Upload files".into(), upload_height: 28.0, ..good_copy() } },
            Numbers { upload_text: String::new(), ..good_copy() },
            Numbers { upload_height: 20.0, ..good_copy() },
        ];
        for n in &bad {
            assert_eq!(faults(n).len(), 1, "{n:?}");
        }
    }

    fn good_copy() -> Numbers {
        Numbers { title_height: 40.0, read_gap: 4.0, edit_gap: 4.0, upload_text: "Upload files".into(), upload_height: 28.0 }
    }
}

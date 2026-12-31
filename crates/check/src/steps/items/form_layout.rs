//! The layout of the item form (issue #284): two half-width fields stand side by side, a full-width field takes the row, a heading starts a
//! section whose fields start at the heading's edge, a section that folds closes and opens again (and opens by itself when one of its fields
//! has an error), a phone has one field to a row, and the field editor sets the width and the heading. Pictures of the form and of the
//! editor at 1440 and 390 px are taken when the run names a folder for them.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::json;

crate::steps::auto_step!("form-layout", 284, |c, r| {
    if let Some(admin) = c.admin {
        match run(admin, c.target).await {
            Ok(d) => r.record("form-layout", true, d),
            Err(e) => r.record("form-layout", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

const COLLECTION: &str = "form_layout_check";
const NEW: &str = "/admin/content/form_layout_check/new";
const FOLD: &str = "[data-testid=form-section-1-fold]";

/// The collection: two names (the first says `half`, the second leaves the width to its control), a section "Contact" that folds (email, a
/// required phone, a company that says `full`) and a plain section "Notes" with a long text. Every field stands in the writing column.
async fn make(t: &Target, token: &str) -> Result<(), String> {
    let field = |name: &str, kind: &str, meta: serde_json::Value| {
        let mut m = json!({"place": "main"});
        if let (Some(m), Some(extra)) = (m.as_object_mut(), meta.as_object()) {
            m.extend(extra.clone());
        }
        json!({"field": name, "type": kind, "meta": m})
    };
    let body = json!({"collection": COLLECTION, "fields": [
        field("first_name", "string", json!({"width": "half"})),
        field("last_name", "string", json!({})),
        field("email", "string", json!({"section": "Contact", "collapsible": true})),
        field("phone", "string", json!({"required": true})),
        field("company", "string", json!({"width": "full"})),
        field("bio", "text", json!({"section": "Notes", "control": "long-text"})),
    ]});
    t.make_collection(token, body).await
}

/// What is off in the rows of the form, by the numbers, or nothing: the pairs, the full rows, the headings and their edges.
const WIDE: &str = "(()=>{const R=e=>e.getBoundingClientRect(),off=[];\
    const b=n=>R(document.querySelector('[data-testid=field-box-'+n+']'));\
    const g=R(document.querySelector('[data-testid=form-section-0] .item-fields'));\
    const [f,l,e,p,c,o]=['first_name','last_name','email','phone','company','bio'].map(b);\
    if(Math.abs(f.top-l.top)>2||l.left<f.right||Math.abs(f.width-l.width)>1)off.push('First and Last name do not share a row as two halves');\
    if(Math.abs(f.left-g.left)>1||Math.abs(l.right-g.right)>1)off.push('the pair does not fill its row');\
    if(f.width>g.width/2||Math.abs(f.height-l.height)>1)off.push('a half is '+Math.round(f.width)+' of '+Math.round(g.width)+' px');\
    if(Math.abs(e.top-p.top)>2||p.left<e.right)off.push('Email and Phone do not share a row');\
    if(Math.abs(c.width-R(document.querySelector('[data-testid=form-section-1] .item-fields')).width)>1||c.top<p.bottom)off.push('Company is not a full row under Phone');\
    if(Math.abs(o.width-R(document.querySelector('[data-testid=form-section-2] .item-fields')).width)>1)off.push('the long text is not a full row');\
    const fold=R(document.querySelector('[data-testid=form-section-1-fold]')),note=R(document.querySelector('[data-testid=form-section-2-title]'));\
    if(Math.abs(fold.left-e.left)>1)off.push('the Contact heading starts '+Math.round(fold.left-e.left)+' px from its fields');\
    if(Math.abs(note.left-o.left)>1)off.push('the Notes heading starts '+Math.round(note.left-o.left)+' px from its field');\
    for(const t of ['form-section-1-fold','form-section-2-title']){const x=document.querySelector('[data-testid='+t+']');if(x.scrollWidth>x.clientWidth+1)off.push(t+' is cut off');}\
    if(document.querySelector('[data-testid=form-section-1-fold]').innerText.trim()!=='Contact')off.push('the Contact heading reads '+document.querySelector('[data-testid=form-section-1-fold]').innerText);\
    const card=R(document.querySelector('fieldset.item-card')),bar=R(document.querySelector('[data-testid=action-bar]'));\
    if(Math.abs(card.right-bar.right)>1)off.push('the card ends '+Math.round(bar.right-card.right)+' px before the bar');\
    if(!document.querySelector('[data-testid=field-box-bio] textarea')?.placeholder)off.push('the long text has no hint in its box');\
    return off.join('; ')})()";

/// On a phone every field has a row of its own at the width of the grid, and the button of a fold is 44 px high.
const PHONE: &str = "(()=>{const R=e=>e.getBoundingClientRect(),off=[];\
    const names=['first_name','last_name','email','phone','company','bio'];\
    const boxes=names.map(n=>R(document.querySelector('[data-testid=field-box-'+n+']')));\
    boxes.forEach((x,i)=>{if(i&&x.top<boxes[i-1].bottom-1)off.push(names[i]+' shares a row with '+names[i-1]);\
      const g=R(document.querySelector('[data-testid=field-box-'+names[i]+']').closest('.item-fields'));\
      if(Math.abs(x.width-g.width)>1||x.right>innerWidth)off.push(names[i]+' is '+Math.round(x.width)+' px of '+Math.round(g.width));});\
    const fold=R(document.querySelector('[data-testid=form-section-1-fold]'));\
    if(fold.height<44)off.push('the fold button is '+Math.round(fold.height)+' px high');\
    const mark=R(document.querySelector('[data-testid=form-section-1-fold] .disclosure-mark')),em=boxes[2];\
    if(Math.abs(mark.left-em.left)>1)off.push('the Contact heading starts '+Math.round(mark.left-em.left)+' px from its fields');\
    if(document.documentElement.scrollWidth>innerWidth)off.push('the page scrolls sideways');\
    return off.join('; ')})()";

/// The checks at 1440 px and at 390 px; the browser's own size is back afterwards, whatever the checks found.
async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let done = checks(a, t).await;
    // The sizes go away on every exit (not a size put back by hand), so the steps after this one see the browser as it was.
    let back = a.clear_size().await;
    let said = done?;
    back.map(|_| said)
}

async fn checks(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_collection(COLLECTION, make, async |token| {
        a.resize(1440, 900).await?;
        a.goto(NEW).await?;
        a.wait("[data-testid=form-section-2-title]").await?;
        a.settled().await?;
        let off: String = a.eval(WIDE).await?;
        if !off.is_empty() {
            return Err(format!("the form at 1440 px: {off}"));
        }
        picture(a, "form-layout-1440").await?;
        folds(a).await?;
        a.at_phone(async || {
            a.goto(NEW).await?;
            a.wait("[data-testid=form-section-2-title]").await?;
            a.settled().await?;
            let off: String = a.eval(PHONE).await?;
            if !off.is_empty() {
                return Err(format!("the form at 390 px: {off}"));
            }
            picture(a, "form-layout-390").await?;
            open_editor(a).await?;
            a.eval::<bool>("(document.querySelector('[data-testid=field-width]').scrollIntoView({block:'center'}),true)").await?;
            picture(a, "form-layout-editor-390").await?;
            a.press("Escape").await
        })
        .await?;
        a.goto(&format!("/admin/model/{COLLECTION}")).await?;
        a.wait("[data-testid=field-edit-last_name]").await?;
        let chip: String = a.eval("[...document.querySelectorAll('[data-testid=badge-width]')].map(c => c.innerText.trim()).join('|')").await?;
        if chip.is_empty() || chip.split('|').any(|c| c != "Half row") {
            return Err(format!("the field list says the half-width fields with {chip:?}, not with Half row"));
        }
        open_editor(a).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=field-width]').scrollIntoView({block:'center'}),true)").await?;
        picture(a, "form-layout-editor-1440").await?;
        save_editor(a, t, token).await?;
        // The panel beside the page is left open by the model page; shut, so the next item form has its whole width (the steps after this one).
        if a.eval::<bool>("!!document.querySelector('[data-testid=aside-close]')").await? {
            a.click("[data-testid=aside-close]").await?;
        }
        Ok("half and full widths share rows as set, headings start at the edge of their fields, a section folds and opens itself on an error, a phone has one field to a row, and the field editor sets the width and the heading".into())
    })
    .await
}

async fn picture(a: &Admin, name: &str) -> Result<(), String> {
    a.mouse_away().await?;
    if let Some(file) = crate::env::review_shot(name) {
        a.screenshot(&file).await?;
    }
    Ok(())
}

/// The fold closes and opens its fields; closed, a save that fails on a field inside opens it again.
async fn folds(a: &Admin) -> Result<(), String> {
    let state = "[document.querySelector('[data-testid=form-section-1-fold]').getAttribute('aria-expanded'), \
        !!document.querySelector('[data-testid=field-box-email]').offsetParent].join('|')";
    let open: String = a.eval(state).await?;
    a.click(FOLD).await?;
    let closed: String = a.eval(state).await?;
    a.click(FOLD).await?;
    let again: String = a.eval(state).await?;
    if (open.as_str(), closed.as_str(), again.as_str()) != ("true|true", "false|false", "true|true") {
        return Err(format!("the Contact fold reads {open:?}, closed {closed:?}, open again {again:?}"));
    }
    a.click(FOLD).await?;
    a.click("[data-testid=save]").await?;
    a.wait("[data-testid=field-phone-error]").await?;
    let shown: String = a.eval(state).await?;
    if shown != "true|true" {
        return Err(format!("a closed section with an error in it reads {shown:?}, not open"));
    }
    // The first key typed into that field takes the error away; the section stays open around the field being typed in.
    a.type_into("[data-testid=field-phone]", "5").await?;
    a.wait_until("the error to go", "!document.querySelector('[data-testid=field-phone-error]')").await?;
    let typing: String = a.eval(state).await?;
    if typing != "true|true" {
        return Err(format!("the section closed around the field once its error was typed away: {typing:?}"));
    }
    Ok(())
}

/// The dialog of the field Last name, with the width and heading controls in view.
async fn open_editor(a: &Admin) -> Result<(), String> {
    a.goto(&format!("/admin/model/{COLLECTION}")).await?;
    a.wait("[data-testid=field-edit-last_name]").await?;
    a.click("[data-testid=field-edit-last_name]").await?;
    a.wait("[data-testid=field-width]").await?;
    a.settled().await
}

/// In the open dialog: the width and the heading of Last name are chosen and saved, and the API says so.
async fn save_editor(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.choose("[data-testid=field-width]", "full").await?;
    a.type_into("[data-testid=field-section]", "Names").await?;
    a.click("[data-testid=field-save]").await?;
    a.wait_until("the dialog to close", "!document.querySelector('[data-testid=field-save]')").await?;
    let got = t.data(token, "GET", &format!("/fields/{COLLECTION}/last_name"), serde_json::Value::Null).await;
    let (w, s) = (got["meta"]["width"].as_str().unwrap_or(""), got["meta"]["section"].as_str().unwrap_or(""));
    if (w, s) != ("full", "Names") {
        return Err(format!("the editor saved the width {w:?} and the heading {s:?}, not full and Names"));
    }
    Ok(())
}

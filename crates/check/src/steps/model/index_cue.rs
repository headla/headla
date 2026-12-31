//! The edge cue of a pinned column in a table that has a column a phone does not draw (issue #1321): the Indexes card (Fields in order is
//! on a phone, Name in the database is not). Pin Fields, then Name, so Name is the last pinned column and Fields the last one a phone draws.
//! At 390 px and in the narrow card (`data-narrow`) the shadow belongs to Fields; Name, which is not drawn there, has none.
//!
//! The closest check is `edge_cue` in `items/table_cue.rs`, whose Title is both the last pinned column and the last phone one, so a missing
//! phone rule still draws the shadow there; it cannot pin a column a phone does not draw in the list it uses, and its file is at the limit.

use crate::driver::Admin;

const MENU: &str = "[data-testid=table-card]:has([data-testid=indexes-table]) [data-testid=columns-menu]";

/// The box shadow of the first row's cell with the label that starts with `label`, and whether it is drawn: "shadow|drawn".
fn cell_js(label: &str) -> String {
    format!(
        "(() => {{ const c = document.querySelector('[data-testid=index-row] .dt-cell[data-label^={label:?}]'); if (!c) return 'missing'; \
        const s = getComputedStyle(c); return (s.boxShadow === 'none' ? 'none' : 'shadow') + '|' + (s.display === 'none' ? 'hidden' : 'drawn'); }})()"
    )
}

/// The card around the Indexes table, to mark as narrow and back.
const CARD: &str = "document.querySelector('[data-testid=indexes-table]').closest('.dt')";

/// Pin `key` from the Columns menu of the card.
async fn pin(a: &Admin, key: &str) -> Result<(), String> {
    a.click(MENU).await?;
    a.wait("[data-testid=columns-popover]").await?;
    a.click(&format!("[data-testid=col-pin-{key}]")).await?;
    a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)").await?;
    a.wait_until("the menu to close", "!document.querySelector('[data-testid=columns-popover]')").await
}

/// Both cells as the card draws them now: what is read must be "shadow|drawn" for Fields and "none|hidden" for Name.
async fn expect(a: &Admin, place: &str) -> Result<(), String> {
    let got: (String, String) = (a.eval(&cell_js("Fields")).await?, a.eval(&cell_js("Index name")).await?);
    if got != ("shadow|drawn".into(), "none|hidden".into()) {
        return Err(format!("edge_cue {place}: Fields and Name read {got:?}, not the shadow on Fields and Name not drawn"));
    }
    Ok(())
}

/// Pin Fields and Name in the Indexes card of `ix_posts`, look at a phone and at the narrow card, and put the columns back.
pub(super) async fn phone_cue(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/ix_posts").await?;
    a.wait("[data-testid=indexes-table]").await?;
    a.resize(1440, 900).await?;
    pin(a, "fields").await?;
    pin(a, "name").await?;
    let looked = async {
        a.settled().await?;
        a.eval::<bool>(&format!("({CARD}.setAttribute('data-narrow', ''), true)")).await?;
        let narrow = expect(a, "in the narrow card").await;
        a.eval::<bool>(&format!("({CARD}.removeAttribute('data-narrow'), true)")).await?;
        narrow?;
        a.resize(390, 844).await?;
        a.settled().await?;
        expect(a, "at 390 px").await
    }
    .await;
    a.resize(1440, 900).await?;
    a.click(MENU).await?;
    a.wait("[data-testid=columns-popover]").await?;
    a.click("[data-testid=columns-reset]").await?;
    a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)").await?;
    looked?;
    Ok("with Name pinned last, the shadow stays on Fields, the last column a phone draws, at 390 px and in the narrow card".into())
}

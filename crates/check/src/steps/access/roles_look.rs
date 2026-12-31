//! How the Roles page looks (design review of issue #106): the cells of a row of the Access table have the same height and top, whatever
//! they say, and a note under Some stays on the line of the cell; in the rule builder the field, the condition and the value are as high as
//! each other, a field with fixed choices has its choices to pick from, the sentence says "Pick a status to finish this rule." until there is one, the field is named by its label ("Status"), and the block
//! starts where the words of the radio buttons above it start, with "Add condition" at the same left edge.

use crate::driver::Admin;

/// The boxes of the three controls of the first row of the rule: their heights and tops, then the left edges that have to agree.
const RULE_LOOK: &str = "(() => { const q = s => document.querySelector(s); const box = id => q(`[data-testid=panel-items-rule-${id}-0]`).closest('.select-box, .field-box').getBoundingClientRect(); \
    const r = [box('field'), box('op'), box('value')]; const dot = q('[data-testid=access-panel] .rd.active .rd-dot').getBoundingClientRect(); \
    const add = q('[data-testid=panel-items-rule-add]').getBoundingClientRect(); \
    const row = q('[data-testid=panel-items-rule-row-0]').getBoundingClientRect(); \
    return { heights: r.map(b => Math.round(b.height)), tops: r.map(b => Math.round(b.top)), lefts: r.map(b => Math.round(b.left)), row: Math.round(row.left), words: Math.round(dot.right + 8), add: Math.round(add.left) }; })()";

/// The cells of one row of the Access table: their heights and tops, and the lines of the note.
const CELLS: &str = "(() => { const b = [...document.querySelectorAll('[data-testid^=grant-articles-]')].map(e => e.getBoundingClientRect()); \
    const n = document.querySelector('[data-testid=level-articles-update-note]'); \
    const w = [...document.querySelectorAll('.access-table th.act')].map(e => Math.round(e.getBoundingClientRect().width)); \
    const dot = document.querySelector('[data-testid=level-articles-update] .level-dot'); const line = document.querySelector('[data-testid=level-articles-update] .level-line'); \
    const dots = dot && n && line ? [Math.round(dot.getBoundingClientRect().left - line.getBoundingClientRect().right), Math.round(n.getBoundingClientRect().left - dot.getBoundingClientRect().right)] : [0, 0]; \
    return { dots, widths: w, heights: b.map(r => Math.round(r.height)), tops: b.map(r => Math.round(r.top)), noteLines: n ? Math.round(n.getBoundingClientRect().height / parseFloat(getComputedStyle(n).lineHeight || '16')) : 0, noteCut: !!n }; })()";

#[derive(serde::Deserialize)]
struct Look {
    heights: Vec<i64>,
    tops: Vec<i64>,
    lefts: Vec<i64>,
    row: i64,
    words: i64,
    add: i64,
}

#[derive(serde::Deserialize)]
struct Cells {
    dots: Vec<i64>,
    widths: Vec<i64>,
    heights: Vec<i64>,
    tops: Vec<i64>,
    #[serde(rename = "noteLines")]
    note_lines: i64,
    #[serde(rename = "noteCut")]
    note_cut: bool,
}

fn same(list: &[i64]) -> bool {
    list.windows(2).all(|w| (w[0] - w[1]).abs() <= 1)
}

/// The rule builder with its first row still without a value: look, choices and sentence; the choice "draft" is then picked.
pub(super) async fn rule_rows(a: &Admin) -> Result<String, String> {
    let l: Look = a.eval(RULE_LOOK).await?;
    // The field and the condition share the first line; the value has the second line, under the field (issue #1427).
    let under = l.tops[2] >= l.tops[0] + l.heights[0] && (l.lefts[2] - l.lefts[0]).abs() <= 1;
    if !same(&l.heights) || !same(&l.tops[..2]) || !under {
        return Err(format!(
            "the field, condition and value are not alike or not in two lines: heights {:?}, tops {:?}, lefts {:?}",
            l.heights, l.tops, l.lefts
        ));
    }
    let edges = [l.row, l.words, l.add];
    if edges.iter().any(|e| (e - l.row).abs() > 2) {
        return Err(format!(
            "left edges: row {}, radio words {}, Add condition {}",
            l.row, l.words, l.add
        ));
    }
    let field: String = a.text("[data-testid=panel-items-rule-field-0]").await?;
    if field.trim() != "Status" {
        return Err(format!("the field of the rule is shown as {field:?}, not by its label"));
    }
    let typed: bool = a
        .eval(
            "document.querySelector('[data-testid=panel-items-rule-value-0]').tagName === 'INPUT'",
        )
        .await?;
    a.click("[data-testid=panel-items-rule-value-0]").await?;
    a.wait(".popover [role=option]").await?;
    let mut options: Vec<String> = a
        .eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)")
        .await?;
    // What is missing is said beside the rule, and the sentence at the bottom has no placeholder in it.
    let said: String = a.text("[data-testid=panel-items-rule-hint]").await?;
    let sentence: String = a.text("[data-testid=panel-summary]").await?;
    a.click(".popover [role=option][data-value=draft]").await?;
    options.sort();
    if typed || options != ["archived", "draft", "published"] || !said.contains("Pick a status to finish this rule.") || sentence.contains("Pick a") {
        return Err(format!(
            "the value of status: a text box {typed}, choices {options:?}, the sentence says {said:?}"
        ));
    }
    Ok(format!("the field, condition and value are {}px high, the field and the condition level and the value under the field, the block, Add condition and the note start at x={} like the words of the radio buttons, and the value of status is a dropdown of {options:?} (the sentence says \"Pick a status to finish this rule.\" until one is chosen)", l.heights[0], l.row))
}

/// Is a cell of the Access table cut off (its words or the note under them wider than the button)? How many are, in the table or the cards.
const CELLS_CUT: &str = "[...document.querySelectorAll('.level-btn')].filter(b => b.scrollWidth > b.clientWidth + 1 || [...b.querySelectorAll('*')].some(e => e.scrollWidth > e.clientWidth + 1)).length";

/// No text is cut off in a cell of the Access table, on a wide screen, a tablet and a phone; the window is put back after.
pub(super) async fn fits(a: &Admin) -> Result<String, String> {
    let mut seen = vec![];
    for (width, height) in [(1440, 900), (768, 1024), (390, 844)] {
        a.resize(width, height).await?;
        a.settled().await?;
        let cut: usize = a.eval(CELLS_CUT).await?;
        let cells: usize = a.eval("document.querySelectorAll('.level-btn').length").await?;
        seen.push((width, cut, cells));
    }
    a.resize(1280, 800).await?;
    match seen.iter().find(|(_, cut, cells)| *cut != 0 || *cells == 0) {
        Some((width, cut, cells)) => Err(format!("at {width} px {cut} of {cells} cells of the Access table are cut off (or there are none)")),
        None => Ok("no text is cut off in the cells of the Access table at 1440, 768 and 390 px".into()),
    }
}

/// One row of the Access table with All, Some (with its note) and No: the same height and top, and the note on one line.
pub(super) async fn cells(a: &Admin) -> Result<String, String> {
    let c: Cells = a.eval(CELLS).await?;
    if !same(&c.widths) || c.widths.len() != 4 {
        return Err(format!("the See, Add, Edit and Delete columns are {:?} px wide", c.widths));
    }
    if !same(&c.dots) {
        return Err(format!("the dot in a Some cell has {}px before it and {}px after it", c.dots[0], c.dots[1]));
    }
    if !same(&c.heights) || !same(&c.tops) || !c.note_cut || c.note_lines > 1 {
        return Err(format!(
            "the cells of a row: heights {:?}, tops {:?}, note lines {}",
            c.heights, c.tops, c.note_lines
        ));
    }
    Ok(format!(
        "the four action columns are {}px wide each, the cells of a row are {}px high with the same top, and the note under Some is one line",
        c.widths[0], c.heights[0]
    ))
}

//! The measured look of the reader's settings pages of issue #546, checked by the step `role-settings` while it takes their pictures
//! (`role_settings_pages::pictures`). The closest place is that file; it is near 300 lines, so the measures of the review of #546 have
//! a file of their own: the search box and the Columns button are one height, one frame and one corner; every header's arrow is after
//! its words; on a phone the cards of the roles, collections, users and tokens name every column, end inside the card's padding and
//! put each label at the top of its value; a numeric header ends where its numbers end; the built-in roles come first, with the filled
//! chip of the data model; a table fits its card; the parts of a role's Details tab are evenly spaced in a framed card; every tab of a
//! role has the same gap under the tabs; a read-only permission is a chip, not a button, and "Does not apply" stands on the chips' line
//! at their size; a form's values are one size; and a stacked header's buttons start at the title's left edge. A
//! reader's Details tab is plain words across the card; every read-only permission chip (No and "Does not apply" too) is centred on its
//! column; a role's description keeps 32 px before the members; the fields' chips are filled and every header sorts; a phone card's
//! one-line values have one height.

use crate::driver::Admin;

/// The search box and the Columns button of a list's bar: their heights, corners and frame colours, when they differ.
const TOOLBAR: &str = "(() => { const s = document.querySelector('.dt-toolbar .list-search .input'), b = document.querySelector('.dt-toolbar [data-testid=columns-menu]'); if (!s || !b) return ''; const a = getComputedStyle(s), c = getComputedStyle(b), h = e => e.getBoundingClientRect().height; const edge = st => parseFloat(st.borderTopWidth) > 0 ? st.borderTopColor : ((st.boxShadow.match(/rgba?\\([^)]*\\)/) || [''])[0]); const out = []; if (Math.abs(h(s) - h(b)) > 0.5) out.push(`search ${h(s)} px, Columns ${h(b)} px high`); if (a.borderTopLeftRadius !== c.borderTopLeftRadius) out.push(`corners ${a.borderTopLeftRadius} and ${c.borderTopLeftRadius}`); if (edge(a) !== edge(c)) out.push(`frames ${edge(a)} and ${edge(c)}`); return out.join('; '); })()";

/// The headers whose arrow is before their words, and, on the lists whose every column sorts, the headers with no arrow; only in `scope`
/// (a page may hold other tables, such as the indexes of a collection).
const ARROWS: &str = "(() => { const sorts = [...(document.querySelector('SCOPE') ?? document).querySelectorAll('.dt-head-row .dt-sort')]; const before = sorts.filter(s => { const a = s.querySelector('.dt-arrow'), l = s.querySelector('.dt-label'); return a && l && a.getBoundingClientRect().left < l.getBoundingClientRect().right - 0.5; }).map(s => s.textContent.trim()); const bare = [...(document.querySelector('SCOPE') ?? document).querySelectorAll('.dt-head-row .dt-th')].filter(t => t.textContent.trim() && !t.querySelector('.dt-arrow')).map(t => t.textContent.trim()); return { before, bare }; })()";

/// The headers `ARROWS` reads, within `scope`.
fn arrows(scope: &str) -> String {
    ARROWS.replace("SCOPE", scope)
}

/// The column names a phone card shows for its first row (`{row}` is the row's selector).
fn card_labels(row: &str) -> String {
    format!("[...(document.querySelector('{row}')?.querySelectorAll('.dt-cell') ?? [])].filter(c => c.getBoundingClientRect().height > 0).map(c => getComputedStyle(c, '::before').content).filter(x => x && x !== 'none' && x !== 'normal').map(x => x.replace(/\"/g, ''))")
}

/// On a phone card, the values that reach past the card's padding (16 px), the first value too when it comes within 8 px of the row's preview
/// button (it is the only line beside the button, issue #1221; later lines run to the card's edge), and the
/// labels that are not at the top of their value.
const CARD_EDGES: &str = "(() => { const out = []; for (const row of document.querySelectorAll('.dt-body-row')) { const box = row.getBoundingClientRect(); if (!box.height) continue; const eye = row.querySelector('.dt-preview button'); let first = true; for (const c of row.querySelectorAll(':scope > .dt-cell:not(.dt-select):not(.dt-preview):not(.dt-filler)')) { if (!c.getBoundingClientRect().height) continue; const end = eye && first ? eye.getBoundingClientRect().left - 8 : box.right - 16; first = false; const parts = [...c.children].filter(e => !e.matches('.dt-row-link')); const right = Math.max(0, ...parts.map(e => e.getBoundingClientRect().right)); if (right > end + 0.5) out.push(`${c.dataset.label} \"${c.textContent.trim().slice(0, 30)}\" ends at ${Math.round(right)} px, room to ${Math.round(end)} px`); if (!['baseline', 'first baseline', 'flex-start', 'start'].includes(getComputedStyle(c).alignItems)) out.push(`the label ${c.dataset.label} is ${getComputedStyle(c).alignItems}, not at the top`); } } return [...new Set(out)].join('; '); })()";

/// On a phone, the heights of the one-line values of each card when they differ (a value of two lines is left out), the one-line values
/// that do not start at one height in their lines (issue #546 review: a chip sat higher than a word, so the labels were unevenly spaced),
/// and a moment broken anywhere but between its day and its clock (review 2 of issue #109: it stays beside its label, and one that does
/// not fit there breaks once, each half whole).
const CARD_LINES: &str = "[...document.querySelectorAll('.dt-body-row')].map(row => { const cells = [...row.querySelectorAll(':scope > .dt-cell:not(.dt-select):not(.dt-preview):not(.dt-filler)')].filter(c => c.getBoundingClientRect().height > 0); const h = cells.map(c => c.getBoundingClientRect().height).filter(x => x < 40); const top = cells.filter(c => c.firstElementChild && c.getBoundingClientRect().height < 40).map(c => c.firstElementChild.getBoundingClientRect().top - c.getBoundingClientRect().top); const out = []; if (h.length && Math.max(...h) - Math.min(...h) > 1) out.push(`card lines of ${h.map(Math.round).join(', ')} px`); if (top.length && Math.max(...top) - Math.min(...top) > 1) out.push(`values ${top.map(x => x.toFixed(1)).join(', ')} px under the tops of their lines`); row.querySelectorAll('.dt-cell > .moment').forEach(m => { const halves = [...m.querySelectorAll(':scope > .moment-half')]; const broken = halves.length ? halves.some(h => h.getClientRects().length > 1) : m.getBoundingClientRect().height > 26; if (broken) out.push(`a moment broken inside its day or its clock: ${m.innerText}`); }); return out.join(', '); }).filter(Boolean).join('; ')";

/// The numeric headers whose words do not end where their column's numbers end.
const NUMERIC: &str = "(() => { const heads = [...document.querySelectorAll('.dt-head-row > .dt-cell')], out = []; heads.forEach((h, i) => { if (!h.classList.contains('numeric')) return; const l = h.querySelector('.dt-label'), row = document.querySelector('.dt-body-row'); const n = row?.children[i]?.firstElementChild; if (l && n && Math.abs(l.getBoundingClientRect().right - n.getBoundingClientRect().right) > 1) out.push(`${l.textContent.trim()} ends at ${Math.round(l.getBoundingClientRect().right)} px, its numbers at ${Math.round(n.getBoundingClientRect().right)} px`); }); return out.join('; '); })()";

/// The roles' Kind chips: their words in the order of the list, and those not drawn as filled, tinted chips.
const KINDS: &str = "(() => { const chips = [...document.querySelectorAll('[data-testid^=role-row-] .kind-badge')]; const unfilled = chips.filter(b => { const s = getComputedStyle(b); return /rgba\\(.*, 0\\)|transparent/.test(s.backgroundColor) || (parseFloat(s.borderTopWidth) > 0 && s.borderTopStyle !== 'none' && !/rgba\\(.*, 0\\)|transparent/.test(s.borderTopColor) && s.borderTopColor !== s.backgroundColor); }).length; return { words: chips.map(b => b.textContent.trim()), unfilled }; })()";

/// The chips of the fields' table that are not filled (an outline chip beside the filled Type chips of the row).
const FIELD_CHIPS: &str = "[...document.querySelectorAll('[data-testid=field-row] .badge')].filter(b => b.getBoundingClientRect().width && /rgba\\(.*, 0\\)|transparent/.test(getComputedStyle(b).backgroundColor)).length";

/// On a wide window, the role rows whose description's words end less than 32 px before the members' words (text only, not padding) (the two read as one line).
const DESCRIPTION_GAP: &str = "(() => { const text = c => { const w = document.createTreeWalker(c, NodeFilter.SHOW_TEXT), rs = []; let n; while ((n = w.nextNode())) { const r = document.createRange(); r.selectNodeContents(n); const b = r.getBoundingClientRect(); if (b.width) rs.push(b); } return { left: Math.min(...rs.map(b => b.left)), right: Math.max(...rs.map(b => b.right)) }; }; return [...document.querySelectorAll('[data-testid^=role-row-]')].map(row => { const d = row.querySelector('[data-label=Description]'), m = row.querySelector('[data-label=Members]'); if (!d || !m) return ''; const gap = text(m).left - text(d).right; return gap < 32 ? `${d.textContent.trim()}: ${Math.round(gap)} px before the members` : ''; }).filter(Boolean).join('; '); })()";

/// How much wider than its card a list's table is.
const TABLE_FIT: &str = "(() => { const s = document.querySelector('.dt-scroll'); return s ? Math.max(0, s.scrollWidth - s.clientWidth) : 0; })()";

/// The names in the users' cards that take more than one line.
const NAMES: &str = "[...document.querySelectorAll('.dt-body-row .user-name > span')].filter(s => s.getBoundingClientRect().height > 1.5 * (parseFloat(getComputedStyle(s).lineHeight) || 20)).map(s => s.textContent.trim()).join(', ')";

/// The token cells that take more than one line (a table cell never wraps).
const TOKEN_CELLS: &str = "[...document.querySelectorAll('[data-testid=token-row] .dt-cell > span')].filter(s => s.getBoundingClientRect().height > 1.5 * (parseFloat(getComputedStyle(s).lineHeight) || 20)).map(s => s.textContent.trim()).join(', ')";

/// The reader's Details tab of a role: the name and description are plain words that fill the card (their right edge at the card's
/// padding, 16 px or less from its frame), the card is framed and starts at the tabs. The key of the Editor role is plain text like the
/// name; under it, only what the key is for: a reader types nothing, so no typing rule (review of #239). Labels look unlike their
/// values, and help is 13 px or more (issue #419, #495 review, review of #239).
const DETAILS: &str = "(() => { const r = e => e.getBoundingClientRect(); const list = document.querySelector('[data-testid=role-details-read]'), card = document.querySelector('.role-body'), tabs = document.querySelector('.role-page [role=tablist]'); if (!list || !card || !tabs) return 'no plain name and description, card or tabs'; const out = []; const gap = r(card).right - r(list).right; if (gap > 32) out.push(`the name and description end ${Math.round(gap)} px before the card's right edge`); if (Math.abs(r(card).left - r(tabs).left) > 1) out.push('the card does not start at the tabs'); if (parseFloat(getComputedStyle(card).borderTopWidth) === 0) out.push('the card has no frame'); \
    const key = document.querySelector('[data-testid=role-key-read]'), rule = document.querySelector('.details-read .key-rule'); \
    const nm = document.querySelector('[data-testid=role-name-read]'); if (!key || !nm || parseFloat(getComputedStyle(key).borderTopWidth) > 0 || getComputedStyle(key).fontFamily !== getComputedStyle(nm).fontFamily) out.push('the key is drawn as a box or in the type of code, not as text like the name'); \
    const said = (rule?.innerText || '').toLowerCase(); if (!said.includes('scripts find the role') || said.includes('lower-case')) out.push(`the key's words for a reader read ${JSON.stringify(rule?.innerText)}`); \
    else if (r(rule).height > 2 * parseFloat(getComputedStyle(rule).lineHeight) + 1) out.push('the key words for a reader take more than two lines'); \
    const dt = document.querySelector('.details-read dt'); if (dt && nm) { const a = getComputedStyle(dt), b = getComputedStyle(nm); if (a.fontWeight === b.fontWeight && a.color === b.color && a.fontSize === b.fontSize) out.push('the labels look like their values'); } \
    for (const e of [rule, document.querySelector('.role-tab > .description')].filter(Boolean)) if (parseFloat(getComputedStyle(e).fontSize) < 13) out.push(`help text at ${getComputedStyle(e).fontSize}`); \
    return out.join('; '); })()";

/// The read-only cells of the permissions that are drawn as buttons: a frame, or the whole width of their cell.
const STATIC_CELLS: &str = "[...document.querySelectorAll('[data-testid=permissions-table] .level-static')].filter(e => parseFloat(getComputedStyle(e).borderTopWidth) > 0 || e.getBoundingClientRect().width >= e.closest('td').getBoundingClientRect().width - 16).length";

/// The "Does not apply" words that are not on the line of the chips of their row, or not at their size.
const NOT_APPLY: &str = "[...document.querySelectorAll('[data-testid=permissions-table] td.na > span')].filter(n => n.getBoundingClientRect().height > 0).map(n => { const chip = n.closest('tr').querySelector('.level-static'); if (!chip) return ''; const a = n.getBoundingClientRect(), c = chip.getBoundingClientRect(), out = []; const off = (a.top + a.bottom) / 2 - (c.top + c.bottom) / 2; if (Math.abs(off) > 1) out.push(`its middle ${off.toFixed(1)} px off the chips`); const fa = getComputedStyle(n).fontSize, fc = getComputedStyle(chip).fontSize; if (fa !== fc) out.push(`${fa} beside ${fc} chips`); return out.join(', '); }).filter(Boolean).join('; ')";

/// On a wide window, the read-only chips (All, No, "Does not apply") that are not centred on their column, and the "Does not apply"
/// words not drawn as the muted No chip is (its fill).
const CENTRED: &str = "(() => { const mid = e => { const r = e.getBoundingClientRect(); return (r.left + r.right) / 2; }; const out = []; for (const c of document.querySelectorAll('[data-testid=permissions-table] :is(.level-static, .level-na)')) { const td = c.closest('td'); if (c.getBoundingClientRect().width && Math.abs(mid(c) - mid(td)) > 1) out.push(`${c.textContent.trim()} ${Math.round(mid(c) - mid(td))} px off its column`); } const no = document.querySelector('[data-testid=permissions-table] .level-no.level-static'), na = document.querySelector('[data-testid=permissions-table] .level-na'); if (no && na && getComputedStyle(no).backgroundColor !== getComputedStyle(na).backgroundColor) out.push('Does not apply is not drawn as the No chip'); return [...new Set(out)].join('; '); })()";

/// How far under the tabs of a role its first framed box starts: the card, or on a phone (no frame) the first box in it.
const UNDER_TABS: &str = "(() => { const t = document.querySelector('.role-page [role=tablist]'), b = document.querySelector('.role-body'); if (!t || !b) return -1; const framed = parseFloat(getComputedStyle(b).borderTopWidth) > 0 ? b : (b.querySelector('.plain-box, .access-table tr, .empty') ?? b); return framed.getBoundingClientRect().top - t.getBoundingClientRect().bottom; })()";

/// The font size of the profile's text boxes and of its select box, when they differ.
const VALUES: &str = "(() => { const i = document.querySelector('[data-testid=user-tab-profile] input.input'), s = document.querySelector('[data-testid=user-tab-profile] .select-trigger'); if (!i || !s) return 'no text box or select box'; const a = getComputedStyle(i).fontSize, b = getComputedStyle(s).fontSize; return a === b ? '' : `text ${a}, select ${b}`; })()";

/// How far the first button of a stacked header starts from the header's left edge (the icon tile's edge, where the page's content starts).
const STACKED: &str = "(() => { const t = document.querySelector('.page-head'), b = document.querySelector('.page-head .page-actions > *'); return t && b ? Math.abs(b.getBoundingClientRect().left - t.getBoundingClientRect().left) : 999; })()";

/// The columns the phone card of each list must name.
fn wanted_cards(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    match name {
        "roles" => Some(("[data-testid^=role-row-]", &["Role", "Description", "Members", "Kind"])),
        "model" => Some(("[data-testid=collection-row]", &["Collection", "Fields", "Kind", "Note"])),
        "users" => Some(("[data-testid=user-row]", &["Name", "Email", "Role", "Status", "Last sign-in"])),
        "tokens" => Some(("[data-testid=token-row]", &["Name", "Role", "Token", "Status", "Expires", "Last used", "Created"])),
        _ => None,
    }
}

/// The bar, the headers and, on a phone, the cards of a list.
async fn list(a: &Admin, name: &str, w: u32) -> Result<(), String> {
    let bar: String = a.eval(TOOLBAR).await?;
    if !bar.is_empty() {
        return Err(format!("the bar of {name} at {w} px: {bar}"));
    }
    let scope = if name == "model-articles" { "[data-testid=fields-table]" } else { "body" };
    let arrows: serde_json::Value = a.eval(&arrows(scope)).await?;
    let all_sort = matches!(name, "roles" | "model" | "model-articles");
    if arrows["before"].as_array().is_some_and(|b| !b.is_empty()) || (all_sort && w > 600 && arrows["bare"].as_array().is_some_and(|b| !b.is_empty())) {
        return Err(format!("the headers of {name} at {w} px: {arrows}"));
    }
    if let (Some((row, want)), true) = (wanted_cards(name), w <= 600) {
        let shown: Vec<String> = a.eval(&card_labels(row)).await?;
        if shown != want {
            return Err(format!("a phone card of {name} names {shown:?}, not {want:?}"));
        }
    }
    let mut fault: String = if w <= 600 { a.eval(CARD_EDGES).await? } else { a.eval(NUMERIC).await? };
    if fault.is_empty() && w <= 600 && matches!(name, "tokens" | "users") {
        fault = a.eval(CARD_LINES).await?;
    }
    let wider: f64 = a.eval(TABLE_FIT).await?;
    if !fault.is_empty() || wider > 1.0 {
        return Err(format!("{name} at {w} px: {fault}; the table is {wider} px wider than its card"));
    }
    if name == "roles" && w > 600 {
        let close: String = a.eval(DESCRIPTION_GAP).await?;
        if !close.is_empty() {
            return Err(format!("the roles at {w} px: {close}"));
        }
    }
    if name == "roles" { kinds(a, w).await } else { Ok(()) }
}

/// The roles' Kind: every built-in role before the custom ones, each kind a filled chip as on the data model page.
async fn kinds(a: &Admin, w: u32) -> Result<(), String> {
    let k: serde_json::Value = a.eval(KINDS).await?;
    let words: Vec<&str> = k["words"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect();
    let custom_first = words.iter().position(|k| *k != "Built-in").unwrap_or(words.len());
    if words.first() != Some(&"Built-in") || words[custom_first..].contains(&"Built-in") || k["unfilled"].as_u64() != Some(0) {
        return Err(format!("the roles at {w} px: kinds in the order {words:?}, {} chips not filled", k["unfilled"]));
    }
    Ok(())
}

/// The Permissions tab: its gap under the tabs is the gap of the Details tab, and it is left on the Permissions tab again.
async fn under_tabs(a: &Admin) -> Result<String, String> {
    let permissions: f64 = a.eval(UNDER_TABS).await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-details]").await?;
    a.settled().await?;
    let details: f64 = a.eval(UNDER_TABS).await?;
    a.click("[data-testid=tab-permissions]").await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.settled().await?;
    Ok(if (permissions - details).abs() > 1.0 { format!("{permissions} px under the tabs, the Details tab {details} px") } else { String::new() })
}

/// The measures of the page `name` at the width `w`, as the pictures take it; an error names what is off.
pub(super) async fn check(a: &Admin, name: &str, w: u32) -> Result<(), String> {
    let fault: String = match name {
        "roles" | "model" => return list(a, name, w).await,
        "tokens" => {
            list(a, name, w).await?;
            a.eval(TOKEN_CELLS).await?
        }
        "users" => {
            list(a, name, w).await?;
            a.eval(NAMES).await?
        }
        "role-details" => a.eval(DETAILS).await?,
        "model-articles" => {
            if w > 600 {
                list(a, name, w).await?;
            }
            match a.eval::<u32>(FIELD_CHIPS).await? {
                0 => String::new(),
                n => format!("{n} chips of the fields are not filled"),
            }
        }
        "role-permissions" => match a.eval::<u32>(STATIC_CELLS).await? {
            0 => [a.eval::<String>(NOT_APPLY).await?, if w > 759 { a.eval::<String>(CENTRED).await? } else { String::new() }, under_tabs(a).await?].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("; "),
            n => format!("{n} read-only cells look like buttons"),
        },
        "user" if w <= 600 => a.eval(VALUES).await?,
        _ => String::new(),
    };
    let stacked = if name == "tokens" && w <= 600 { a.eval::<f64>(STACKED).await? } else { 0.0 };
    if !fault.is_empty() || stacked > 1.0 {
        return Err(format!("{name} at {w} px: {fault}; the header's buttons start {stacked} px from the left edge of the header"));
    }
    Ok(())
}

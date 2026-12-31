//! The presses a menu needs (issue #556), apart from the browser so a test can drive them.

/// How many times the button is pressed in all, for one opening or one pick, before the step gives up.
pub(crate) const PRESSES: usize = 3;

/// What the presses need of a page with a menu: the page in the browser, or one a test makes up.
pub(crate) trait MenuPage {
    /// Is the list on the page now?
    async fn shown(&self) -> bool;
    /// Press the button; why the press may not have reached it ('' when it was pressable): disabled, or what lay over its middle.
    async fn press(&self) -> Result<String, String>;
    /// Wait the time one press has for the list; true when it came.
    async fn came(&self) -> bool;
    /// Wait until the page is still; true when the list is still there then.
    async fn stays(&self) -> bool;
    /// What the page did since the last call ('' when nothing).
    async fn happened(&self) -> String;
    /// Click the entry when the list is shown; false when it is not.
    async fn choose(&self) -> Result<bool, String>;
}

/// Open the menu: press its button, see the list come and stay until the page is still. A list that does not come, or comes and goes
/// again, gets another press, at most [`PRESSES`] in all. A list that is there before a press (it came after the time of the last one) is
/// open: it is never pressed again, as that would shut it. Gives what the report should say ([`said`]), or what every press did.
pub(crate) async fn open<P: MenuPage>(page: &P) -> Result<String, String> {
    let mut rounds = Vec::new();
    opened(page, &mut rounds).await?;
    Ok(said(&rounds))
}

/// The rounds of [`open`], added to `rounds`: one line per round, each round at most one press. The rounds of every opening of one
/// [`pick`] share `rounds`, so the button is pressed at most [`PRESSES`] times in all.
async fn opened<P: MenuPage>(page: &P, rounds: &mut Vec<String>) -> Result<(), String> {
    while rounds.len() < PRESSES {
        let n = rounds.len() + 1;
        let lead = match pressed(page).await {
            Ok(lead) => lead,
            Err(e) if rounds.is_empty() => return Err(format!("press {n} failed: {e}")),
            Err(e) => {
                return Err(format!(
                    "press {n} failed: {e} (before: {})",
                    rounds.join("; ")
                ))
            }
        };
        let stayed = page.came().await && page.stays().await;
        let did = page.happened().await;
        rounds.push(format!(
            "{lead}{}",
            if did.is_empty() {
                "the page did nothing"
            } else {
                &did
            }
        ));
        if stayed {
            return Ok(());
        }
    }
    Err(format!(
        "did not stay open after {PRESSES} presses: {}",
        rounds.join("; ")
    ))
}

/// Press the button unless the list is already shown; the start of the round's line.
async fn pressed<P: MenuPage>(page: &P) -> Result<String, String> {
    if page.shown().await {
        return Ok(
            "the list came after the time of the last press, with no press now; ".to_string(),
        );
    }
    let cover = page.press().await?;
    Ok(if cover.is_empty() {
        cover
    } else {
        format!("{cover}; ")
    })
}

/// Open the menu and click its entry while the list is on the page; a list that went in the moment before the click is opened again,
/// with the presses left of [`PRESSES`].
pub(crate) async fn pick<P: MenuPage>(page: &P) -> Result<String, String> {
    let mut rounds = Vec::new();
    loop {
        opened(page, &mut rounds).await?;
        if page.choose().await? {
            return Ok(said(&rounds));
        }
        if let Some(last) = rounds.last_mut() {
            last.push_str(", then the list went before its entry was clicked");
        }
        if rounds.len() >= PRESSES {
            return Err(format!(
                "the entry was gone at every click: {}",
                rounds.join("; ")
            ));
        }
    }
}

/// The sentence a report gives for the presses a menu needed: nothing when the first press opened it for good.
pub fn said(presses: &[String]) -> String {
    match presses {
        [] | [_] => String::new(),
        [.., last] => format!(
            "the menu opened on press {} of {PRESSES} ({}; then {last})",
            presses.len(),
            presses[..presses.len() - 1].join("; ")
        ),
    }
}

/// The answers of a step's menus for its report line: those not empty, in brackets after a space; nothing when all are empty.
pub fn noted(notes: &[String]) -> String {
    let said: Vec<&str> = notes
        .iter()
        .map(String::as_str)
        .filter(|n| !n.is_empty())
        .collect();
    if said.is_empty() {
        String::new()
    } else {
        format!(" ({})", said.join("; "))
    }
}

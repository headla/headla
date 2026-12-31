//! Save and reload: the first value is saved and the API holds exactly what the script says; the item page, loaded again, shows the same
//! value; saved again after another field changed, the API still holds it (a control that rewrites its value when it is loaded fails).

use super::judge::stored_matches;
use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct RoundTrip;

pub static ENTRY: RoundTrip = RoundTrip;

impl Entry for RoundTrip {
    fn id(&self) -> &'static str {
        "round-trip"
    }

    fn order(&self) -> u16 {
        80
    }
}

/// The API holds what the script says.
async fn holds(f: &Field<'_>, id: &str, when: &str) -> Result<(), String> {
    let got = f.stored(id).await?;
    if !stored_matches(f.script.first.stored, &got) {
        return Err(format!("{when}, the API holds {got}, not {}", f.script.first.stored));
    }
    Ok(())
}

async fn trip(f: &Field<'_>, id: &str) -> Result<(), String> {
    holds(f, id, "saved").await?;
    f.open_item(id).await?;
    f.shows(f.script.first.shown, "loaded again").await?;
    f.a.type_into("[data-testid=field-name]", "round trip again").await?;
    f.a.click("[data-testid=save]").await?;
    let left = format!("!location.pathname.endsWith('/{id}') || !document.querySelector('[data-changed=true]')");
    f.a.wait_until("the second save", &left).await?;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    holds(f, id, "saved again with another field changed").await
}

impl Check for RoundTrip {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.put_first().await?;
            let id = f.save_new(&format!("round trip {}", f.control)).await?;
            let done = trip(f, &id).await;
            f.remove(&id).await;
            done?;
            Ok(format!("saved as {}, shown again as {:?}, kept by a second save", f.script.first.stored, f.script.first.shown))
        })
    }
}

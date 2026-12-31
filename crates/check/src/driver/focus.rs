//! The keyboard focus (issue #530): which element has it, and Tab until a given one has it. The Settings and the Roles steps
//! share these instead of each writing them out.

use super::Admin;

impl Admin {
    /// The test id of the element that has the keyboard focus (its id when it has no test id), or "".
    pub async fn focused(&self) -> String {
        self.eval(
            "document.activeElement?.getAttribute('data-testid') ?? document.activeElement?.id ?? ''",
        )
        .await
        .unwrap_or_default()
    }

    /// Press Tab until the element with this test id has the focus (at most `limit` presses).
    pub async fn tab_to(&self, testid: &str, limit: usize) -> Result<(), String> {
        for _ in 0..limit {
            if self.focused().await == testid {
                return Ok(());
            }
            self.press("Tab").await?;
        }
        if self.focused().await == testid {
            return Ok(());
        }
        Err(format!(
            "Tab did not reach {testid} in {limit} presses (stopped at {})",
            self.focused().await
        ))
    }
}

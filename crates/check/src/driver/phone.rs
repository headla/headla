//! A check at phone size (issue #530): the window at 390 by 844 px, then put back as it was. A window that cannot be put back
//! fails the check, and never hides what the check found.

use super::Admin;

impl Admin {
    /// Run `check` with the window at 390 by 844 px, then put the window back to the size it had.
    pub async fn at_phone<T>(
        &self,
        check: impl AsyncFnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let was: Vec<u32> = self.eval("[innerWidth, innerHeight]").await?;
        self.resize(390, 844).await?;
        let seen = check().await;
        let (w, h) = (
            was.first().copied().unwrap_or(1280),
            was.get(1).copied().unwrap_or(800),
        );
        with_restore(seen, self.resize(w, h).await)
    }
}

/// What the check found, with the fault of putting the window back added to it (never hiding it).
fn with_restore<T>(seen: Result<T, String>, back: Result<(), String>) -> Result<T, String> {
    match (seen, back) {
        (Err(e), Err(r)) => Err(format!("{e}; the window could not be put back either: {r}")),
        (Ok(_), Err(r)) => Err(format!("the window could not be put back: {r}")),
        (seen, Ok(())) => seen,
    }
}

#[cfg(test)]
mod tests {
    use super::with_restore;

    #[test]
    fn a_fault_of_the_phone_measures_is_kept_when_the_window_cannot_be_put_back() {
        let both = with_restore::<()>(
            Err("phone: the tab is 30 px high".into()),
            Err("resize failed".into()),
        );
        assert_eq!(both, Err("phone: the tab is 30 px high; the window could not be put back either: resize failed".into()));
    }

    #[test]
    fn a_window_that_cannot_be_put_back_fails_the_step_even_when_the_measures_pass() {
        assert_eq!(
            with_restore(Ok(()), Err("resize failed".into())),
            Err("the window could not be put back: resize failed".into())
        );
    }

    #[test]
    fn the_measures_decide_when_the_window_is_put_back() {
        assert_eq!(
            with_restore::<()>(Err("phone: cut".into()), Ok(())),
            Err("phone: cut".into())
        );
        assert_eq!(with_restore(Ok(()), Ok(())), Ok(()));
    }
}

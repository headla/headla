//! What a relation field offers to pick from (issue #1698): still on its way, not to be had, or the items. A control has to tell the three apart:
//! only a list that came says what there is, so only then may it say that there is nothing to pick, or take a saved item away.

/// The choices of a relation field.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Offered {
    /// Still on their way (also what a field that picks from no items has).
    #[default]
    Loading,
    /// They could not be read: why, in the words of the answer.
    Failed(String),
    /// (id, label) of the items to pick from.
    Known(Vec<(String, String)>),
}

impl Offered {
    /// The choices that came; none while they load or when they could not be read.
    pub fn pairs(&self) -> &[(String, String)] {
        match self {
            Offered::Known(pairs) => pairs,
            Offered::Loading | Offered::Failed(_) => &[],
        }
    }

    /// Why the choices could not be read, when they could not.
    pub fn failure(&self) -> Option<&str> {
        match self {
            Offered::Failed(why) => Some(why),
            Offered::Loading | Offered::Known(_) => None,
        }
    }
}

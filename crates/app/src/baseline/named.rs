//! Holding several baselines by name (tl#2086): the one set last is the selected one, and the rest
//! sit in its `others`.

use super::Baseline;
use std::sync::Arc;

impl Baseline {
    /// This baseline as the selected one over `before`, the selected one in force. The baselines
    /// `before` held stay in `others`, except one under this name, which this replaces. `before`
    /// joins them unless it has this name, with its own `others` emptied so none holds another.
    /// Undo hands back `before` whole, and an edit that carries the result puts it back whole.
    #[must_use]
    pub(crate) fn joined(self, before: Option<&Arc<Baseline>>) -> Baseline {
        let Some(before) = before else {
            return self;
        };
        let mut others = before.others.clone();
        others.retain(|other| other.name != self.name);
        if before.name != self.name {
            others.push(if before.others.is_empty() {
                Arc::clone(before)
            } else {
                Arc::new(before.as_ref().clone().with_others(Vec::new()))
            });
        }
        self.with_others(others)
    }
}

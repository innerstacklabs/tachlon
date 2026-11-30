//! Holding several baselines by name (tl#2086): the one set last is the selected one, and the rest
//! sit in its `others`.

use super::Baseline;
use crate::Session;
use crate::edit::{Edit, EditError};
use std::sync::Arc;

impl Session {
    /// Make the baseline held under `name` the selected one: bars, columns and counts compare
    /// against it, and the one in force moves to `others`. One undo step through
    /// [`Edit::SetBaseline`], so the gate refuses it as it refuses any baseline change. Selecting
    /// the selected one changes nothing and records nothing.
    ///
    /// # Errors
    /// [`EditError::UnknownBaseline`] when the chart holds none under `name`, else the edit's refusal.
    pub fn select_baseline(&mut self, name: &str) -> Result<(), EditError> {
        let unknown = || EditError::UnknownBaseline { name: name.into() };
        let held = self.baseline.as_ref().ok_or_else(unknown)?;
        if held.name() == Some(name) {
            return Ok(());
        }
        let baseline = Baseline::selecting(held, name).ok_or_else(unknown)?;
        self.edit(Edit::SetBaseline {
            baseline: Some(baseline),
        })
    }
}

impl Baseline {
    /// The baseline `held` holds under `name` as the selected one over `held`, or `held` itself when it has that name.
    pub(crate) fn selecting(held: &Arc<Baseline>, name: &str) -> Option<Arc<Baseline>> {
        if held.name() == Some(name) {
            return Some(Arc::clone(held));
        }
        let target = held.others.iter().find(|o| o.name() == Some(name))?;
        Some(Arc::new(target.as_ref().clone().joined(Some(held))))
    }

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

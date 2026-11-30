//! The four edits that set, extend, reset and clear the baseline.

use super::Baseline;
use crate::Session;
use crate::edit::{Edit, EditError};
use engine::{ScheduleError, TaskId};
use std::sync::Arc;

impl Session {
    /// Set a baseline: `with` when it is `Some`, else a snapshot of the solution as it is. The
    /// inverse puts back the one that was in force: the same `Arc`, or a clear when there was none.
    pub(crate) fn run_set_baseline(&mut self, with: Option<Arc<Baseline>>) -> (Edit, f64) {
        let new = with.unwrap_or_else(|| {
            let snapshot = Baseline::snapshot(&self.schedule, &self.solution, self.data_date);
            Arc::new(snapshot.joined(self.baseline.as_ref()))
        });
        let inverse = match self.baseline.replace(new) {
            Some(before) => Edit::SetBaseline {
                baseline: Some(before),
            },
            None => Edit::ClearBaseline,
        };
        self.baseline_changed();
        (inverse, 0.0)
    }

    /// Give the tasks added since the baseline their current dates as baseline, leaving every
    /// other entry as it was: one [`Edit::SetBaseline`] step, so undo and redo are the existing
    /// ones. Refused when there is no baseline.
    ///
    /// # Errors
    /// [`EditError::NoBaseline`] when there is no baseline, else the edit's refusal.
    pub fn run_add_new_to_baseline(&mut self) -> Result<(), EditError> {
        let with = self
            .baseline
            .as_ref()
            .ok_or(EditError::NoBaseline)?
            .with_new_tasks(&self.schedule, &self.solution);
        self.edit(Edit::SetBaseline {
            baseline: Some(Arc::new(with)),
        })
    }

    /// Reset `task`'s baseline entry to its current dates and float, leaving every other entry as
    /// it was: one [`Edit::SetBaseline`] step, so undo and redo are the existing ones.
    ///
    /// # Errors
    /// [`EditError::NoBaseline`], a deleted task, [`EditError::BaselineOnSummary`] or
    /// [`EditError::NotInBaseline`], else the edit's refusal.
    pub fn run_rebaseline_task(&mut self, task: TaskId) -> Result<(), EditError> {
        let baseline = self.baseline.as_ref().ok_or(EditError::NoBaseline)?;
        if !self.is_live(task) {
            return Err(ScheduleError::UnknownTask(task).into());
        }
        let name = || self.meta[task.0 as usize].name.clone();
        if self.outline.as_ref().is_some_and(|o| o.is_summary(task)) {
            return Err(EditError::BaselineOnSummary { name: name() });
        }
        let with = baseline
            .with_task_reset(task, &self.solution)
            .ok_or_else(|| EditError::NotInBaseline { name: name() })?;
        self.edit(Edit::SetBaseline {
            baseline: Some(Arc::new(with)),
        })
    }

    /// Clear the baseline. Refused when there is none, so no step records nothing.
    pub(crate) fn run_clear_baseline(&mut self) -> Result<(Edit, f64), EditError> {
        let before = self.baseline.take().ok_or(EditError::NoBaseline)?;
        self.baseline_changed();
        let inverse = Edit::SetBaseline {
            baseline: Some(before),
        };
        Ok((inverse, 0.0))
    }
}

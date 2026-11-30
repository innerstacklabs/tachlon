//! The steps that put a host edit's old values back.

use super::update::Values;
use crate::{edit::Edit, history::Step};
use engine::TaskId;

impl Values {
    /// The steps that put `old` back where `self` is, one for each of the name, duration, start floor and limits
    /// that differ, in the order a call sets them: an undo runs them newest first.
    pub(super) fn steps_back(&self, old: &Values, task: TaskId) -> Vec<Step> {
        [
            (self.name != old.name).then(|| Edit::Rename {
                task,
                name: old.name.clone(),
            }),
            (self.duration != old.duration).then(|| Edit::SetDuration {
                task,
                minutes: old.duration,
            }),
            (self.snet != old.snet).then(|| Edit::Move {
                task,
                snet: old.snet,
            }),
            (self.limit != old.limit).then(|| Edit::SetLimit {
                task,
                limit: old.limit,
            }),
        ]
        .into_iter()
        .flatten()
        .map(Step::plain)
        .collect()
    }
}

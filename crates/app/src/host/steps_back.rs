//! The steps that put a host edit's old values back.

use super::update::{Progress, Values};
use crate::{edit::Edit, history::Step};
use engine::TaskId;

impl Values {
    /// The steps that put `old` back where `self` is, one for each of the name, duration, start floor and limits
    /// that differ and one for the actual dates and remaining work, in the order a call sets them: an undo runs
    /// them newest first. A percent is worked out after the call's first writes, so until it is, `self` holds no
    /// progress and the step is there: `old.progress` is what it puts back.
    pub(super) fn steps_back(&self, old: &Values, task: TaskId) -> Vec<Step> {
        (self.edits_back(old, task, false).into_iter())
            .map(Step::plain)
            .collect()
    }

    /// The edits Undo's profile gate is asked about: [`Values::steps_back`], and for a record with a percent the
    /// put-back of `old.progress` too, since the dates given beside a percent can equal the held ones while the
    /// worked-out remaining work does not.
    pub(super) fn gate_back(&self, old: &Values, task: TaskId) -> Vec<Edit> {
        self.edits_back(old, task, true)
    }

    fn edits_back(&self, old: &Values, task: TaskId, gate: bool) -> Vec<Edit> {
        let changed =
            |was: &Progress| (gate && self.percent.is_some()) || self.progress != Some(*was);
        let progress = old.progress.filter(changed);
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
            progress.map(|was| Edit::SetProgress {
                task,
                actual_start: was.start,
                actual_finish: was.finish,
                remaining: was.remaining,
            }),
            (self.resources != old.resources).then(|| Edit::SetResources {
                task,
                resources: old.resources.clone(),
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Whether a call that sets `self` changes nothing: no step puts a value back, and no percent is still to be
    /// worked out (it can leave the dates a record gave beside it as they were, and still set the remaining work).
    pub(super) fn is_unchanged(&self, old: &Values, task: TaskId) -> bool {
        self.percent.is_none() && self.steps_back(old, task).is_empty()
    }
}

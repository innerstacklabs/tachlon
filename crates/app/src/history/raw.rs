//! The Undo and Redo of a host edit (decision 0019): each value it replaced is written back with the
//! setter the edit used and no guard, so a task with actual dates takes it, then the schedule is solved once.

use super::{Entry, Source, Step};
use crate::{
    Session,
    edit::{Edit, EditError},
};
use engine::{ScheduleError, Task, TaskId};

impl Session {
    /// Record the `inverses` of a host edit's writes, in the order the edit made them, as one undo step.
    pub(crate) fn record_raw(&mut self, mut inverses: Vec<Step>, source: Source) {
        inverses.reverse();
        self.commit(Entry::Raw(inverses), source);
    }

    /// Write each step's value, solve once, and answer the entry that puts back what was replaced. A refusal
    /// puts back what was written, so nothing changes on `Err`.
    pub(super) fn run_raw(&mut self, steps: Vec<Step>) -> Result<(Entry, f64), EditError> {
        let mut inverses = Vec::with_capacity(steps.len());
        for step in steps {
            match self.put_raw(step.edit) {
                Ok(inverse) => inverses.push(inverse),
                Err(error) => {
                    self.put_back_raw(&inverses);
                    return Err(error);
                }
            }
        }
        let elapsed = self.solve_full(None, |session| session.put_back_raw(&inverses))?;
        inverses.reverse();
        Ok((Entry::Raw(inverses), elapsed))
    }

    fn put_back_raw(&mut self, inverses: &[Step]) {
        for step in inverses.iter().rev() {
            let _ = self.put_raw(step.edit.clone());
        }
    }

    fn live(&self, task: TaskId) -> Result<&Task, ScheduleError> {
        let found = self.schedule.tasks().get(task.0 as usize);
        found
            .filter(|t| !t.deleted)
            .ok_or(ScheduleError::UnknownTask(task))
    }

    /// Write one value and answer the step that puts the old one back.
    fn put_raw(&mut self, edit: Edit) -> Result<Step, EditError> {
        let inverse = match edit {
            Edit::Rename { task, name } => {
                self.live(task)?;
                let old = std::mem::replace(&mut self.meta[task.0 as usize].name, name);
                Edit::Rename { task, name: old }
            }
            Edit::SetDuration { task, minutes } => {
                let old = self.live(task)?.duration;
                self.schedule.set_duration(task, minutes)?;
                Edit::SetDuration { task, minutes: old }
            }
            Edit::Move { task, snet } => {
                let old = self.live(task)?.snet;
                self.schedule.set_snet(task, snet)?;
                Edit::Move { task, snet: old }
            }
            Edit::SetLimit { task, limit } => {
                let old = self.live(task)?.limit;
                self.schedule.set_limit(task, limit)?;
                Edit::SetLimit { task, limit: old }
            }
            Edit::SetProgress {
                task,
                actual_start,
                actual_finish,
                remaining,
            } => {
                let old = self.live(task)?;
                let (was_start, was_finish, was_remaining) =
                    (old.actual_start, old.actual_finish, old.remaining);
                self.schedule.set_remaining(task, remaining)?;
                self.schedule.set_actual_start(task, actual_start)?;
                self.schedule.set_actual_finish(task, actual_finish)?;
                Edit::SetProgress {
                    task,
                    actual_start: was_start,
                    actual_finish: was_finish,
                    remaining: was_remaining,
                }
            }
            other => return Ok(self.run_step(Step::plain(other), true)?.0),
        };
        Ok(Step::plain(inverse))
    }
}

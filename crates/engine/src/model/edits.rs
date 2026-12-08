//! The task-edit methods: set a constraint, the data date or a duration, and delete or restore a task.

#[cfg(doc)]
use super::MAX_DURATION;
use super::range::{self, RangeInput, RangeItem};
use super::{Schedule, ScheduleError, TaskId};
use crate::calendar::{Instant, Minutes};

impl Schedule {
    /// Set or clear a start-no-earlier-than constraint. Keeps the cached
    /// topological order: a drag changes only a constraint.
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError::UnknownTask`] for an unknown or deleted task and
    /// [`ScheduleError::OutOfRange`] for a date out of range.
    pub fn set_snet(&mut self, task: TaskId, snet: Option<Instant>) -> Result<(), ScheduleError> {
        let t = self.live_mut(task)?;
        range::check_date(RangeInput::Snet, RangeItem::Task(task), snet)?;
        t.snet = snet;
        Ok(())
    }

    /// Set or clear the data date. Work that has not started cannot start before it: the forward
    /// pass floors every such task's early start at the data date, as a start-no-earlier-than
    /// would. A date before the origin acts as the origin. Keeps the cached topological order.
    ///
    /// The data date reaches every unstarted task, so the cones
    /// ([`Schedule::recompute_cone`], [`Schedule::recompute_duration_cone_moved`]) cannot bring a
    /// solution up to date after it changes: call [`Schedule::compute`].
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError::OutOfRange`] for a date out of range, and nothing changes.
    pub fn set_data_date(&mut self, data_date: Option<Instant>) -> Result<(), ScheduleError> {
        range::check_date(RangeInput::DataDate, RangeItem::Schedule, data_date)?;
        self.data_date = data_date;
        Ok(())
    }

    /// Set a task's duration, in working minutes of its calendar (zero makes
    /// a milestone). Keeps the cached topological order: only a task field
    /// changes. A negative duration or one over [`MAX_DURATION`] is refused and nothing changes.
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError::UnknownTask`] for an unknown or deleted task,
    /// [`ScheduleError::NegativeDuration`] for a negative duration and
    /// [`ScheduleError::OutOfRange`] for one over [`MAX_DURATION`].
    pub fn set_duration(&mut self, task: TaskId, duration: Minutes) -> Result<(), ScheduleError> {
        let t = self.live_mut(task)?;
        range::check_duration(RangeInput::Duration, task, duration)?;
        t.duration = duration;
        Ok(())
    }

    /// Tombstone a task. It keeps its id and slot; every dependency touching
    /// it stops applying; its [`Solution`](crate::Solution) slot reads zero.
    /// A task that is unknown or already deleted is refused with
    /// [`ScheduleError::UnknownTask`] and nothing changes. Invalidates the
    /// cached topological order.
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError::UnknownTask`] for an unknown or already deleted task.
    pub fn delete_task(&mut self, task: TaskId) -> Result<(), ScheduleError> {
        self.live_mut(task)?.deleted = true;
        self.graph = None;
        Ok(())
    }

    /// Bring a deleted task back with its fields and its dependencies as they
    /// were. Each link that comes back into force is checked like
    /// [`Schedule::restore_dependency`]: one that would repeat a live link or
    /// close a loop is refused ([`ScheduleError::DuplicateDependency`],
    /// [`ScheduleError::Cycle`]) and nothing changes. A live task is left as
    /// it is; an unknown id is refused with [`ScheduleError::UnknownTask`].
    /// Invalidates the cached topological order when it changes anything.
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError::UnknownTask`] for an unknown id, and
    /// [`ScheduleError::DuplicateDependency`] or [`ScheduleError::Cycle`] if a link that comes back
    /// would repeat a live one or close a loop.
    pub fn restore_task(&mut self, task: TaskId) -> Result<(), ScheduleError> {
        match self.tasks.get(task.0 as usize) {
            None => Err(ScheduleError::UnknownTask(task)),
            Some(t) if t.deleted => self.restore_checked(task),
            Some(_) => Ok(()),
        }
    }
}

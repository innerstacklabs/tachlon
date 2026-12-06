//! The days a task's resources are booked past capacity (#375): one pass over the sums of
//! [`Session::workload`], kept for the `(revision, stamp)` it was made at so a frame and the hover
//! card read it without a pass over the tasks. A drag makes a new solution every frame, so during a
//! drag the frames read what was last kept; at the release the key has moved on and the read is exact.

use super::{By, MAX_RANGE_DAYS, is_over};
use crate::Session;
use engine::{DAY, TaskId};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

/// One day on which a resource of a task is booked past its capacity.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OverDay {
    /// The origin-relative day.
    pub day: i64,
    pub resource: String,
    /// What the resource is booked that day over all its tasks, a percent.
    pub percent: f64,
}

/// What one pass finds, for each task id that has any: its over-booked days, resource by resource in
/// the task's order and then day by day; and the same days of all its resources as sorted runs
/// (`first..end`) that join days side by side, so a frame reads them without a scan or an allocation.
#[derive(Debug, Default)]
pub(crate) struct Found {
    days: HashMap<u32, Vec<OverDay>>,
    runs: HashMap<u32, Vec<Range<i64>>>,
}

type Kept = ((u32, u32), Arc<Found>);

/// The days kept by a [`Session`] with the key they were made at; a new session starts with none.
#[derive(Debug, Default)]
pub(crate) struct Memo(Mutex<Option<Kept>>);

impl Session {
    /// `read` of what was found as of the last change, with the memo held for the call.
    fn with_found<R>(&self, read: impl FnOnce(&Arc<Found>) -> R) -> R {
        let key = (self.revision(), self.stamp());
        let mut kept = (self.over_booked.0.lock()).unwrap_or_else(PoisonError::into_inner);
        match &mut *kept {
            Some((at, found)) if *at == key || self.drag_started() => read(found),
            slot => {
                let found = Arc::new(self.find_over_booked());
                read(&slot.insert((key, found)).1)
            }
        }
    }

    #[cfg(test)]
    pub(super) fn over_booked_found(&self) -> Arc<Found> {
        self.with_found(Arc::clone)
    }

    /// The days on which a resource of `task` is booked past its capacity ([`super::is_over`]) over
    /// all the tasks that book it. A day the task does not work on its own calendar does not count:
    /// it books nothing then. Days past [`MAX_RANGE_DAYS`] are not read.
    pub(crate) fn over_booked_days(&self, task: TaskId) -> Vec<OverDay> {
        self.with_found(|found| found.days.get(&task.0).cloned().unwrap_or_default())
    }

    fn find_over_booked(&self) -> Found {
        let mut found = Found::default();
        let last = |ef: i64| (ef - 1).div_euclid(DAY) + 1;
        let ends = self.solution().dates.iter().map(|d| last(d.ef));
        let horizon = ends.max().unwrap_or(0).clamp(0, MAX_RANGE_DAYS);
        if horizon == 0 || self.resources.iter().all(Vec::is_empty) {
            return found;
        }
        let sums = self.workload(By::Day, 0, horizon);
        for (id, list) in (0_u32..).zip(&self.resources) {
            let id = TaskId(id);
            let booked = list
                .iter()
                .filter(|a| a.units > 0)
                .filter_map(|a| Some((a, sums.get(&a.name)?)));
            let dates = self.solution().get(id);
            let leaf = self.is_live(id) && !self.outline().is_some_and(|o| o.is_summary(id));
            let (first, end) = (dates.es.div_euclid(DAY).max(0), last(dates.ef).min(horizon));
            if !leaf || dates.ef <= dates.es {
                continue;
            }
            let calendar = self.schedule().calendar_of(id);
            let mut days = Vec::new();
            for (a, sum) in booked {
                for day in first..end {
                    let at = usize::try_from(day).ok().and_then(|i| sum.get(i));
                    let percent = at.copied().unwrap_or(0.0);
                    let (from, to) = ((day * DAY).max(dates.es), ((day + 1) * DAY).min(dates.ef));
                    if is_over(percent) && calendar.working_between(from, to) > 0 {
                        let resource = a.name.clone();
                        days.push(OverDay {
                            day,
                            resource,
                            percent,
                        });
                    }
                }
            }
            if !days.is_empty() {
                let mut on: Vec<i64> = days.iter().map(|d| d.day).collect();
                on.sort_unstable();
                on.dedup();
                let mut runs: Vec<Range<i64>> = Vec::new();
                for day in on {
                    match runs.last_mut() {
                        Some(run) if run.end == day => run.end = day + 1,
                        _ => runs.push(day..day + 1),
                    }
                }
                found.runs.insert(id.0, runs);
                found.days.insert(id.0, days);
            }
        }
        found
    }

    /// One card line for each resource over-booked on `task`: `Crew B 150% on Dec 9`, its first
    /// over-booked day and the percent that day, and `Crew B 150% on Dec 9 to Dec 12` over a run of
    /// days, to the end of the first unbroken one. A day off the task's calendar does not break a run.
    pub(crate) fn over_booked_lines(&self, task: TaskId) -> Vec<String> {
        let calendar = self.schedule().calendar_of(task);
        let off = |day: i64| calendar.working_between(day * DAY, (day + 1) * DAY) == 0;
        let text = |day: i64| {
            let date = self.origin.date_of(day * DAY);
            let month = usize::try_from(date.month).unwrap_or(1).saturating_sub(1);
            let name = self.names.months.get(month).map_or("", String::as_str);
            format!("{name} {}", date.day)
        };
        let line = |group: &[OverDay]| {
            let first = &group[0];
            let mut last = first.day;
            for next in &group[1..] {
                if !(last + 1..next.day).all(off) {
                    break;
                }
                last = next.day;
            }
            let to = (last > first.day).then(|| format!(" to {}", text(last)));
            let (resource, percent) = (&first.resource, first.percent);
            let on = format!("{resource} {percent:.0}% on {}", text(first.day));
            on + &to.unwrap_or_default()
        };
        let days = self.over_booked_days(task);
        days.chunk_by(|a, b| a.resource == b.resource)
            .map(line)
            .collect()
    }
}

impl timeline::scene::OverBooked for Session {
    fn over_booked(&self, task: u32, visit: &mut dyn FnMut(Range<i64>)) {
        self.with_found(|found| {
            found
                .runs
                .get(&task)
                .into_iter()
                .flatten()
                .for_each(|r| visit(r.clone()));
        });
    }
}

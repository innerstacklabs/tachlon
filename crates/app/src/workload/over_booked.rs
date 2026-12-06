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

/// Each task id's over-booked days: resource by resource in the task's order, then day by day.
type Found = HashMap<u32, Vec<OverDay>>;

type Kept = ((u32, u32), Arc<Found>);

/// The days kept by a [`Session`] with the key they were made at; a new session starts with none.
#[derive(Debug, Default)]
pub(crate) struct Memo(Mutex<Option<Kept>>);

impl Session {
    pub(super) fn over_booked_found(&self) -> Arc<Found> {
        let key = (self.revision(), self.stamp());
        let mut kept = (self.over_booked.0.lock()).unwrap_or_else(PoisonError::into_inner);
        match &mut *kept {
            Some((at, found)) if *at == key || self.drag_started() => Arc::clone(found),
            slot => {
                let found = Arc::new(self.find_over_booked());
                *slot = Some((key, Arc::clone(&found)));
                found
            }
        }
    }

    /// The days on which a resource of `task` is booked past its capacity ([`super::is_over`]) over
    /// all the tasks that book it. A day the task does not work on its own calendar does not count:
    /// it books nothing then. Days past [`MAX_RANGE_DAYS`] are not read.
    pub(crate) fn over_booked_days(&self, task: TaskId) -> Vec<OverDay> {
        (self.over_booked_found().get(&task.0)).map_or_else(Vec::new, Clone::clone)
    }

    fn find_over_booked(&self) -> Found {
        let mut found = Found::new();
        let last = |ef: i64| (ef - 1).div_euclid(DAY) + 1;
        let ends = self.solution().dates.iter().map(|d| last(d.ef));
        let horizon = ends.max().unwrap_or(0).min(MAX_RANGE_DAYS);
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
                    if is_over(percent) && calendar.working_between(day * DAY, (day + 1) * DAY) > 0
                    {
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
                found.insert(id.0, days);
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
    /// The days of every resource of the task, joined into runs.
    fn over_booked(&self, task: u32) -> Vec<Range<i64>> {
        let found = self.over_booked_found();
        let days = found.get(&task).into_iter().flatten();
        let mut days: Vec<i64> = days.map(|d| d.day).collect();
        days.sort_unstable();
        days.dedup();
        let mut runs: Vec<Range<i64>> = Vec::new();
        for day in days {
            match runs.last_mut() {
                Some(run) if run.end == day => run.end = day + 1,
                _ => runs.push(day..day + 1),
            }
        }
        runs
    }
}

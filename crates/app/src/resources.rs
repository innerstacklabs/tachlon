//! The resources of each task (gs#703). A side table beside [`TaskMeta`](crate::meta::TaskMeta),
//! indexed by task id: no date, float or link depends on it, and only `Edit::SetResources` (and its
//! undo and redo) changes it. A task added after the open has none.

use crate::{Session, json::quote};
use engine::TaskId;

/// A resource on a task: its name and its units, a whole percent from 1 to 1000 (gantt#1875).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assigned {
    pub name: String,
    pub units: u16,
}

/// A list as a host and a document read it: `[{"name":"Crew A","units":50}]`.
pub(crate) fn resources_json(list: &[Assigned]) -> String {
    let entry = |a: &Assigned| format!(r#"{{"name":{},"units":{}}}"#, quote(&a.name), a.units);
    format!("[{}]", list.iter().map(entry).collect::<Vec<_>>().join(","))
}

/// The units of a resource that states none: an MS Project assignment with no `Units`, and a name
/// given as text alone.
pub const FULL_UNITS: u16 = 100;

/// `names` as resources at [`FULL_UNITS`].
pub(crate) fn full_units(names: Vec<String>) -> Vec<Assigned> {
    (names.into_iter())
        .map(|name| Assigned {
            name,
            units: FULL_UNITS,
        })
        .collect()
}

pub(crate) const MAX_ENTRIES: usize = 64;
pub(crate) const MAX_NAME: usize = 100;
pub(crate) const MAX_UNITS: u16 = 1000;

/// One note for each way [`fit_resources`] changes a list, in the order it counts them.
const FIT_NOTES: [&str; 5] = [
    "empty resource names dropped",
    "resource names cut to 100 characters",
    "resource units clamped to 1 to 1000",
    "repeated resource names merged, units added",
    "resource entries past 64 on a task dropped",
];

/// The one place a loaded list is set, for the MS Project and the P6 reader (decision 0017, rule 11):
/// each task's list is made to fit what the document reader accepts, so a saved import always opens.
/// The merge of a repeated name follows the cut, since names that share their first 100 characters
/// become a repeat. The notes count each change, and are none when nothing changed.
pub(crate) fn fit_resources(lists: Vec<Vec<Assigned>>) -> (Vec<Vec<Assigned>>, Vec<String>) {
    let mut n = [0usize; 5];
    let fitted = (lists.into_iter())
        .map(|list| {
            let mut kept: Vec<Assigned> = Vec::new();
            for mut e in list {
                if e.name.is_empty() {
                    n[0] += 1;
                    continue;
                }
                if let Some((end, _)) = e.name.char_indices().nth(MAX_NAME) {
                    e.name.truncate(end);
                    n[1] += 1;
                }
                n[2] += usize::from(!(1..=MAX_UNITS).contains(&e.units));
                e.units = e.units.clamp(1, MAX_UNITS);
                if let Some(same) = kept.iter_mut().find(|k| k.name == e.name) {
                    same.units = (same.units + e.units).min(MAX_UNITS);
                    n[3] += 1;
                } else {
                    kept.push(e);
                }
            }
            n[4] += kept.len().saturating_sub(MAX_ENTRIES);
            kept.truncate(MAX_ENTRIES);
            kept
        })
        .collect();
    let notes = (n.iter().zip(FIT_NOTES))
        .filter(|(count, _)| **count > 0)
        .map(|(count, note)| format!("{count} {note}."))
        .collect();
    (fitted, notes)
}

impl Session {
    /// Keep the resources of each task, as `Loaded::resources`.
    pub fn with_assignments(mut self, resources: Vec<Vec<Assigned>>) -> Session {
        self.resources = resources;
        self
    }

    /// Keep the resource names of each task, each at [`FULL_UNITS`].
    pub fn with_resources(self, names: Vec<Vec<String>>) -> Session {
        self.with_assignments(names.into_iter().map(full_units).collect())
    }

    /// `task`'s resources, in their order; empty when it has none or is new.
    pub fn resources(&self, task: TaskId) -> &[Assigned] {
        self.resources
            .get(task.0 as usize)
            .map_or(&[], Vec::as_slice)
    }

    /// `task`'s resource names joined with `, ` (the Resources column's text); empty when it has none or is absent.
    pub fn task_resources_text(&self, task: u32) -> String {
        let names = self.resources(TaskId(task)).iter().map(|a| a.name.as_str());
        names
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Whether any live task has a resource name; a deleted task's resources do not keep the column.
    pub fn has_resources(&self) -> bool {
        (self.resources.iter().enumerate()).any(|(slot, list)| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a slot index of the task list, which Schedule::add_task already casts to a u32 id"
            )]
            let live = self.is_live(TaskId(slot as u32));
            live && list.iter().any(|a| !a.name.is_empty())
        })
    }
}

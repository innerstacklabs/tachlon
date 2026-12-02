//! Typing a task's resources (tl#329, decision 0017, rule 11): the whole list is one undo step that
//! moves no date and runs no solve, and a filter on a name the edit removed goes off.

use super::{Edit, EditError};
use crate::resources::{Assigned, FULL_UNITS, MAX_ENTRIES, MAX_NAME, MAX_UNITS};
use crate::{RowFilter, Session};
use engine::{ScheduleError, TaskId};

impl Session {
    /// Set a task's resources from `Crew A, Crew B [50%]` as one undo step; empty text clears them,
    /// and the list the task holds makes no edit.
    ///
    /// # Errors
    /// An [`EditError`] for an unknown task, a summary, or text the form or its limits refuse.
    pub fn set_resources_text(&mut self, task: TaskId, text: &str) -> Result<(), EditError> {
        let resources = parse_resources(text)?;
        self.edit(Edit::SetResources { task, resources })
    }

    /// The edit [`Session::set_resources_text`] would run for `text`, `None` for the list the task holds.
    pub(crate) fn plan_resources_text(
        &self,
        task: TaskId,
        text: &str,
    ) -> Result<Option<Edit>, EditError> {
        let resources = parse_resources(text)?;
        fits(&resources)?;
        let edit = Edit::SetResources { task, resources };
        Ok((!self.is_unchanged_resources(&edit)).then_some(edit))
    }

    /// `task`'s resources as [`Session::set_resources_text`] reads them: each name, then
    /// `[units%]` unless 100, joined with `, `; a name with `,` `[` `]` or `"`, or with space at an
    /// end, is in double quotes, each `"` doubled.
    pub fn typed_resources(&self, task: TaskId) -> String {
        let entry = |a: &Assigned| {
            let quote = a.name.contains([',', '[', ']', '"']) || a.name != a.name.trim();
            let name = if quote {
                format!("\"{}\"", a.name.replace('"', "\"\""))
            } else {
                a.name.clone()
            };
            match a.units {
                FULL_UNITS => name,
                units => format!("{name} [{units}%]"),
            }
        };
        (self.resources(task).iter().map(entry).collect::<Vec<_>>()).join(", ")
    }

    /// Whether `edit` sets the list a live task that is no summary holds: no edit, so no undo step.
    pub(crate) fn is_unchanged_resources(&self, edit: &Edit) -> bool {
        let Edit::SetResources { task, resources } = edit else {
            return false;
        };
        let summary = self.outline.as_ref().is_some_and(|o| o.is_summary(*task));
        self.is_live(*task) && !summary && self.resources(*task) == resources.as_slice()
    }

    pub(crate) fn run_set_resources(
        &mut self,
        task: TaskId,
        resources: Vec<Assigned>,
    ) -> Result<(Edit, f64), EditError> {
        if self.busy() {
            return Err(EditError::Busy);
        }
        if !self.is_live(task) {
            return Err(ScheduleError::UnknownTask(task).into());
        }
        if self.outline.as_ref().is_some_and(|o| o.is_summary(task)) {
            let name = self.meta[task.0 as usize].name.clone();
            return Err(EditError::ResourcesOnSummary { name });
        }
        fits(&resources)?;
        let slot = task.0 as usize;
        if self.resources.len() <= slot {
            self.resources.resize_with(slot + 1, Vec::new);
        }
        let old = std::mem::replace(&mut self.resources[slot], resources);
        self.follow_resources();
        self.changed();
        let inverse = Edit::SetResources {
            task,
            resources: old,
        };
        Ok((inverse, 0.0))
    }

    /// Redraw the rows after a task's resources changed: a filter on a name no task holds any more goes off.
    pub(crate) fn follow_resources(&mut self) {
        let gone = matches!(&self.row_filter, RowFilter::Resource(held)
            if !self.resource_names().iter().any(|name| name == &**held));
        if gone {
            self.row_filter = RowFilter::Off;
            self.apply_rows();
        } else {
            self.follow_filter();
        }
    }
}

/// The limits of decision 0017: at most 64 entries, each a name of 1 to 100 characters that no
/// other entry has, with units from 1 to 1000.
fn fits(list: &[Assigned]) -> Result<(), EditError> {
    let valid = |i: usize, a: &Assigned| {
        (1..=MAX_NAME).contains(&a.name.chars().count())
            && (1..=MAX_UNITS).contains(&a.units)
            && list[..i].iter().all(|b| b.name != a.name)
    };
    let ok = list.len() <= MAX_ENTRIES && list.iter().enumerate().all(|(i, a)| valid(i, a));
    ok.then_some(()).ok_or(EditError::BadResources)
}

/// The list in `text`: each entry a name, bare or in double quotes (`""` is a `"`), and optional
/// units, `[50]` or `[50%]`.
fn parse_resources(text: &str) -> Result<Vec<Assigned>, EditError> {
    let (mut rest, mut list) = (text.trim(), Vec::new());
    while !rest.is_empty() {
        let (entry, after) = parse_entry(rest).ok_or(EditError::BadResources)?;
        list.push(entry);
        match after.strip_prefix(',') {
            Some(next) if next.trim().is_empty() => return Err(EditError::BadResources),
            Some(next) => rest = next,
            None if after.is_empty() => break,
            None => return Err(EditError::BadResources),
        }
    }
    Ok(list)
}

/// One entry from the start of `s` and what follows it: empty, or a `,` first. `None` for an empty
/// name, an unclosed quote, a `"` or `]` in a bare name, or units that are not digits.
fn parse_entry(s: &str) -> Option<(Assigned, &str)> {
    let s = s.trim_start();
    let (name, tail) = if let Some(quoted) = s.strip_prefix('"') {
        quoted_name(quoted)?
    } else {
        let (name, tail) = s.split_at(s.find([',', '[']).unwrap_or(s.len()));
        (!name.contains(['"', ']'])).then_some((name.trim().to_string(), tail))?
    };
    let tail = tail.trim_start();
    let (units, after) = match tail.strip_prefix('[') {
        Some(inside) => {
            let (number, after) = inside.split_once(']')?;
            let number = number.trim();
            let digits = number.strip_suffix('%').unwrap_or(number).trim_end();
            let units = (digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok());
            (units??, after.trim())
        }
        None => (FULL_UNITS, tail.trim()),
    };
    (!name.is_empty()).then_some((Assigned { name, units }, after))
}

/// The name in double quotes, `s` after the opening quote, and the text after the closing one.
fn quoted_name(s: &str) -> Option<(String, &str)> {
    let (mut name, mut rest) = (String::new(), s);
    loop {
        let at = rest.find('"')?;
        name.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match rest.strip_prefix('"') {
            Some(after) => {
                name.push('"');
                rest = after;
            }
            None => return Some((name, rest)),
        }
    }
}

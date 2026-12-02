//! The resource assignments of an MS Project file: the names and units kept on each task, and the
//! one note for them.

use std::collections::HashMap;

use crate::dom::Node;
use crate::fields::{invalid, optional_i64};
use crate::{ImportError, ImportedTask};

/// The units of an `Assignment` as a whole percent: its `Units` (`0.5` is 50), rounded and below 0
/// read as 0; 100 when it writes none.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded and clamped to 0..=u32::MAX first"
)]
pub(crate) fn units(assignment: &Node) -> Result<u32, ImportError> {
    let text = (assignment.child_text("Units")).filter(|text| !text.is_empty());
    let Some(text) = text else { return Ok(100) };
    match text.parse::<f64>() {
        Ok(fraction) if fraction.is_finite() => {
            Ok((fraction * 100.0).round().clamp(0.0, f64::from(u32::MAX)) as u32)
        }
        _ => Err(invalid("Units", text)),
    }
}

/// Set `resource_names` on each task in `assigned` (its `TaskUID`, and the `ResourceUID` and units of
/// each of its assignments): the `Name` of the `Resource` with that `UID` in `root`'s `Resources`.
/// A resource with no name, no readable `UID` or none listed adds none.
pub(crate) fn name_tasks(
    tasks: &mut [ImportedTask],
    assigned: &HashMap<u32, Vec<(i64, u32)>>,
    root: &Node,
) {
    if assigned.is_empty() {
        return;
    }
    let mut names: HashMap<i64, &str> = HashMap::new();
    for resource in root
        .child("Resources")
        .into_iter()
        .flat_map(|resources| resources.children_named("Resource"))
    {
        let uid = optional_i64(resource, "UID").ok().flatten();
        let name = resource.child_text("Name").filter(|name| !name.is_empty());
        if let (Some(uid), Some(name)) = (uid, name) {
            names.entry(uid).or_insert(name);
        }
    }
    for task in tasks {
        if let Some(uids) = assigned.get(&task.uid) {
            task.resource_names = uids
                .iter()
                .filter_map(|(uid, units)| Some(((*names.get(uid)?).to_owned(), *units)))
                .collect();
        }
    }
}

/// Whether `line` is [`note`] for some count: the writer keeps what it says was read, so it does not
/// list it as left out.
pub(crate) fn is_note(line: &str) -> bool {
    (line
        .split_once(' ')
        .and_then(|(count, _)| count.parse().ok()))
    .is_some_and(|n| line == note(n))
}

/// The note for the `tasks` tasks that have a resource assignment, however many there are.
pub(crate) fn note(tasks: usize) -> String {
    let (noun, verb) = if tasks == 1 {
        ("task", "has")
    } else {
        ("tasks", "have")
    };
    format!(
        "{tasks} {noun} {verb} resource assignments; only the resource names and units were read, and no dates are affected."
    )
}

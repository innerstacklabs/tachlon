//! The `Resources` and `Assignments` elements: one `Resource` for each distinct name, and one
//! `Assignment` for each name on a task, with its units.

use std::collections::HashMap;

use super::Plan;
use super::xml::{Xml, clean};

/// The most units one assignment holds, a whole percent (decision 0017, rule 11).
const MAX_UNITS: u32 = 1000;

/// The units the reader takes as a whole percent: `50` is `0.5`.
fn units_text(percent: u32) -> String {
    (f64::from(percent) / 100.0).to_string()
}

/// Write the resources of the live tasks, after `Tasks`; nothing when no task has one.
pub(super) fn write(xml: &mut Xml, plan: &Plan<'_>, left_out: &mut Vec<String>) {
    let mut names: Vec<String> = Vec::new();
    let mut uids: HashMap<String, usize> = HashMap::new();
    let mut assignments: Vec<(u32, usize, u32)> = Vec::new();
    let mut cleaned = 0;
    for &index in &plan.live {
        let (Some(task), Some(&task_uid)) = (plan.imported.tasks.get(index), plan.uids.get(index))
        else {
            continue;
        };
        let first = assignments.len();
        for (name, units) in &task.resource_names {
            let (name, changed) = clean(name);
            cleaned += usize::from(changed);
            if name.is_empty() {
                continue;
            }
            let next = names.len() + 1;
            let uid = *uids.entry(name.clone()).or_insert_with(|| {
                names.push(name);
                next
            });
            match assignments[first..].iter_mut().find(|a| a.1 == uid) {
                Some(same) => same.2 = (same.2 + units).min(MAX_UNITS),
                None => assignments.push((task_uid, uid, *units)),
            }
        }
    }
    if cleaned > 0 {
        left_out.push(format!(
            "characters XML cannot hold were removed from {cleaned} resource name(s)"
        ));
    }
    if names.is_empty() {
        return;
    }
    xml.open("Resources");
    for (at, name) in names.iter().enumerate() {
        xml.open("Resource");
        xml.leaf("UID", &(at + 1).to_string());
        xml.leaf("Name", name);
        xml.close("Resource");
    }
    xml.close("Resources");
    xml.open("Assignments");
    for (at, (task, resource, units)) in assignments.iter().enumerate() {
        xml.open("Assignment");
        xml.leaf("UID", &(at + 1).to_string());
        xml.leaf("TaskUID", &task.to_string());
        xml.leaf("ResourceUID", &resource.to_string());
        xml.leaf("Units", &units_text(*units));
        xml.close("Assignment");
    }
    xml.close("Assignments");
}

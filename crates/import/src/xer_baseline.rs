//! The baseline of an XER project: another project of the same file, named by the project's
//! `sum_base_proj_id`. Its activities match the project's by activity ID (`task_code`).

use std::collections::{HashMap, HashSet};

use xer::{Data, ProjectRow};

use crate::Instant;
use crate::xer_import::instant_from_origin;

/// The baseline start and finish of each activity of a project's baseline project, by activity ID.
pub(crate) type Baseline<'a> = HashMap<&'a str, (Option<Instant>, Option<Instant>)>;

/// The project `project` names as its baseline, when the file holds it and it is another project.
pub(crate) fn baseline_of(project: &ProjectRow, data: &Data) -> Option<u32> {
    project.sum_base_proj_id.filter(|&id| {
        id != project.proj_id && data.project_rows.iter().any(|row| row.proj_id == id)
    })
}

/// Every project that another project names as its baseline.
pub(crate) fn baseline_ids(data: &Data) -> HashSet<u32> {
    data.project_rows
        .iter()
        .filter_map(|project| baseline_of(project, data))
        .collect()
}

/// The baseline dates of `project`'s activities: the baseline activity's actual dates where it
/// has them, else its planned dates, as P6's "BL Project Start" and "BL Project Finish" show.
/// Empty when the project has no baseline project in the file.
pub(crate) fn read<'a>(data: &'a Data, project: &ProjectRow, origin_day: i64) -> Baseline<'a> {
    let mut dates = Baseline::new();
    let Some(baseline) = baseline_of(project, data) else {
        return dates;
    };
    let instant = |minutes: Option<i64>| minutes.and_then(|m| instant_from_origin(m, origin_day));
    for task in data
        .task_rows
        .iter()
        .filter(|task| task.proj_id == baseline)
    {
        if let Some(code) = task.task_code.as_deref() {
            dates.entry(code).or_insert((
                instant(task.act_start_date.or(task.target_start_date)),
                instant(task.act_end_date.or(task.target_end_date)),
            ));
        }
    }
    dates
}

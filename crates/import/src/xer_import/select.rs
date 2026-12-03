use std::collections::HashSet;

use xer::ProjectRow;

use super::ProjectSelection;
use crate::notes::{Notes, Section};
use crate::xer_baseline::{baseline_ids, baseline_of};
use crate::{ImportError, XerProject};

pub(super) fn select_projects<'a>(
    data: &'a xer::Data,
    selection: &ProjectSelection,
    notes: &mut Notes,
) -> Result<Vec<&'a ProjectRow>, ImportError> {
    let summaries = data.projects();
    // `export_flag = N` filtering is unverified on a real P6 export (ruling 3, gs#116 corpus).
    let exported: Vec<_> = summaries
        .iter()
        .filter(|project| project.exported)
        .collect();
    let marked: HashSet<u32> = if exported.is_empty() {
        notes.add(
            Section::Project,
            "No project in the file is marked for export, so every project was read; no dates are affected",
            None,
        );
        summaries.iter().map(|project| project.proj_id).collect()
    } else {
        exported.iter().map(|project| project.proj_id).collect()
    };
    // A project that another project names in `sum_base_proj_id` is that project's baseline, not a
    // candidate, whatever its `export_flag`; if that leaves none, every marked project is one.
    let baselines = baseline_ids(data);
    let not_baselines: HashSet<u32> = marked.difference(&baselines).copied().collect();
    let candidate_ids = if not_baselines.is_empty() {
        marked
    } else {
        not_baselines
    };

    let requested: HashSet<u32> = match selection {
        ProjectSelection::Unspecified if candidate_ids.len() > 1 => {
            let projects = summaries
                .iter()
                .filter(|project| candidate_ids.contains(&project.proj_id))
                .map(|project| XerProject {
                    proj_id: project.proj_id,
                    short_name: project.proj_short_name.clone(),
                    activities: project.activity_count,
                })
                .collect();
            return Err(ImportError::ProjectChoice { projects });
        }
        ProjectSelection::Unspecified | ProjectSelection::All => candidate_ids.clone(),
        ProjectSelection::Only(ids) => {
            let all: HashSet<u32> = data.project_rows.iter().map(|row| row.proj_id).collect();
            for &proj_id in ids {
                if !all.contains(&proj_id) {
                    return Err(ImportError::UnknownProject { proj_id });
                }
            }
            ids.iter().copied().collect()
        }
    };

    let selected: Vec<_> = data
        .project_rows
        .iter()
        .filter(|project| requested.contains(&project.proj_id))
        .collect();
    let read_as_baseline: HashSet<u32> = selected
        .iter()
        .filter_map(|project| baseline_of(project, data))
        .collect();
    for project in &data.project_rows {
        if !requested.contains(&project.proj_id) {
            let id = project.proj_id.to_string();
            if read_as_baseline.contains(&project.proj_id) {
                notes.add(Section::Project, "The project is the baseline of a project that was read: it was read only for that project's baseline dates, matched by activity ID, and not as a project of its own", Some(&id));
            } else {
                notes.add(Section::Project, "Projects that were not chosen, or are not marked for export, were not read; the dates of the projects that were read are not affected", Some(&id));
            }
        }
    }
    Ok(selected)
}

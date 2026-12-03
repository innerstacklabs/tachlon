//! to#333: an XER file's baseline project gives each activity of the project its baseline dates:
//! the baseline activity's actual dates where it has them, else its planned dates. The file is
//! `xer::synth::write_with_baseline`, never a real customer file.

use import::{Imported, ImportedTask, ProjectSelection, parse_xer};
use xer::synth::{Spec, write, write_with_baseline};

/// The synthetic writer's date `offset` (28-day months from 2024-01-01) at `hour`, in minutes from
/// the schedule origin, which is Monday 2024-01-01 00:00 (the first project starts that day).
fn at(offset: i64, hour: i64) -> i64 {
    const MONTH_START: [i64; 4] = [0, 31, 60, 91];
    let (month, day) = (offset / 28, offset % 28);
    (MONTH_START[usize::try_from(month).expect("small")] + day) * 1_440 + hour * 60
}

fn open(bytes: &[u8]) -> Imported {
    parse_xer(bytes, &ProjectSelection::Unspecified).expect("the file opens")
}

fn activity<'a>(imported: &'a Imported, code: &str) -> &'a ImportedTask {
    imported
        .tasks
        .iter()
        .find(|task| task.code.as_deref() == Some(code))
        .expect("the activity is in the file")
}

fn baseline(imported: &Imported, code: &str) -> (Option<i64>, Option<i64>) {
    let task = activity(imported, code);
    (task.baseline_start, task.baseline_finish)
}

#[test]
fn a_baseline_activity_gives_its_actual_dates_where_it_has_them_else_its_planned_dates() {
    let imported = open(&write_with_baseline(&Spec::with_activities(3, 12)));
    // The baseline project is 28 days after the project. A1-1 is complete: actual start and finish.
    assert_eq!(
        baseline(&imported, "A1-1"),
        (Some(at(28, 8)), Some(at(29, 17)))
    );
    // A1-2 has not started: planned start and finish.
    assert_eq!(
        baseline(&imported, "A1-2"),
        (Some(at(31, 8)), Some(at(32, 17)))
    );
    // A1-6 is in progress: actual start, planned finish.
    assert_eq!(
        baseline(&imported, "A1-6"),
        (Some(at(33, 8)), Some(at(36, 17)))
    );
}

#[test]
fn an_activity_with_no_baseline_row_has_no_baseline_dates() {
    let bytes = write_with_baseline(&Spec::with_activities(3, 12));
    let text = String::from_utf8(bytes).expect("the writer gives UTF-8");
    // The first row with the code is the project's, the second the baseline's.
    let imported = open(text.replacen("\tA1-3\t", "\tOTHER-3\t", 1).as_bytes());
    assert_eq!(baseline(&imported, "OTHER-3"), (None, None));
    assert_eq!(
        baseline(&imported, "A1-4"),
        (Some(at(33, 8)), Some(at(34, 17)))
    );
}

#[test]
fn a_baseline_project_is_not_offered_as_a_choice_and_the_file_says_it_was_read_as_one() {
    let bytes = write_with_baseline(&Spec::with_activities(3, 12));
    let imported = open(&bytes);
    let alone = open(&write(&Spec::with_activities(3, 12)));
    assert_eq!(imported.tasks.len(), alone.tasks.len());
    assert!(
        imported
            .unsupported
            .iter()
            .any(|line| line.contains("baseline of a project that was read")),
        "{:?}",
        imported.unsupported
    );
}

#[test]
fn a_file_with_no_baseline_project_gives_no_baseline_dates() {
    let imported = open(&write(&Spec::with_activities(3, 12)));
    assert!(
        imported
            .tasks
            .iter()
            .all(|task| { task.baseline_start.is_none() && task.baseline_finish.is_none() })
    );
}

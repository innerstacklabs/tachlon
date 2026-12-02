//! The MS Project writer keeps each task's resource names and units, and does not list the
//! reader's note about them as left out (tl#329).

use import::{Imported, export_mspdi, parse_mspdi};

const FILE: &str = "<Project><StartDate>2026-01-07T08:00:00</StartDate><Tasks>\
<Task><UID>1</UID><Name>A</Name><Duration>PT8H0M0S</Duration></Task>\
<Task><UID>2</UID><Name>B</Name><Duration>PT8H0M0S</Duration></Task></Tasks>\
<Resources><Resource><UID>1</UID><Name>Crew A</Name></Resource>\
<Resource><UID>2</UID><Name>Smith &amp; Sons</Name></Resource></Resources>\
<Assignments><Assignment><TaskUID>1</TaskUID><ResourceUID>1</ResourceUID><Units>0.5</Units></Assignment>\
<Assignment><TaskUID>1</TaskUID><ResourceUID>2</ResourceUID><Units>0.07</Units></Assignment>\
<Assignment><TaskUID>2</TaskUID><ResourceUID>1</ResourceUID><Units>10</Units></Assignment></Assignments></Project>";

fn held(imported: &Imported) -> Vec<Vec<(String, u32)>> {
    (imported.tasks.iter())
        .map(|task| task.resource_names.clone())
        .collect()
}

#[test]
fn a_written_file_keeps_each_tasks_resource_names_and_units() {
    let read = parse_mspdi(FILE).expect("reads");
    let text = String::from_utf8(export_mspdi(&read).expect("writes").bytes).expect("UTF-8");
    assert_eq!(text.matches("<Resource>").count(), 2, "one for each name");
    let back = parse_mspdi(&text).expect("reads back");
    assert_eq!(held(&back), held(&read));
    let first = [("Crew A".to_owned(), 50), ("Smith & Sons".to_owned(), 7)];
    assert_eq!(held(&back)[0], first);
}

#[test]
fn the_readers_note_about_the_assignments_is_not_listed_as_left_out() {
    let mut read = parse_mspdi(FILE).expect("reads");
    assert!((read.unsupported.iter()).any(|n| n.starts_with("2 tasks have resource assignments")));
    read.unsupported.push("another note".into());
    let left_out = export_mspdi(&read).expect("writes").left_out;
    assert!(left_out.iter().all(|line| !line.contains("resource")));
    assert!(left_out.iter().any(|line| line.ends_with("another note")));
}

#[test]
fn two_names_that_clean_to_one_are_one_assignment_with_the_units_added_and_clamped() {
    let mut read = parse_mspdi(FILE).expect("reads");
    read.tasks[0].resource_names = vec![
        ("Crew\u{1}".to_owned(), 40),
        ("Crew\u{2}".to_owned(), 30),
        ("Big\u{1}".to_owned(), 700),
        ("Big\u{2}".to_owned(), 700),
    ];
    let text = String::from_utf8(export_mspdi(&read).expect("writes").bytes).expect("UTF-8");
    let back = parse_mspdi(&text).expect("reads back");
    assert_eq!(
        held(&back)[0],
        [("Crew".to_owned(), 70), ("Big".to_owned(), 1000)]
    );
}

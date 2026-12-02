//! The MS Project reader keeps the names of the resources assigned to each task, in the order the
//! file lists the assignments.

use import::{Imported, parse_mspdi};

const RESOURCES: &str = "<Resources><Resource><UID>0</UID><Name></Name></Resource>\
<Resource><UID>1</UID><Name>Ana</Name></Resource><Resource><UID>2</UID><Name>Crew B</Name></Resource>\
<Resource><UID>3</UID></Resource></Resources>";

const ASSIGNMENTS: &str = "<Assignments>\
<Assignment><TaskUID>1</TaskUID><ResourceUID>2</ResourceUID></Assignment>\
<Assignment><TaskUID>1</TaskUID><ResourceUID>1</ResourceUID></Assignment>\
<Assignment><TaskUID>1</TaskUID><ResourceUID>2</ResourceUID></Assignment>\
<Assignment><TaskUID>2</TaskUID><ResourceUID>3</ResourceUID></Assignment>\
<Assignment><TaskUID>2</TaskUID><ResourceUID>9</ResourceUID></Assignment>\
<Assignment><TaskUID>3</TaskUID><ResourceUID>-65535</ResourceUID></Assignment></Assignments>";

fn project(resources_first: bool) -> String {
    let task = |uid: u32| {
        format!("<Task><UID>{uid}</UID><Name>T{uid}</Name><Duration>PT8H0M0S</Duration></Task>")
    };
    let tail = if resources_first {
        format!("{RESOURCES}{ASSIGNMENTS}")
    } else {
        format!("{ASSIGNMENTS}{RESOURCES}")
    };
    format!(
        "<Project><StartDate>2026-01-07T08:00:00</StartDate><Tasks>{}{}{}</Tasks>{tail}</Project>",
        task(1),
        task(2),
        task(3)
    )
}

fn names(imported: &Imported) -> Vec<Vec<&str>> {
    imported
        .tasks
        .iter()
        .map(|task| {
            task.resource_names
                .iter()
                .map(|(n, _)| n.as_str())
                .collect()
        })
        .collect()
}

/// The units of the one assignment of a task, whose `Assignment` holds `units` after its `ResourceUID`.
fn units_of(units: &str) -> Result<u32, import::ImportError> {
    let xml = format!(
        "<Project><Tasks><Task><UID>1</UID></Task></Tasks><Resources><Resource><UID>1</UID><Name>R</Name></Resource></Resources><Assignments><Assignment><TaskUID>1</TaskUID><ResourceUID>1</ResourceUID>{units}</Assignment></Assignments></Project>"
    );
    Ok(parse_mspdi(&xml)?.tasks[0].resource_names[0].1)
}

#[test]
fn a_task_keeps_the_names_of_its_resources_in_assignment_order() {
    for resources_first in [true, false] {
        let imported = parse_mspdi(&project(resources_first)).expect("imports");
        // Task 2's resources have no name or are not listed, and task 3's is unassigned.
        assert_eq!(
            names(&imported),
            [vec!["Crew B", "Ana"], vec![], vec![]],
            "resources first: {resources_first}"
        );
    }
}

#[test]
fn an_assignment_keeps_its_units_as_a_whole_percent_and_100_when_it_writes_none() {
    let cases = [
        ("<Units>0.5</Units>", 50),
        ("", 100),
        ("<Units> 2.5 </Units>", 250),
    ];
    let more = [("<Units>0.074</Units>", 7), ("<Units>12.5</Units>", 1250)];
    let edge = [("<Units>-1</Units>", 0), ("<Units></Units>", 100)];
    for (text, want) in cases.into_iter().chain(more).chain(edge) {
        assert_eq!(units_of(text), Ok(want), "{text}");
    }
}

#[test]
fn units_that_are_not_a_number_are_invalid() {
    for bad in ["half", "NaN", "inf"] {
        let (element, value) = ("Units".to_owned(), bad.to_owned());
        let error = import::ImportError::Invalid { element, value };
        assert_eq!(units_of(&format!("<Units>{bad}</Units>")), Err(error));
    }
}

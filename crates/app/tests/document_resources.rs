//! A saved schedule keeps its resources (tl#329): the document writes and reads them, refuses a
//! list over a limit, and opens a saved import.

use super::document_round_trip::{refusal, session_of};
use app::document::{Extras, read, write};
use app::{Loaded, load_bytes};
use import::ProjectSelection;

/// An MS Project file of one task, with the `Resources` and `Assignments` given.
fn open(resources: &str, assignments: &str) -> Loaded {
    let file = format!(
        "<Project><StartDate>2026-01-07T08:00:00</StartDate><Tasks><Task><UID>1</UID><Name>T</Name><Duration>PT8H0M0S</Duration></Task></Tasks><Resources>{resources}</Resources><Assignments>{assignments}</Assignments></Project>"
    );
    load_bytes(file.as_bytes(), &ProjectSelection::Unspecified, &|| 0.0).expect("loads")
}

fn saved(loaded: Loaded) -> String {
    let resources = loaded.resources.clone();
    let extras = Extras {
        name: "r",
        notes: &[],
        source: None,
    };
    write(&session_of(loaded).with_assignments(resources), &extras)
}

#[test]
fn an_import_over_the_limits_is_saved_and_opens_with_its_names_and_units() {
    let name = |i: usize| match i {
        0..65 => format!("Crew {i}"),
        65 => "Crew 0".into(),
        _ => format!("{}{i}", "y".repeat(100)),
    };
    let resource = |i| {
        format!(
            "<Resource><UID>{i}</UID><Name>{}</Name></Resource>",
            name(i)
        )
    };
    let assign =
        |r| format!("<Assignment><TaskUID>1</TaskUID><ResourceUID>{r}</ResourceUID></Assignment>");
    // Three names that share their first 100 characters, then Crew 0 to Crew 64 and Crew 0 again.
    let resources: String = (0..69).map(resource).collect();
    let loaded = open(
        &resources,
        &(66..69).chain(0..66).map(assign).collect::<String>(),
    );
    let list = &loaded.resources[0];
    let head: Vec<_> = list
        .iter()
        .take(2)
        .map(|a| (a.name.len(), a.units))
        .collect();
    assert_eq!((list.len(), head), (64, vec![(100, 300), (6, 200)]));
    let notes = loaded.unsupported.join(" ");
    for note in [
        "3 repeated resource names merged",
        "3 resource names cut",
        "2 resource entries past",
    ] {
        assert!(notes.contains(note), "{note}");
    }
    let expected = loaded.resources.clone();
    assert_eq!(
        read(saved(loaded), &|| 0.0)
            .expect("opens")
            .loaded
            .resources,
        expected
    );
}

#[test]
fn a_bare_name_reads_and_a_list_over_a_limit_is_refused() {
    let text = saved(open("", ""));
    let with = |list: &str| {
        text.replacen(
            r#""progress":0}"#,
            &format!(r#""progress":0,"resources":{list}}}"#),
            1,
        )
    };
    let read_list = read(with(r#"["Ana",{"name":"Bo","units":50}]"#), &|| 0.0).expect("reads");
    let got: Vec<_> = read_list.loaded.resources[0]
        .iter()
        .map(|a| (&*a.name, a.units))
        .collect();
    assert_eq!(got, [("Ana", 100), ("Bo", 50)]);
    let long = format!(r#"["{}"]"#, "x".repeat(101));
    let many = format!(
        "[{}]",
        (0..65)
            .map(|i| format!("\"n{i}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    for (list, at) in [
        (r#"[{"name":""}]"#, "[0].name"),
        (&long, "[0].name"),
        (r#"[{"name":"A","units":1001}]"#, "[0].units"),
        (r#"["A","B","A"]"#, "[2].name"),
        (&many, "[64]"),
    ] {
        assert!(
            refusal(&with(list))
                .to_string()
                .contains(&format!("tasks[0].resources{at}"))
        );
    }
}

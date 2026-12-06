#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use super::document_round_trip::{refusal, session_of};
use crate::reparent::build;
use app::{
    Session,
    document::{Extras, read, write},
    export::{export_mspdi, export_xer, xer_left_out},
    host::KeyTarget,
};
use engine::TaskId;
use timeline::icons::Icon;

const EXTRAS: Extras<'_> = Extras {
    name: "icons",
    notes: &[],
    source: None,
};

fn with_icons(names: &[&str]) -> Session {
    let mut session = build(&vec![("A", None, 1); names.len().max(1)], &[]);
    for (n, name) in names
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
    {
        let key = format!("t{n}");
        session
            .assign_key(KeyTarget::Task(TaskId(n as u32)), &key)
            .unwrap();
        session
            .update_tasks(&format!(r#"[{{"key":"{key}","icon":"{name}"}}]"#))
            .unwrap();
    }
    session
}

#[test]
fn save_then_open_keeps_each_icon_and_a_task_with_none_stays_none() {
    assert!(!write(&with_icons(&[]), &EXTRAS).contains(r#""icon""#));
    let text = write(
        &with_icons(&["flag", "star", "warning", "check", "dot", ""]),
        &EXTRAS,
    );
    let back = session_of(read(&text, &|| 0.0).unwrap().loaded);
    let icons: Vec<_> = back.meta().iter().map(|meta| meta.icon).collect();
    assert_eq!(icons, [Icon::ALL.map(Some).to_vec(), vec![None]].concat());
}

#[test]
fn a_name_outside_the_five_a_number_and_null_are_refused_by_name() {
    let text = write(&with_icons(&["star"]), &EXTRAS);
    for bad in [r#""unknown""#, "42", "null"] {
        let invalid = text.replacen(r#""icon":"star""#, &format!(r#""icon":{bad}"#), 1);
        let error = refusal(&invalid).to_string();
        assert!(error.contains("icon: expected \"flag\""), "{error}");
        assert!(error.contains(&format!("found {bad}")), "{error}");
    }
}

#[test]
fn both_exports_and_the_window_list_the_icons_once() {
    for (names, line) in [
        (&[][..], None),
        (&["star"][..], Some("the icons on 1 task are not written")),
        (
            &["star", "flag"][..],
            Some("the icons on 2 tasks are not written"),
        ),
    ] {
        let session = with_icons(names);
        let expected: Vec<_> = line.map(str::to_string).into_iter().collect();
        assert_eq!(xer_left_out(&session), expected);
        for exported in [
            export_xer(&session, &EXTRAS),
            export_mspdi(&session, &EXTRAS),
        ] {
            let left_out = exported.unwrap().left_out;
            let icons: Vec<_> = left_out.iter().filter(|l| l.contains("icons")).collect();
            assert_eq!(icons, expected.iter().collect::<Vec<_>>());
        }
    }
}

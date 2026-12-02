//! A host's `resources` in `update_tasks` and `host_edit` (tl#329, decision 0017, rule 11). The file is that of
//! `resource_filter`: Keel (key `keel`) holds Crew A, Deck (`deck`) A and B, Mast (`mast`) B; the first and fourth tasks are summaries.

#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use crate::resource_filter::{listed, open};
use app::{Session, host::KeyTarget};
use engine::TaskId;
use serde_json::Value;

fn keyed() -> Session {
    let mut s = open();
    for (task, key) in [(0, "top"), (1, "keel"), (2, "deck"), (4, "mast")] {
        s.assign_key(KeyTarget::Task(TaskId(task)), key).unwrap();
    }
    s.take_commits();
    s
}

fn record(key: &str, resources: &str) -> String {
    format!(r#"[{{"key":"{key}","resources":{resources}}}]"#)
}

#[test]
fn an_update_sets_the_whole_list_in_place_and_no_step_holds_it() {
    let mut s = keyed();
    let (tasks, steps) = (s.schedule().tasks().to_vec(), s.history_len());
    s.update_tasks(&record(
        "keel",
        r#"["Crew C",{"name":"Crew A","units":50}]"#,
    ))
    .unwrap();
    assert_eq!(s.typed_resources(TaskId(1)), "Crew C, Crew A [50%]");
    assert_eq!((s.schedule().tasks(), s.history_len()), (&tasks[..], steps));
    assert!(!s.take_commits().contains("resources"));
    s.update_tasks(&record("keel", "[]")).unwrap();
    assert_eq!(s.typed_resources(TaskId(1)), "");
}

#[test]
fn a_host_edit_is_one_undo_step_and_its_commit_carries_both_lists() {
    let mut s = keyed();
    s.host_edit(&record("deck", r#"[{"name":"Crew B","units":25}]"#))
        .unwrap();
    assert_eq!(
        (s.typed_resources(TaskId(2)), s.history_len()),
        ("Crew B [25%]".into(), (1, 0))
    );
    let made: Value = serde_json::from_str(&s.take_commits()).unwrap();
    let change = &made["commits"][0]["changes"][0];
    assert_eq!(change["field"], "resources");
    assert_eq!(change["old"].as_array().unwrap().len(), 2);
    assert_eq!(change["new"][0]["units"], 25);
    assert_eq!(s.undo(), Ok(true));
    assert_eq!(s.typed_resources(TaskId(2)), "Crew A, Crew B");
    assert_eq!(s.redo(), Ok(true));
    assert_eq!(s.typed_resources(TaskId(2)), "Crew B [25%]");
}

#[test]
fn a_list_that_breaks_a_limit_is_refused_with_its_path_and_changes_nothing() {
    let mut s = keyed();
    let long = format!(r#"["{}"]"#, "y".repeat(101));
    let cases = [
        (r#"[{"name":"A","units":1001}]"#, "resources[0].units"),
        (r#"["A","B","A"]"#, "resources[2].name"),
        (r#"[{"name":""}]"#, "resources[0].name"),
        (r#"[{"name":"A","extra":1}]"#, "resources[0]"),
        ("\"A\"", "resources"),
        (&long, "resources[0].name"),
    ];
    for (list, path) in cases {
        let error = s.update_tasks(&record("keel", list)).unwrap_err();
        assert_eq!((error.kind, error.record), ("badValue", Some(0)), "{list}");
        assert!(error.member.unwrap().starts_with(path), "{list}");
    }
    assert_eq!(s.typed_resources(TaskId(1)), "Crew A");
}

#[test]
fn a_summary_and_a_profile_that_turned_resources_off_are_refused_as_the_edit_is() {
    let mut s = keyed();
    let error = s.update_tasks(&record("top", r#"["Crew A"]"#)).unwrap_err();
    assert_eq!(error.kind, "notUpdatable");
    s.set_capabilities(r#"{"editable":{"resources":false}}"#)
        .unwrap();
    let error = s.host_edit(&record("keel", r#"["Crew B"]"#)).unwrap_err();
    assert_eq!(
        (error.kind, error.member.as_deref()),
        ("notAllowed", Some("changing resources"))
    );
    assert_eq!(s.typed_resources(TaskId(1)), "Crew A");
    s.update_tasks(&record("keel", r#"["Crew B"]"#)).unwrap();
    assert_eq!(
        (s.typed_resources(TaskId(1)), s.history_len()),
        ("Crew B".into(), (0, 0))
    );
}

#[test]
fn a_filter_goes_off_when_an_update_removes_the_last_task_that_holds_its_name() {
    let mut s = keyed();
    assert!(s.set_resource_filter(Some("Crew B")));
    s.update_tasks(&record("mast", r#"["Crew A"]"#)).unwrap();
    assert_eq!(s.resource_filter(), Some("Crew B"));
    s.update_tasks(&record("deck", r#"["Crew A"]"#)).unwrap();
    assert_eq!(
        (listed(&s), s.resource_filter()),
        (vec![0, 1, 2, 3, 4], None)
    );
}

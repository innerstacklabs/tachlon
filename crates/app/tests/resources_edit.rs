//! Typing a task's resources (tl#329): one undo step that moves no date, the typed form and its
//! limits, the change a host saves, and the row filter that follows. The file is that of
//! `resource_filter`: Keel (id 1) holds Crew A, Deck (id 2) A and B, Mast (id 4) B; 0 and 3 are summaries.

#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use crate::read_only::state;
use crate::resource_filter::{listed, open};
use app::{Session, edit::Edit, edit::EditError};
use engine::TaskId;
use serde_json::{Value, json};

const KEEL: TaskId = TaskId(1);
const DECK: TaskId = TaskId(2);

fn commit(s: &mut Session) -> Value {
    let out: Value = serde_json::from_str(&s.take_commits()).unwrap();
    out["commits"][0].clone()
}

#[test]
fn a_typed_list_is_one_undo_step_that_moves_no_date() {
    let mut s = open();
    let (tasks, dates) = (s.schedule().tasks().to_vec(), s.solution().clone());
    s.set_resources_text(KEEL, "Crew A [50%], Crew C").unwrap();
    let held = (s.typed_resources(KEEL), s.history_len());
    assert_eq!(held, ("Crew A [50%], Crew C".into(), (1, 0)));
    assert_eq!(s.task_resources_text(1), "Crew A, Crew C");
    assert_eq!((s.schedule().tasks(), s.solution()), (&tasks[..], &dates));
    assert_eq!(*s.solution(), s.schedule().clone().compute().unwrap());
    assert_eq!(s.undo(), Ok(true));
    assert_eq!(
        (s.typed_resources(KEEL), s.history_len()),
        ("Crew A".into(), (0, 1))
    );
    assert_eq!(s.redo(), Ok(true));
    assert_eq!(s.typed_resources(KEEL), "Crew A [50%], Crew C");
}

#[test]
fn the_forms_a_cell_takes_are_written_back_as_they_read_and_make_no_second_step() {
    let mut s = open();
    let cases = r#" Crew A[50] ,Crew B [ 25 % ] => Crew A [50%], Crew B [25%]
Crew A [100%] => Crew A
Crew A [1000] => Crew A [1000%]
"Carpenter, Journeyman" [50%], Crew B => "Carpenter, Journeyman" [50%], Crew B
"The ""Big"" Crane" => "The ""Big"" Crane"
"[Crew]", "a]b" => "[Crew]", "a]b"
" Crew A " => " Crew A "
"Crew A" => Crew A"#;
    for case in cases.lines() {
        let (text, written) = case.split_once(" => ").unwrap();
        s.set_resources_text(DECK, text).unwrap();
        assert_eq!(s.typed_resources(DECK), written, "{text:?}");
        let steps = s.history_len();
        s.set_resources_text(DECK, written).unwrap();
        assert_eq!(s.history_len(), steps, "{written:?} reads as it is written");
    }
    s.set_resources_text(DECK, " ").unwrap();
    assert_eq!(s.typed_resources(DECK), "");
}

#[test]
fn text_that_is_no_list_is_refused_and_changes_nothing() {
    let mut s = open();
    let (before, held) = (state(&s), s.typed_resources(DECK));
    let many = |n: usize| {
        (0..n)
            .map(|i| format!("R{i}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    let bad =
        r#""Crew A|Crew "A"|"A" x|A,|A,,B|,A|A [|A [x]|A [%]|A [0]|A [1001]|A [50%] x|A]|A, A|"""#;
    for text in format!("{bad}|{}|{}", "x".repeat(101), many(65)).split('|') {
        assert_eq!(
            s.set_resources_text(DECK, text),
            Err(EditError::BadResources),
            "{text:?}"
        );
    }
    assert_eq!((state(&s), s.typed_resources(DECK)), (before, held));
    for text in [
        "x".repeat(100),
        format!("\"{}\"", "y".repeat(100)),
        many(64),
    ] {
        s.set_resources_text(DECK, &text).unwrap();
    }
    assert_eq!(EditError::BadResources.kind(), "badResources");
}

#[test]
fn a_summary_is_refused() {
    let mut s = open();
    let error = s.set_resources_text(TaskId(0), "Crew A").unwrap_err();
    assert!(
        matches!(error, EditError::ResourcesOnSummary { .. }),
        "{error}"
    );
    assert_eq!(
        (error.kind(), s.history_len()),
        ("resourcesOnSummary", (0, 0))
    );
}

#[test]
fn the_host_change_carries_the_whole_list_and_a_rollback_puts_it_back() {
    let mut s = open();
    s.set_resources_text(KEEL, "Crew A [50%], Crew C").unwrap();
    let made = commit(&mut s);
    let change = &made["changes"][0];
    assert_eq!(change["field"], "resources");
    assert_eq!(change["old"], json!([{ "name": "Crew A", "units": 100 }]));
    let new = json!([{ "name": "Crew A", "units": 50 }, { "name": "Crew C", "units": 100 }]);
    assert_eq!(change["new"], new);
    s.rollback_to(made["seq"].as_u64().unwrap()).unwrap();
    assert_eq!(s.typed_resources(KEEL), "Crew A");
}

#[test]
fn a_restored_task_is_created_with_its_resources() {
    let mut s = open();
    s.edit(Edit::Delete { task: KEEL }).unwrap();
    s.take_commits();
    s.undo().unwrap();
    let made = commit(&mut s);
    let create = made["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["op"] == "create");
    let resources = &create.unwrap()["fields"]["resources"];
    assert_eq!(*resources, json!([{ "name": "Crew A", "units": 100 }]));
}

#[test]
fn a_host_that_turned_resources_off_refuses_them() {
    let mut s = open();
    s.set_capabilities(r#"{"editable":{"resources":false}}"#)
        .unwrap();
    let before = state(&s);
    let refused = EditError::NotAllowed("changing resources");
    assert_eq!(s.set_resources_text(KEEL, "Crew B"), Err(refused));
    assert_eq!(
        (state(&s), s.typed_resources(KEEL)),
        (before, "Crew A".into())
    );
}

#[test]
fn a_filter_on_a_name_follows_the_edit_and_goes_off_when_no_task_holds_it() {
    let mut s = open();
    assert!(s.set_resource_filter(Some("Crew B")));
    s.set_resources_text(TaskId(4), "Crew A").unwrap();
    assert_eq!(
        (listed(&s), s.resource_filter()),
        (vec![0, 2], Some("Crew B"))
    );
    s.set_resources_text(DECK, "Crew A").unwrap();
    assert_eq!(
        (listed(&s), s.resource_filter()),
        (vec![0, 1, 2, 3, 4], None)
    );
}

#[test]
fn the_dialog_sets_a_name_and_resources_as_one_undo_step_the_host_saves() {
    let mut s = open();
    let fields = [("name", "Hull"), ("resources", "Crew C [50%]")];
    s.set_task_fields(KEEL, &fields).unwrap();
    assert_eq!(s.typed_resources(KEEL), "Crew C [50%]");
    assert_eq!(s.history_len(), (1, 0));
    let changes = commit(&mut s)["changes"].to_string();
    assert!(changes.contains(r#""field":"resources""#), "{changes}");
    s.set_task_fields(KEEL, &[("resources", "Crew C[50]")])
        .unwrap();
    assert_eq!(s.history_len(), (1, 0), "the list it holds adds no step");
    assert_eq!(s.undo(), Ok(true));
    assert_eq!(s.typed_resources(KEEL), "Crew A");
    assert_ne!(s.meta()[1].name, "Hull", "the name went back too");
}

#[test]
fn a_duration_saved_with_resources_keeps_the_durations_change_summary() {
    let linked = || {
        let mut s = open();
        let link = Edit::AddLink {
            pred: KEEL,
            succ: DECK,
            kind: engine::LinkType::FS,
            lag: 0,
        };
        s.edit(link).unwrap();
        s
    };
    let (mut both, mut alone) = (linked(), linked());
    both.set_task_fields(KEEL, &[("duration", "16h"), ("resources", "Crew C")])
        .unwrap();
    alone.set_task_fields(KEEL, &[("duration", "16h")]).unwrap();
    let text = |s: &Session| s.move_report().map(|report| report.text.clone());
    assert!(text(&alone).is_some(), "the duration moved dates");
    assert_eq!(text(&both), text(&alone));
}

#[test]
fn the_dialog_refuses_resources_by_name_and_puts_back_the_fields_before_them() {
    let mut s = open();
    let held = |s: &Session| {
        (
            s.history_len(),
            s.typed_resources(DECK),
            s.meta().iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        )
    };
    let before = held(&s);
    let fields = |text| [("name", "Hull"), ("resources", text)];
    let error = s.set_task_fields(DECK, &fields("Crew A, Crew A"));
    assert!(error.unwrap_err().starts_with("Resources: "));
    assert!(s.set_task_fields(TaskId(0), &fields("Crew A")).is_err());
    assert_eq!(held(&s), before);
}

#[test]
fn undo_and_redo_of_resources_are_refused_with_them_off() {
    let mut s = open();
    s.set_resources_text(KEEL, "Crew B").unwrap();
    let off = r#"{"editable":{"resources":false}}"#;
    s.set_capabilities(off).unwrap();
    let (before, refused) = (state(&s), || EditError::NotAllowed("changing resources"));
    assert_eq!(s.undo(), Err(refused()));
    assert!(s.set_task_fields(KEEL, &[("resources", "Crew C")]).is_err());
    assert_eq!(
        (state(&s), s.typed_resources(KEEL)),
        (before, "Crew B".into())
    );
    s.set_capabilities("{}").unwrap();
    assert_eq!(s.undo(), Ok(true));
    s.set_capabilities(off).unwrap();
    assert_eq!(s.redo(), Err(refused()));
    assert_eq!(s.typed_resources(KEEL), "Crew A");
}

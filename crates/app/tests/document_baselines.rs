//! A saved document keeps every baseline with its name and which one is selected (tl#2086), and a
//! document with one unnamed baseline keeps the bytes it always had.

#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use crate::common::outline_session;
use crate::document_round_trip::{refusal, session_of};
use app::document::{Extras, read, write};
use app::host::KeyTarget;
use app::{Session, edit::Edit};
use serde_json::{Value, json};

/// A session whose first three leaves hold the keys `t1` to `t3`.
fn keyed() -> Session {
    let (mut s, _) = outline_session(80);
    let outline = s.outline().unwrap();
    let leaves = outline.preorder().iter();
    let leaves: Vec<_> = leaves
        .filter(|&&t| !outline.is_summary(t))
        .take(3)
        .copied()
        .collect();
    for (n, &task) in leaves.iter().enumerate() {
        s.assign_key(KeyTarget::Task(task), &format!("t{}", n + 1))
            .unwrap();
    }
    s
}

/// A set of three records that start and finish at `when`.
fn set(s: &mut Session, name: &str, when: &str) {
    let one = |n| format!(r#"{{"key":"t{n}","start":"{when}","finish":"{when}T00:01"}}"#);
    let records = format!("[{},{},{}]", one(1), one(2), one(3));
    s.set_named_baseline_records(&records, Some(name)).unwrap();
}

fn saved(s: &Session) -> String {
    write(
        s,
        &Extras {
            name: "b",
            notes: &[],
            source: None,
        },
    )
}

fn opened(text: &str) -> Session {
    let document = read(text, &|| 0.0).unwrap();
    let session = session_of(document.loaded);
    session.with_baseline(document.baseline.unwrap())
}

/// A document that holds `A`, then an unnamed baseline, then `B`: `B` is selected over `A` and the
/// unnamed one.
fn three() -> (Session, String) {
    let mut s = keyed();
    set(&mut s, "A", "2026-01-05");
    s.edit(Edit::SetBaseline { baseline: None }).unwrap();
    set(&mut s, "B", "2027-06-01");
    let text = saved(&s);
    (s, text)
}

fn changed(text: &str, edit: impl Fn(&mut Value)) -> String {
    let mut value: Value = serde_json::from_str(text).unwrap();
    edit(&mut value);
    refusal(&value.to_string()).to_string()
}

#[test]
fn a_saved_document_keeps_every_name_and_the_selected_one() {
    let (session, text) = three();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["baseline"]["name"], "B");
    let others = &value["baseline"]["others"];
    assert_eq!(others[0]["name"], "A");
    assert_eq!(
        others[1].get("name"),
        None,
        "the unnamed one writes no name"
    );
    assert_eq!(others[0].get("others"), None, "none holds another");

    let again = opened(&text);
    let (held, before) = (again.baseline().unwrap(), session.baseline().unwrap());
    assert_eq!(held.name(), Some("B"));
    let names: Vec<_> = held.others().iter().map(|o| o.name()).collect();
    assert_eq!(names, [Some("A"), None]);
    assert_eq!(
        held.others()[0].project_finish(),
        before.others()[0].project_finish()
    );
    assert_ne!(held.project_finish(), held.others()[0].project_finish());
    assert_eq!(saved(&again), text, "the second write differs");
}

#[test]
fn one_unnamed_baseline_writes_no_name_and_no_others() {
    let mut s = keyed();
    s.edit(Edit::SetBaseline { baseline: None }).unwrap();
    let value: Value = serde_json::from_str(&saved(&s)).unwrap();
    let mut keys: Vec<_> = value["baseline"].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["data_date", "project_finish", "tasks"]);
}

#[test]
fn an_object_with_no_data_date_reads_as_one_unnamed_baseline() {
    let mut s = keyed();
    s.edit(Edit::SetBaseline { baseline: None }).unwrap();
    let mut value: Value = serde_json::from_str(&saved(&s)).unwrap();
    value["baseline"]
        .as_object_mut()
        .unwrap()
        .remove("data_date");
    let held = opened(&value.to_string());
    let held = held.baseline().unwrap();
    assert_eq!(
        (held.name(), held.others().len(), held.data_date()),
        (None, 0, None)
    );
}

#[test]
fn a_repeated_name_a_second_unnamed_and_a_bad_name_are_each_refused_by_path() {
    let (_, text) = three();
    let said = changed(&text, |v| v["baseline"]["others"][0]["name"] = json!("B"));
    assert!(
        said.contains("baseline.others[0]: a repeated name"),
        "{said}"
    );
    let said = changed(&text, |v| {
        v["baseline"].as_object_mut().unwrap().remove("name");
    });
    assert!(
        said.contains("baseline.others[1]: a second unnamed baseline"),
        "{said}"
    );
    let said = changed(&text, |v| v["baseline"]["name"] = json!(5));
    assert!(said.contains("baseline.name: expected a string"), "{said}");
    let said = changed(&text, |v| v["baseline"]["others"][1]["name"] = json!(""));
    assert!(
        said.contains("baseline.others[1].name: expected a text"),
        "{said}"
    );
    let said = changed(&text, |v| v["baseline"]["others"][0]["others"] = json!([]));
    assert!(
        said.contains("baseline.others[0].others: unknown key"),
        "{said}"
    );
}

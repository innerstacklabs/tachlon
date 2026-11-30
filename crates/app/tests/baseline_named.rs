//! A chart holds several baselines by name and compares against the one set last (tl#2086): setting
//! a name again replaces that baseline, and Undo puts back exactly what was there.
#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use crate::common::baseline::{brute_force, set};
use crate::common::outline_session;
use app::Session;
use app::baseline::Baseline;
use app::edit::{Edit, EditError};
use app::host::KeyTarget;
use engine::{Solution, TaskId};
use serde_json::Value;
use std::sync::Arc;

/// Far after any early date, so nothing slips against it; and before any early finish, so all do.
const LATE: [&str; 2] = ["2027-06-01", "2027-06-04"];
const EARLY: [&str; 2] = ["2026-01-05", "2026-01-05T00:01"];

/// A session whose first three leaves hold the keys `t1` to `t3`; the first leaf comes with it.
fn keyed() -> (Session, TaskId) {
    let (mut s, _) = outline_session(80);
    let outline = s.outline().unwrap();
    let leaves = outline
        .preorder()
        .iter()
        .filter(|&&t| !outline.is_summary(t));
    let leaves: Vec<_> = leaves.take(3).copied().collect();
    for (n, &task) in leaves.iter().enumerate() {
        s.assign_key(KeyTarget::Task(task), &format!("t{}", n + 1))
            .unwrap();
    }
    (s, leaves[0])
}

fn records([start, finish]: [&str; 2]) -> String {
    let one = |n| format!(r#"{{"key":"t{n}","start":"{start}","finish":"{finish}"}}"#);
    format!("[{},{},{}]", one(1), one(2), one(3))
}

fn named(s: &mut Session, name: &str, when: [&str; 2]) {
    s.set_named_baseline_records(&records(when), Some(name))
        .unwrap();
}

fn held(s: &Session) -> Arc<Baseline> {
    Arc::clone(s.baseline().expect("a baseline is in force"))
}

fn names(b: &Baseline) -> Vec<Option<&str>> {
    b.others().iter().map(|o| o.name()).collect()
}

/// What a person would subtract: the baseline's dates, and the chart's own float, since a host's
/// baseline states none and counts no float change.
fn then_of(s: &Session, b: &Baseline) -> (Solution, Vec<bool>) {
    let mut then = s.solution().clone();
    then.project_finish = b.project_finish();
    for (i, d) in then.dates.iter_mut().enumerate() {
        if let Some(t) = b.task(TaskId(i as u32)) {
            (d.es, d.ef) = (t.es, t.ef);
        }
    }
    let live = (0..then.dates.len()).map(|i| b.task(TaskId(i as u32)).is_some());
    (then, live.collect())
}

fn variance(s: &Session, task: TaskId) -> String {
    let rows: Value = serde_json::from_str(&s.table_rows_json(0, u32::MAX)).unwrap();
    let row = rows.as_array().unwrap().iter().find(|row| row[0] == task.0);
    row.unwrap()[7].as_str().unwrap_or("none").to_string()
}

#[test]
fn the_summary_and_variance_read_the_baseline_set_last() {
    let (mut s, t1) = keyed();
    named(&mut s, "late", LATE);
    let (diff, cell) = (s.baseline_diff(), variance(&s, t1));
    named(&mut s, "early", EARLY);
    let (then, live) = then_of(&s, &held(&s));
    assert_eq!(s.baseline_diff().unwrap(), brute_force(&s, &then, &live));
    assert_ne!(
        s.baseline_diff(),
        diff,
        "the summary moved to the new baseline"
    );
    assert_ne!(variance(&s, t1), cell, "so did the task's variance");
    assert_eq!(names(&held(&s)), [Some("late")]);
}

#[test]
fn a_name_set_again_replaces_it_and_one_undo_restores_everything() {
    let (mut s, t1) = keyed();
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    let (before, old_a) = (held(&s), Arc::clone(&held(&s).others()[0]));
    named(&mut s, "a", ["2026-03-02", "2026-03-03"]);
    let after = held(&s);
    assert_eq!((after.name(), names(&after)), (Some("a"), vec![Some("b")]));
    assert_eq!(
        after.others()[0].task(t1),
        before.task(t1),
        "b keeps its dates"
    );
    assert_ne!(after.task(t1), old_a.task(t1), "the old a is gone");
    s.undo().unwrap();
    assert!(Arc::ptr_eq(&held(&s), &before) && Arc::ptr_eq(&held(&s).others()[0], &old_a));
    s.redo().unwrap();
    assert!(Arc::ptr_eq(&held(&s), &after), "Redo sets it again");
}

#[test]
fn add_new_and_a_task_re_baseline_leave_the_others_as_they_were() {
    let (mut s, t1) = keyed();
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    let others = held(&s).others().to_vec();
    let same = |s: &Session| {
        let now = held(s);
        let pairs = now.others().iter().zip(&others);
        now.others().len() == others.len() && pairs.into_iter().all(|(x, y)| Arc::ptr_eq(x, y))
    };
    let len = held(&s).len();
    s.run_add_new_to_baseline().unwrap();
    assert!(
        held(&s).len() > len && same(&s),
        "the new tasks joined it alone"
    );
    s.run_rebaseline_task(t1).unwrap();
    assert!(same(&s) && held(&s).name() == Some("b"));
}

#[test]
fn clear_drops_all_and_one_undo_restores_all() {
    let (mut s, _) = keyed();
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    let before = held(&s);
    s.edit(Edit::ClearBaseline).unwrap();
    assert!(s.baseline().is_none() && s.baseline_diff().is_none());
    s.undo().unwrap();
    assert!(Arc::ptr_eq(&held(&s), &before) && names(&held(&s)) == [Some("a")]);
}

#[test]
fn an_unnamed_set_leaves_a_named_baseline_in_others_and_none_holds_others() {
    let (mut s, _) = keyed();
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    set(&mut s);
    assert_eq!(
        (held(&s).name(), names(&held(&s))),
        (None, vec![Some("a"), Some("b")])
    );
    s.set_baseline_records(&records(LATE)).unwrap();
    named(&mut s, "c", LATE);
    let selected = held(&s);
    assert_eq!(names(&selected), [Some("a"), Some("b"), None]);
    assert!(
        selected
            .others()
            .iter()
            .all(|other| other.others().is_empty())
    );
    assert!(
        s.set_named_baseline_records(&records(EARLY), Some(""))
            .is_err(),
        "no empty name"
    );
}

#[test]
fn a_select_moves_what_the_chart_compares_against_and_one_undo_puts_it_back() {
    let (mut s, t1) = keyed();
    named(&mut s, "late", LATE);
    named(&mut s, "early", EARLY);
    let (before, cell) = (held(&s), variance(&s, t1));
    s.select_baseline("late").unwrap();
    let (then, live) = then_of(&s, &held(&s));
    assert_eq!(s.baseline_diff().unwrap(), brute_force(&s, &then, &live));
    assert_ne!(
        variance(&s, t1),
        cell,
        "the variance reads the late baseline"
    );
    assert_eq!(names(&held(&s)), [Some("early")]);
    s.select_baseline("late").unwrap();
    s.undo().unwrap();
    assert!(
        Arc::ptr_eq(&held(&s), &before),
        "one Undo, however often it was selected"
    );
    s.redo().unwrap();
    assert_eq!(held(&s).name(), Some("late"));
}

#[test]
fn a_refused_select_changes_nothing_and_leaves_no_undo_step() {
    let (mut s, _) = keyed();
    named(&mut s, "a", LATE);
    let first = held(&s);
    named(&mut s, "b", EARLY);
    let unknown = EditError::UnknownBaseline { name: "c".into() };
    assert_eq!(s.select_baseline("c"), Err(unknown.clone()));
    assert_eq!(unknown.kind(), "unknownBaseline");
    s.set_read_only(true);
    assert_eq!(s.select_baseline("a"), Err(EditError::ReadOnly));
    s.set_read_only(false);
    s.set_capabilities(r#"{"editable":{"baseline":false}}"#)
        .unwrap();
    assert!(matches!(
        s.select_baseline("a"),
        Err(EditError::NotAllowed(_))
    ));
    assert_eq!(names(&held(&s)), [Some("a")]);
    s.set_capabilities("{}").unwrap();
    s.undo().unwrap();
    assert!(
        Arc::ptr_eq(&held(&s), &first),
        "the last step is still the set of b"
    );
}

/// `{"name","records"}` sets for `hold_baselines`, one per (name, dates).
fn sets(of: &[(&str, [&str; 2])]) -> String {
    let one =
        |(n, when): &(&str, [&str; 2])| format!(r#"{{"name":"{n}","records":{}}}"#, records(*when));
    format!("[{}]", of.iter().map(one).collect::<Vec<_>>().join(","))
}

/// The selected name and the names of the others.
fn shape(s: &Session) -> (Option<&str>, Vec<Option<&str>>) {
    let b = s.baseline().unwrap();
    (b.name(), names(b))
}

#[test]
fn held_baselines_are_read_against_the_chosen_one_with_no_edit() {
    let (mut s, t1) = keyed();
    let revision = s.revision();
    let given = sets(&[("late", LATE), ("early", EARLY)]);
    s.hold_baselines(&given, Some("late")).unwrap();
    let (then, live) = then_of(&s, &held(&s));
    assert_eq!(s.baseline_diff().unwrap(), brute_force(&s, &then, &live));
    assert_eq!(shape(&s), (Some("late"), vec![Some("early")]));
    assert!(!s.can_undo() && s.history_len() == (0, 0) && s.revision() == revision);
    let cell = variance(&s, t1);
    s.hold_baselines("[]", Some("early")).unwrap();
    assert_ne!(variance(&s, t1), cell, "the column reads the chosen one");
    assert_eq!(shape(&s), (Some("early"), vec![Some("late")]));
}

#[test]
fn with_no_choice_the_last_is_selected_and_the_same_name_twice_keeps_the_later() {
    let (mut s, t1) = keyed();
    s.hold_baselines(&sets(&[("a", LATE), ("b", EARLY), ("a", EARLY)]), None)
        .unwrap();
    assert_eq!(shape(&s), (Some("a"), vec![Some("b")]));
    let (mut other, _) = keyed();
    named(&mut other, "a", EARLY);
    let want = held(&other).task(t1).unwrap().es;
    assert_eq!(held(&s).task(t1).unwrap().es, want, "the later `a` won");
}

#[test]
fn the_files_own_selected_baseline_stays_held_when_the_call_selects_one() {
    let (mut s, _) = keyed();
    named(&mut s, "own", LATE);
    let steps = s.history_len();
    s.set_read_only(true); // a start-time apply is no edit, so a read-only chart takes it
    s.hold_baselines(&sets(&[("x", EARLY), ("y", LATE)]), Some("x"))
        .unwrap();
    assert_eq!(shape(&s), (Some("x"), vec![Some("own"), Some("y")]));
    assert_eq!(s.history_len(), steps, "no undo step");
}

#[test]
fn an_empty_list_changes_nothing_unless_it_chooses_a_held_one() {
    let (mut s, _) = keyed();
    assert_eq!(s.hold_baselines("[]", None), Ok(()));
    assert!(s.hold_baselines("[]", Some("a")).is_err() && s.baseline().is_none());
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    let before = held(&s);
    assert_eq!(s.hold_baselines("[]", None), Ok(()));
    assert!(Arc::ptr_eq(&held(&s), &before));
    s.hold_baselines("[]", Some("a")).unwrap();
    assert_eq!(shape(&s), (Some("a"), vec![Some("b")]));
}

#[test]
fn a_refused_call_changes_neither_the_held_set_nor_the_selection() {
    let (mut s, _) = keyed();
    named(&mut s, "a", LATE);
    named(&mut s, "b", EARLY);
    let before = held(&s);
    let good = sets(&[("c", LATE)]);
    let wrong = r#"{"name":"d","records":[{"key":"t1","start":"x","finish":"y"}]}"#;
    let second = format!("{},{wrong}]", good.trim_end_matches(']'));
    let calls = [
        (r#"[{"name":"","records":[]}]"#, None, "badValue"),
        (&good, Some(""), "badValue"),
        (&good, Some("nope"), "unknownBaseline"),
        (&second, None, "badValue"),
    ];
    for (given, choice, kind) in calls {
        let refused = s.hold_baselines(given, choice).unwrap_err();
        assert_eq!(refused.kind, kind, "{given}");
        assert!(Arc::ptr_eq(&held(&s), &before), "{given}");
        assert_eq!(refused.record.is_some(), given == second, "{given}");
    }
}

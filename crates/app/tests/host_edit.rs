//! A host edit by key is one step of the person's undo history: it undoes in reverse order with their
//! edits, and a refused call leaves the history, the outbox and the document as they were.

#![expect(clippy::unwrap_used, reason = "a test's unwrap is its assertion")]

use crate::common::setup;
use crate::start_edit::session;
use app::{Session, document::Extras, document::write, edit::Edit, host::KeyTarget};
use engine::TaskId;
use serde_json::Value;
use std::{cell::Cell, rc::Rc};

/// Three keyed tasks, `a` to `c`; a person renames the first; the one commit is drained.
fn renamed() -> Session {
    let mut s = session();
    for (n, key) in ["a", "b", "c"].into_iter().enumerate() {
        s.assign_key(KeyTarget::Task(TaskId(n as u32)), key)
            .unwrap();
    }
    s.edit(Edit::Rename {
        task: TaskId(0),
        name: "Mine".into(),
    })
    .unwrap();
    s.take_commits();
    s
}

/// The durations, the start limit of `b` and the name of `a`.
fn values(s: &Session) -> (Vec<i64>, Option<i64>, String) {
    let tasks = s.schedule().tasks();
    (
        tasks.iter().map(|t| t.duration).collect(),
        tasks[1].limit.snlt,
        s.meta()[0].name.clone(),
    )
}

const CALL: &str = r#"[{"key":"b","duration":120,"snlt":"2026-01-09"},{"key":"c","duration":180}]"#;

#[test]
fn a_host_edit_and_a_typed_edit_undo_in_reverse_order_and_redo_in_order() {
    let mut s = renamed();
    let (before, depth) = (values(&s), s.history_len().0);
    assert_eq!(s.host_edit(CALL).unwrap().tasks, 2);
    let after = values(&s);
    assert_eq!((&after.0[1..], after.1.is_some()), (&[120, 180][..], true));
    assert_eq!(s.history_len(), (depth + 1, 0));
    let out: Value = serde_json::from_str(&s.take_commits()).unwrap();
    let commits = out["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0]["source"], "host");
    assert_eq!(commits[0]["seq"], 2);
    assert!(s.undo().unwrap());
    assert_eq!(
        values(&s),
        before,
        "one Undo takes back both durations and the limit, not the name"
    );
    assert!(s.undo().unwrap());
    assert_eq!((values(&s).2 == "Mine", s.history_len()), (false, (0, 2)));
    assert!(s.redo().unwrap() && s.redo().unwrap());
    assert_eq!(values(&s), after);
}

#[test]
fn a_refused_call_leaves_the_history_the_outbox_and_the_document() {
    let mut s = renamed();
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    let before = (write(&s, &extras), s.history_len(), s.revision());
    let cases = [
        (r#"{"key":"zz"}"#, "unknownKey"),
        (r#"{"key":"c","parent":"a"}"#, "notUpdatable"),
        (r#"{"key":"c","duration":"3"}"#, "badValue"),
        (r#"{"key":"c","duration":200000000}"#, "schedule"),
    ];
    for (bad, kind) in cases {
        let error = s
            .host_edit(&format!(r#"[{{"key":"b","duration":99}},{bad}]"#))
            .unwrap_err();
        assert_eq!((error.kind, error.record), (kind, Some(1)), "{bad}");
        assert_eq!(
            (write(&s, &extras), s.history_len(), s.revision()),
            before,
            "{bad}"
        );
        assert!(s.take_commits().starts_with(r#"{"commits":[],"#), "{bad}");
    }
}

#[test]
fn a_busy_press_answers_busy_and_a_read_only_chart_takes_the_call_without_asking() {
    let (mut s, _, _, (x, y)) = setup();
    s.pointer_down(x, y, false);
    assert_eq!(
        s.host_edit(r#"[{"key":"k0","duration":1}]"#)
            .unwrap_err()
            .kind,
        "busy"
    );
    let (mut s, asked) = (renamed(), Rc::new(Cell::new(0)));
    let seen = Rc::clone(&asked);
    s.set_before_edit(Some(Rc::new(move |_| {
        seen.set(seen.get() + 1);
        Ok(())
    })));
    s.set_read_only(true);
    s.host_edit(CALL).unwrap();
    assert_eq!((asked.get(), s.history_len().0), (0, 2));
}

#[test]
fn each_member_class_applies_undoes_and_redoes() {
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    let members = r#""name":"New"|"duration":120|"start":"2026-01-12"|"snlt":"2026-01-15"|"fnet":"2026-01-16"|"fnlt":"2026-01-20""#;
    for member in members.split('|') {
        let mut s = renamed();
        let name = "x / y".into();
        s.apply(Edit::Rename {
            task: TaskId(0),
            name,
        })
        .unwrap();
        let before = write(&s, &extras);
        s.host_edit(&format!(r#"[{{"key":"a",{member}}}]"#))
            .unwrap();
        let after = write(&s, &extras);
        assert_ne!(after, before, "{member}");
        assert!(s.undo().unwrap());
        assert_eq!(write(&s, &extras), before, "{member}");
        assert!(s.redo().unwrap());
        assert_eq!(write(&s, &extras), after, "{member}");
    }
}

/// Three keyed tasks with `b` started, or started and finished; the person's rename is the one step.
fn begun(finished: bool) -> Session {
    let mut s = renamed();
    let edit = Edit::SetProgress {
        task: TaskId(1),
        actual_start: Some(0),
        actual_finish: finished.then_some(540),
        remaining: None,
    };
    s.edit(edit).unwrap();
    s.take_commits();
    s
}

/// Whether the held solution is what a full compute of the schedule gives.
fn solved(s: &Session) -> bool {
    *s.solution() == s.schedule().clone().compute().unwrap()
}

/// The first commit the outbox holds, drained.
fn commit(s: &mut Session) -> Value {
    let out: Value = serde_json::from_str(&s.take_commits()).unwrap();
    out["commits"][0].clone()
}

/// What a commit says `field` changed from and to.
fn change(commit: &Value, field: &str) -> (Value, Value) {
    let changes = commit["changes"].as_array().unwrap();
    let one = changes.iter().find(|c| c["field"] == field).unwrap();
    (one["old"].clone(), one["new"].clone())
}

/// A member of a record, and the field a commit names it by.
const MEMBERS: [(&str, &str); 7] = [
    (r#""name":"New""#, "name"),
    (r#""duration":120"#, "duration"),
    (r#""start":"2026-01-12""#, "snet"),
    (r#""snet":"2026-01-12""#, "snet"),
    (r#""snlt":"2026-01-15""#, "snlt"),
    (r#""fnet":"2026-01-16""#, "fnet"),
    (r#""fnlt":"2026-01-20""#, "fnlt"),
];

#[test]
fn a_host_edit_of_a_task_with_actual_dates_is_one_step_that_undoes_and_redoes() {
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    for finished in [false, true] {
        for (member, _) in MEMBERS {
            let mut s = begun(finished);
            let (before, case) = (write(&s, &extras), format!("{member} {finished}"));
            let record = format!(r#"[{{"key":"b",{member}}}]"#);
            s.host_edit(&record)
                .unwrap_or_else(|e| panic!("{case}: {e:?}"));
            let after = write(&s, &extras);
            assert!(after != before && solved(&s), "{case}");
            assert!(s.undo().unwrap(), "{case}");
            assert!(write(&s, &extras) == before && solved(&s), "{case}");
            assert!(s.redo().unwrap(), "{case}");
            assert!(write(&s, &extras) == after && solved(&s), "{case}");
        }
    }
}

#[test]
fn the_undo_and_redo_of_a_task_with_actual_dates_report_the_host_commits_values_swapped() {
    for finished in [false, true] {
        for (member, field) in MEMBERS {
            let mut s = begun(finished);
            s.host_edit(&format!(r#"[{{"key":"b",{member}}}]"#))
                .unwrap();
            let host = commit(&mut s);
            assert!(s.undo().unwrap());
            let undo = commit(&mut s);
            assert!(s.redo().unwrap());
            let redo = commit(&mut s);
            let (old, new) = change(&host, field);
            let case = format!("{member} {finished}");
            assert_eq!(host["source"], "host", "{case}");
            assert_eq!(
                (&undo["source"], change(&undo, field)),
                (&"undo".into(), (new.clone(), old.clone())),
                "{case}"
            );
            assert_eq!(
                (&redo["source"], change(&redo, field)),
                (&"redo".into(), (old, new)),
                "{case}"
            );
        }
    }
}

#[test]
fn a_rollback_past_a_host_edit_of_a_task_with_actual_dates_restores_the_state_before_it() {
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    for finished in [false, true] {
        let mut s = begun(finished);
        let before = write(&s, &extras);
        s.host_edit(r#"[{"key":"b","start":"2026-01-12"}]"#)
            .unwrap();
        let seq = commit(&mut s)["seq"].as_u64().unwrap();
        s.rollback_to(seq).unwrap();
        assert!(write(&s, &extras) == before && solved(&s), "{finished}");
    }
}

#[test]
fn an_unchanged_call_changes_nothing() {
    let mut s = begun(false);
    let before = (s.history_len(), s.revision());
    let duration = s.schedule().tasks()[2].duration;
    let same = format!(r#"[{{"key":"c","duration":{duration}}},{{"key":"b","remaining":null}}]"#);
    assert_eq!(s.host_edit(&same).unwrap().solves, 0);
    assert_eq!((s.history_len(), s.revision()), before);
    assert!(s.take_commits().starts_with(r#"{"commits":[],"#));
}

#[test]
fn a_percent_beside_the_actual_start_the_task_holds_is_a_change() {
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    let record = r#"[{"key":"b","actualStart":"2026-01-05"}]"#;
    let mut s = renamed();
    s.update_tasks(record).unwrap();
    let before = write(&s, &extras);
    let both = r#"[{"key":"b","actualStart":"2026-01-05","progress":50}]"#;
    assert_eq!(s.host_edit(both).unwrap().solves, 1);
    assert!(write(&s, &extras) != before && s.undo().unwrap());
    assert!(write(&s, &extras) == before && solved(&s));
}

/// A task `b` in each state, and a record that sets its progress, an actual date or remaining work.
const SETS: [(&str, &str); 15] = [
    ("unstarted", r#""progress":50"#),
    ("unstarted", r#""progress":100"#),
    ("unstarted", r#""actualStart":"2026-01-06""#),
    ("started", r#""progress":0"#),
    ("started", r#""progress":50"#),
    ("started", r#""progress":100"#),
    ("started", r#""actualStart":"2026-01-06""#),
    ("started", r#""actualFinish":"2026-01-06""#),
    ("started", r#""remaining":60"#),
    ("finished", r#""progress":0"#),
    ("finished", r#""progress":50"#),
    ("finished", r#""progress":100"#),
    ("finished", r#""actualStart":"2026-01-05""#),
    ("finished", r#""actualFinish":"2026-01-07""#),
    ("finished", r#""remaining":60"#),
];

fn in_state(state: &str) -> Session {
    match state {
        "unstarted" => renamed(),
        _ => begun(state == "finished"),
    }
}

#[test]
fn a_host_edit_that_sets_progress_or_actual_dates_is_one_step_that_undoes_and_redoes() {
    let extras = Extras {
        name: "u",
        notes: &[],
        source: None,
    };
    for (state, set) in SETS {
        let (mut s, case) = (in_state(state), format!("{state} {set}"));
        let (before, record) = (write(&s, &extras), format!(r#"[{{"key":"b",{set}}}]"#));
        s.host_edit(&record)
            .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let after = write(&s, &extras);
        assert!(after != before && solved(&s), "{case}");
        let revision = s.revision();
        assert!(s.undo().unwrap(), "{case}");
        assert_eq!(s.revision(), revision + 1, "{case}: one step, one revision");
        assert!(write(&s, &extras) == before && solved(&s), "{case}");
        assert!(s.redo().unwrap(), "{case}");
        assert!(write(&s, &extras) == after && solved(&s), "{case}");
    }
}

#[test]
fn the_undo_of_a_progress_edit_reports_the_actual_dates_and_remaining_work_swapped() {
    for (state, set) in SETS {
        let (mut s, case) = (in_state(state), format!("{state} {set}"));
        s.host_edit(&format!(r#"[{{"key":"b",{set}}}]"#)).unwrap();
        let host = commit(&mut s);
        assert!(s.undo().unwrap());
        let undo = commit(&mut s);
        let fields = host["changes"].as_array().unwrap().iter();
        let fields: Vec<_> = fields.map(|c| c["field"].as_str().unwrap()).collect();
        assert!(!fields.is_empty(), "{case}");
        for field in fields {
            let (old, new) = change(&host, field);
            assert_eq!(change(&undo, field), (new, old), "{case} {field}");
        }
    }
}

#[test]
fn an_undo_of_a_host_percent_reads_the_percent_of_the_remaining_work_and_a_redo_the_typed_one() {
    let mut s = renamed();
    s.set_percent_text(TaskId(1), "33").unwrap();
    s.host_edit(r#"[{"key":"b","progress":50}]"#).unwrap();
    assert_eq!(s.task_percent(1), "50%");
    assert!(s.undo().unwrap());
    assert_eq!(
        s.task_percent(1),
        "38%",
        "5 hours left of 8, not 33% and not 50%"
    );
    assert!(s.redo().unwrap());
    assert_eq!(s.task_percent(1), "50%");
}

#[test]
fn a_progress_record_in_a_group_the_profile_turned_off_is_refused() {
    let mut s = begun(false);
    s.set_capabilities(r#"{"editable":{"progress":false}}"#)
        .unwrap();
    let before = (s.history_len(), s.revision());
    let error = s.host_edit(r#"[{"key":"b","progress":50}]"#).unwrap_err();
    let got = (error.kind, error.member.as_deref());
    assert_eq!(
        got,
        ("notAllowed", Some("changing progress and the data date"))
    );
    assert_eq!((s.history_len(), s.revision()), before);
}

#[test]
fn a_record_in_a_group_the_profile_turned_off_is_refused() {
    let mut s = renamed();
    s.set_capabilities(r#"{"editable":{"names":false}}"#)
        .unwrap();
    let before = (s.history_len(), s.revision());
    let error = s.host_edit(r#"[{"key":"c","name":"N"}]"#).unwrap_err();
    let got = (error.kind, error.member.as_deref());
    assert_eq!(got, ("notAllowed", Some("changing names")));
    assert_eq!((s.history_len(), s.revision()), before);
}

#[test]
fn a_record_whose_put_back_the_profile_does_not_store_is_refused() {
    for case in [
        r#"{"durationStep":"days"}|"duration":90|"duration":1920|durations in whole days"#,
        r#"{"kinds":["snet"]}|"snlt":"2026-01-09"|"snlt":"2026-01-12"|no snlt limit"#,
    ] {
        let [profile, held, call, what] = case.split('|').collect::<Vec<_>>()[..] else {
            panic!()
        };
        let record = |member| format!(r#"[{{"key":"b",{member}}}]"#);
        let mut s = renamed();
        s.update_tasks(&record(held)).unwrap();
        s.set_capabilities(profile).unwrap();
        let before = (s.history_len(), s.revision());
        let error = s.host_edit(&record(call)).unwrap_err();
        let got = (error.kind, error.member.as_deref());
        assert_eq!(got, ("notAllowed", Some(what)));
        assert_eq!((s.history_len(), s.revision()), before);
    }
}

fn rename(s: &mut Session, name: &str) {
    let (task, name) = (TaskId(0), name.into());
    s.edit(Edit::Rename { task, name }).unwrap();
}

/// One Undo or Redo, with the values, the revision and the commit it left.
fn walk(s: &mut Session, undo: bool) -> ((Vec<i64>, Option<i64>, String), u32, Value) {
    s.take_commits();
    assert!(if undo { s.undo() } else { s.redo() }.unwrap());
    let out: Value = serde_json::from_str(&s.take_commits()).unwrap();
    (values(s), s.revision(), out["commits"][0].clone())
}

#[test]
fn a_host_entry_between_two_edits_undoes_and_redoes_in_order_changing_no_value() {
    let mut s = renamed();
    s.push_host_entry("lock-7").unwrap();
    rename(&mut s, "Two");
    let start = values(&s);
    let [a, b, c] = [true; 3].map(|undo| walk(&mut s, undo));
    assert!(
        a.0 != start && a.2["host"].is_null(),
        "the first Undo takes the second edit"
    );
    assert_eq!(
        (b.0 == a.0, b.1),
        (true, a.1 + 1),
        "the host entry changes no value"
    );
    assert_eq!(
        (&b.2["source"], &b.2["host"]),
        (&"undo".into(), &"lock-7".into())
    );
    assert!(c.0 != b.0, "the third Undo takes the first edit");
    let [r1, r2] = [false; 2].map(|undo| walk(&mut s, undo));
    assert_eq!((r1.2["host"].is_null(), r2.0 == r1.0), (true, true));
    assert_eq!(
        (&r2.2["source"], &r2.2["host"]),
        (&"redo".into(), &"lock-7".into())
    );
}

#[test]
fn an_entry_pushed_after_an_undo_clears_the_redo_stack() {
    let mut s = renamed();
    assert!(s.undo().unwrap());
    assert_eq!(s.history_len(), (0, 1));
    let stamp = s.stamp();
    s.push_host_entry("x").unwrap();
    assert_eq!((s.history_len(), s.stamp() != stamp), ((1, 0), true));
}

#[test]
fn clear_history_empties_the_stacks_the_journal_and_a_whatif_and_keeps_seq() {
    let mut s = renamed();
    s.begin_whatif().unwrap();
    rename(&mut s, "Two");
    assert!(s.undo().unwrap() && s.can_redo() && s.whatif_summary().is_some());
    s.clear_history();
    let held = (s.can_undo(), s.can_redo(), s.history_len());
    assert_eq!(
        (held, s.whatif_summary().is_some()),
        ((false, false, (0, 0)), false)
    );
    assert_eq!(s.rollback_to(1).unwrap_err().kind(), "rollbackGone");
    assert!(s.take_commits().ends_with(r#""seq":3}"#), "seq stays");
}

#[test]
fn an_empty_token_is_refused_and_the_cap_drops_a_host_entry_like_any_entry() {
    let mut s = renamed();
    let before = (s.history_len(), s.revision());
    assert_eq!(s.push_host_entry("").unwrap_err().kind(), "badToken");
    assert_eq!((s.history_len(), s.revision()), before);
    let mut s = renamed().with_history_cap(2);
    s.push_host_entry("dropped").unwrap();
    rename(&mut s, "A");
    rename(&mut s, "B");
    s.take_commits();
    assert!(s.undo().unwrap() && s.undo().unwrap() && !s.undo().unwrap());
    assert!(!s.take_commits().contains("dropped"));
}

#[test]
fn a_rollback_over_a_host_entry_is_refused_and_one_short_of_it_is_taken() {
    let mut s = renamed();
    s.push_host_entry("h").unwrap();
    rename(&mut s, "Two");
    let before = (values(&s), s.history_len());
    assert_eq!(s.rollback_to(2).unwrap_err().kind(), "rollbackGone");
    assert_eq!((values(&s), s.history_len()), before, "nothing moved");
    assert!(s.rollback_to(3).is_ok());
}

#[test]
fn a_percent_beside_the_held_actual_start_in_a_group_the_profile_turned_off_is_refused() {
    let mut s = renamed();
    s.update_tasks(r#"[{"key":"b","actualStart":"2026-01-05"}]"#)
        .unwrap();
    s.set_capabilities(r#"{"editable":{"progress":false}}"#)
        .unwrap();
    let before = (s.history_len(), s.revision());
    let both = r#"[{"key":"b","actualStart":"2026-01-05","progress":50}]"#;
    let error = s.host_edit(both).unwrap_err();
    let got = (error.kind, error.member.as_deref());
    assert_eq!(
        got,
        ("notAllowed", Some("changing progress and the data date"))
    );
    assert_eq!((s.history_len(), s.revision()), before);
}

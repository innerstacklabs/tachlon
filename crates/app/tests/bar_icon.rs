use crate::reparent::build;
use app::host::KeyTarget;
use engine::TaskId;
use timeline::icons::Icon;

#[test]
fn update_sets_clears_and_refuses_icons_and_host_edit_refuses_a_change() {
    let mut s = build(&[("A", None, 1), ("B", None, 1)], &[]);
    for n in 0..2 {
        s.assign_key(KeyTarget::Task(TaskId(n)), &format!("t{n}"))
            .unwrap();
    }
    s.update_tasks(r#"[{"key":"t0","icon":"star"}]"#).unwrap();
    assert_eq!(s.bar_icon(0), Some(Icon::Star));
    let both = r#"[{"key":"t1","icon":"flag"},{"key":"t0","icon":"bogus"}]"#;
    for json in [r#"[{"key":"t0","icon":"bogus"}]"#, both] {
        let error = s.update_tasks(json).unwrap_err();
        assert_eq!(
            (error.kind, error.member.as_deref()),
            ("badValue", Some("icon"))
        );
        assert_eq!((s.bar_icon(0), s.bar_icon(1)), (Some(Icon::Star), None));
    }
    let error = s.host_edit(r#"[{"key":"t0","icon":"flag"}]"#).unwrap_err();
    assert_eq!(
        (error.kind, error.member.as_deref()),
        ("notUpdatable", Some("icon"))
    );
    s.update_tasks(r#"[{"key":"t0","icon":null}]"#).unwrap();
    assert_eq!(s.bar_icon(0), None);
}

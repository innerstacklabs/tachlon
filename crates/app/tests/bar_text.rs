use crate::common::demo_session_seeded;

#[test]
fn a_template_fills_each_named_field_and_wins_over_a_saved_label() {
    let (session, _) = demo_session_seeded(20, |meta| {
        (meta[1].code, meta[1].label) = (Some("A1".into()), Some("Saved".into()));
    });
    let mut session = session.with_resources(vec![vec![], vec!["Ana".into(), "Bo".into()]]);
    assert_eq!(session.bar_label(1), "Saved");
    session.set_bar_text(Some(
        "{name}|{id}|{start}|{finish}|{duration}|{percent}|{resources}|{label}|{nope}".into(),
    ));
    assert_eq!(
        session.bar_label(1),
        "Erect beams|A1|2026-01-06 09:00|2026-01-19 16:00|9d 6h|0|Ana, Bo|Saved|{nope}"
    );
    session.set_bar_text(None);
    assert_eq!(session.bar_label(1), "Saved");
}

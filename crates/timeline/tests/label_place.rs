//! A host's side is honored only when the name fits there.

use engine::TaskDates;
use timeline::labels::Placement::{Hidden, Inside, Left, Right};
use timeline::labels::{self, PAD_PX, Rows, place_at};
use timeline::{Summaries, Theme, Viewport, scene};

#[test]
fn a_chosen_side_needs_room() {
    assert_eq!(place_at(Inside, 50.0, 58.0, 0.0), Inside);
    assert_eq!(place_at(Inside, 50.0, 57.0, 900.0), Hidden);
    for side in [Left, Right] {
        assert_eq!(place_at(side, 50.0, 1.0, 50.0 + PAD_PX), side);
        assert_eq!(place_at(side, 50.0, 900.0, 49.0 + PAD_PX), Hidden);
    }
}

#[test]
fn scene_labels_stay_on_the_chosen_side() {
    let (theme, summaries) = (Theme::light(), Summaries::new(1));
    let dates = [TaskDates {
        es: 0,
        ef: 10,
        ls: 0,
        lf: 10,
        float: 0,
        finished: false,
    }];
    let mut v = Viewport::new(900.0, 240.0, 1);
    v.px_per_minute = 1.0;
    // The name is 50 CSS pixels wide, so a left name needs 50 + PAD_PX + STUB = 64 before the bar.
    for (choice, start, shown) in [
        (Left, -1.0, 0),
        (Left, 63.0, 0),
        (Left, 64.0, 1),
        (Right, 890.0, 0),
        (Inside, 200.0, 0),
    ] {
        v.t0 = -start;
        let mut s = scene::build(&v, 2.0, &[0], &dates, &summaries, None, None, &theme);
        let rows = Rows {
            order: &[0],
            dates: &dates,
            summaries: &summaries,
            highlight: None,
            theme: &theme,
            terminal_reach: 11.0,
            position: Some(choice),
            rings: &[],
        };
        labels::add_bar_labels(&mut s, &v, 2.0, rows, |_| "name", |_| None, |_, _, _| 100.0);
        assert_eq!(s.bar_labels.len(), shown, "{choice:?} at {start}");
        if let Some(label) = s.bar_labels.first() {
            assert_eq!(label.placement, Left);
            assert!(
                f64::from(label.right) <= 2.0 * (scene::bar_extent(&v, &dates[0]).0 - scene::STUB)
            );
        }
    }
}

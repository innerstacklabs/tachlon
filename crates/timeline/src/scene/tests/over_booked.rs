use super::look::{Actuals, task};
use super::*;
use crate::scene::over_booked::TINT;
use std::ops::Range;

/// The run of task 0, none when empty; every other task has none.
#[derive(Debug)]
struct Runs(Range<i64>);

impl OverBooked for Runs {
    fn over_booked(&self, task: u32) -> Vec<Range<i64>> {
        if task == 0 && !self.0.is_empty() {
            vec![self.0.clone()]
        } else {
            vec![]
        }
    }
}

/// Two started tasks of four and two days from the origin, so each bar has a progress quad.
fn scene(over: Option<&dyn OverBooked>) -> (Scene, Viewport) {
    let mut d = dates(2);
    d[0].ef = 4 * DAY;
    d[1] = TaskDates {
        es: 0,
        ef: 2 * DAY,
        ..d[1]
    };
    let tasks: Vec<_> = d.iter().map(|t| task(Actuals::Started(t.es))).collect();
    let mut v = Viewport::new(900.0, 240.0, 2);
    v.fit(0.0, 4.0 * DAY as f64);
    let backdrop = Backdrop {
        progress: Some(&tasks),
        data_date: Some(2 * DAY),
        over_booked: over,
        ..Backdrop::default()
    };
    let marks = RowMarks::default();
    let s = build_marked(
        &v,
        1.0,
        &[0, 1],
        &d,
        &Summaries::default(),
        marks,
        None,
        backdrop,
        &THEME,
    );
    (s, v)
}

/// The index and quad of each quad that tints a bar.
fn tints(s: &Scene) -> Vec<(usize, Rect)> {
    let extras = s.bar_extras.iter().map(|e| (e.1, s.rects[e.1]));
    extras.filter(|(_, r)| r.color[3] == TINT).collect()
}

#[test]
fn a_run_of_days_is_one_red_quad_over_those_days_of_the_body_under_the_progress() {
    let (s, v) = scene(Some(&Runs(1..3)));
    let [(at, quad)] = tints(&s)[..] else {
        panic!("one quad")
    };
    assert!(s.bar_rects[0].1 < at && at < s.bar_progress[0].1);
    let x = |day: f64| v.x_of(day * DAY as f64) as f32;
    assert!(
        (quad.pos[0] - x(1.0)).abs() <= 0.5 && (quad.pos[0] + quad.size[0] - x(3.0)).abs() <= 0.5
    );
    let body = s.rects[s.bar_rects[0].1];
    let (cut, _) = scene(Some(&Runs(3..9)));
    let [(_, past)] = tints(&cut)[..] else {
        panic!("one quad")
    };
    assert!(
        past.pos[0] + past.size[0] <= body.pos[0] + body.size[0] + 0.5,
        "cut at the bar"
    );
}

#[test]
fn a_bar_with_no_run_draws_as_before_and_a_run_adds_only_its_quad() {
    let (plain, _) = scene(None);
    assert_eq!(scene(Some(&Runs(0..0))).0, plain);
    assert!(
        tints(&scene(Some(&Runs(5..9))).0).is_empty(),
        "a run off the bar"
    );
    let (mut with, _) = scene(Some(&Runs(1..2)));
    with.rects.remove(tints(&with)[0].0);
    assert_eq!(with.rects, plain.rects);
}

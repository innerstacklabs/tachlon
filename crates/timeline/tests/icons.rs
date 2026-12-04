use engine::TaskDates;
use timeline::icons::Icon;
use timeline::labels::{self, Placement, Rows};
use timeline::{Scene, Summaries, Theme, Viewport, scene};

#[rustfmt::skip]
fn labelled(side: Placement, start: f64, icon: Option<Icon>) -> Scene {
    let (theme, summaries) = (Theme::light(), Summaries::new(1));
    let ef = if side == Placement::Inside { 100 } else { 10 };
    let dates = [TaskDates { es: 0, ef, ls: 0, lf: ef, float: 0, finished: false }];
    let mut v = Viewport::new(900.0, 240.0, 1);
    v.px_per_minute = 1.0;
    v.t0 = -start;
    let mut s = scene::build(&v, 2.0, &[0], &dates, &summaries, None, None, &theme);
    let rows = Rows { order: &[0], dates: &dates, summaries: &summaries, highlight: None, theme: &theme, terminal_reach: 11.0, position: Some(side), rings: &[] };
    labels::add_bar_labels(&mut s, &v, 2.0, rows, |_| "name", |_| icon, |_, _, _| 100.0);
    s
}

#[test]
fn each_icon_code_is_its_own_polygon() {
    let mut outputs = Vec::new();
    for (icon, radius) in Icon::ALL.into_iter().zip([-4.0, -5.0, -6.0, -7.0, -8.0]) {
        let mut s = Scene::default();
        let (pos, size, color, stroke) = ([0.0; 2], [11.0; 2], [1.0; 4], 0.0);
        s.rects.push(scene::Rect {
            pos,
            size,
            color,
            radius,
            stroke,
        });
        let out = scene::svg(&s);
        let points = out.split('"').nth(1).unwrap();
        assert_eq!(points.split_whitespace().count(), icon.points().len());
        let inside = |v: f32| (0.0..=1.0).contains(&v);
        assert!(
            icon.points().len() <= 16 && icon.points().iter().all(|&(x, y)| inside(x) && inside(y))
        );
        assert!(!outputs.contains(&out));
        outputs.push(out);
    }
}

#[test]
fn an_icon_sits_before_its_text_beside_each_side() {
    for (side, start) in [
        (Placement::Inside, 200.0),
        (Placement::Left, 78.0),
        (Placement::Right, 100.0),
    ] {
        let plain = labelled(side, start, None);
        let mut s = labelled(side, start, Some(Icon::Flag));
        let before = s.rects.len();
        labels::add_label_icons(&mut s);
        let label = &s.bar_labels[0];
        let moved = if side == Placement::Left {
            0.0
        } else {
            label.lead
        };
        assert_eq!(label.x, plain.bar_labels[0].x + moved);
        assert!(label.lead > label.px);
        assert_eq!(s.rects.len(), before + 1);
        let rect = s.rects.last().unwrap();
        assert_eq!(
            (rect.radius, rect.pos[0], rect.color),
            (-4.0, label.x - label.lead, label.color)
        );
        assert!(rect.pos[0] + rect.size[0] <= label.x);
    }
}

#[test]
fn an_icon_with_no_room_shows_neither_it_nor_the_text() {
    assert_eq!(labelled(Placement::Left, 64.0, None).bar_labels.len(), 1);
    let mut s = labelled(Placement::Left, 64.0, Some(Icon::Flag));
    let before = s.rects.len();
    labels::add_label_icons(&mut s);
    assert_eq!((s.bar_labels.len(), s.rects.len()), (0, before));
}

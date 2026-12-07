//! The workload pane (#331): under the chart, one row per resource and one cell per day or week on
//! the chart's own time axis, each cell with its booked percent and an over-booked one in the
//! critical fill. A frame draws the rows in view times the cells in view, never the tasks.

use crate::scene::{Label, Rect, Scene};
use crate::{Theme, Viewport};
use engine::DAY;

/// Font size of a name and a percent, CSS pixels.
const FONT_PX: f64 = 11.0;
/// Narrowest cell, CSS pixels, that carries its percent as text.
const LABEL_MIN_PX: f64 = 30.0;
/// Left edge of a resource's name, CSS pixels.
const NAME_X: f64 = 6.0;
/// Space around a name's backing, CSS pixels.
const NAME_PAD: f64 = 4.0;
/// Width of a character of a name as a share of its font size: an estimate for the backing.
const CHAR_EM: f64 = 0.6;
/// A cell wider than this is drawn one pixel smaller at its right and bottom, so its neighbors read apart.
const GAP_OVER_PX: f64 = 4.0;

/// What the pane draws, as the app keeps it: the booked percent of each resource by day or week
/// from the schedule origin.
#[derive(Debug, Default, PartialEq)]
pub struct PaneRows {
    /// A cell is an origin-aligned week; otherwise a day.
    pub weekly: bool,
    /// Days from the origin the cells cover: the last week cell may be short.
    pub days: i64,
    /// Each resource's name and its percent per cell, in name order.
    pub rows: Vec<(String, Vec<f64>)>,
}

/// One filled quad `(x0, y0, x1, y1)` in CSS pixels, snapped to physical pixels as the scene's own are.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the vertex type; a value on the canvas (under 2^24 physical pixels) keeps sub-pixel accuracy, and one far off the canvas is not seen"
)]
fn fill(scene: &mut Scene, dpr: f64, at: (f64, f64, f64, f64), color: [f32; 4]) {
    let (px0, py0) = ((at.0 * dpr).round(), (at.1 * dpr).round());
    let (px1, py1) = (
        (at.2 * dpr).round().max(px0 + 1.0),
        (at.3 * dpr).round().max(py0 + 1.0),
    );
    scene.rects.push(Rect {
        pos: [px0 as f32, py0 as f32],
        size: [(px1 - px0) as f32, (py1 - py0) as f32],
        color,
        radius: 0.0,
        stroke: 0.0,
    });
}

/// `text` between CSS x `span.0` and `span.1`, centered there or set at the left end, on the row
/// `(top, height)`; `color` is the theme's text when `None`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "f32 is the label type; a value on the canvas keeps sub-pixel accuracy"
)]
fn label(
    dpr: f64,
    text: String,
    span: (f64, f64),
    row: (f64, f64),
    look: (bool, Option<[f32; 4]>),
) -> Label {
    Label {
        text,
        x: (span.0 * dpr).round() as f32,
        y: ((row.0 + (row.1 - FONT_PX) / 2.0) * dpr).round() as f32,
        right: (span.1 * dpr).round() as f32,
        px: (FONT_PX * dpr) as f32,
        color: look.1,
        center: look.0,
    }
}

/// Draw the open pane: its background, then each resource row in view with a cell for each day or
/// week in view. Returns how many cells it drew; a closed pane draws nothing. `over` is the
/// capacity rule. The bar names the pane covers are dropped from the scene.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "row and cell numbers come from non-negative offsets over positive sizes, far under usize::MAX and 2^53"
)]
pub fn add_pane(
    scene: &mut Scene,
    v: &Viewport,
    dpr: f64,
    pane: &PaneRows,
    over: fn(f64) -> bool,
    theme: &Theme,
) -> usize {
    let height = v.pane_height();
    if height <= 0.0 {
        return 0;
    }
    let (top, rh) = (v.height - height, v.row_height);
    let cut = (top * dpr).round() as f32;
    scene.bar_labels.retain(|l| l.y + l.px <= cut);
    fill(scene, dpr, (0.0, top, v.width, v.height), theme.bg);
    fill(scene, dpr, (0.0, top, v.width, top + 1.0 / dpr), theme.rule);

    let scroll = (v.pane_scroll).clamp(0.0, (pane.rows.len() as f64 * rh - height).max(0.0));
    let rows = (scroll / rh).floor() as usize..((scroll + height) / rh).ceil() as usize;
    let step = if pane.weekly { 7 } else { 1 };
    let (left, right) = v.visible_time();
    let width = (step * DAY) as f64;
    let seen = (left / width).floor().max(0.0) as usize..(right / width).ceil().max(0.0) as usize;
    let mut drawn = 0;
    for (r, (name, cells)) in pane
        .rows
        .iter()
        .enumerate()
        .skip(rows.start)
        .take(rows.len())
    {
        let y0 = (top + r as f64 * rh - scroll).max(top);
        let y1 = (top + (r + 1) as f64 * rh - scroll).min(v.height);
        let whole = y1 - y0 >= rh - 1e-6;
        let span = seen.start..seen.end.min(cells.len());
        for (c, &percent) in cells.iter().enumerate().take(span.end).skip(span.start) {
            let first = c as i64 * step;
            let x0 = v.x_of((first * DAY) as f64);
            let x1 = v.x_of(((first + step).min(pane.days.max(first + 1)) * DAY) as f64);
            let g = if x1 - x0 > GAP_OVER_PX { 1.0 } else { 0.0 };
            let color = match percent {
                p if over(p) => theme.crit_fill,
                p if p > 0.0 => theme.bar_soft,
                _ => theme.band,
            };
            fill(scene, dpr, (x0, y0 + g, x1 - g, y1 - g), color);
            drawn += 1;
            if whole && percent > 0.0 && x1 - x0 >= LABEL_MIN_PX {
                let ink = over(percent).then_some(theme.bar_text);
                let text = format!("{percent:.0}%");
                scene
                    .labels
                    .push(label(dpr, text, (x0, x1), (y0, rh), (true, ink)));
            }
        }
        if whole {
            let end = NAME_X + name.chars().count() as f64 * FONT_PX * CHAR_EM;
            fill(
                scene,
                dpr,
                (NAME_X - NAME_PAD, y0, end + NAME_PAD, y1),
                theme.surface,
            );
            let name = label(dpr, name.clone(), (NAME_X, end), (y0, rh), (false, None));
            scene.labels.push(name);
        }
    }
    drawn
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::float_cmp,
        reason = "test code: Dave 2026-11-06, looser rules for tests"
    )]

    use super::*;

    const THEME: Theme = Theme::light();

    fn is_over(percent: f64) -> bool {
        percent > 100.0
    }

    /// 1000 x 400 pixels across ten days from the origin, the pane open or not.
    fn viewport(open: bool) -> Viewport {
        let mut v = Viewport::new(1000.0, 400.0, 10);
        v.px_per_minute = 1000.0 / (10.0 * DAY as f64);
        v.pane_open = open;
        v
    }

    fn rows() -> PaneRows {
        let mut crew = vec![50.0; 10];
        crew[2] = 150.0;
        PaneRows {
            weekly: false,
            days: 10,
            rows: vec![("Crew".into(), crew), ("Ops".into(), vec![0.0; 10])],
        }
    }

    fn count(scene: &Scene, color: [f32; 4]) -> usize {
        scene.rects.iter().filter(|r| r.color == color).count()
    }

    fn draw(v: &Viewport, pane: &PaneRows) -> (Scene, usize) {
        let mut scene = Scene::default();
        let drawn = add_pane(&mut scene, v, 1.0, pane, is_over, &THEME);
        (scene, drawn)
    }

    #[test]
    fn a_closed_pane_draws_nothing() {
        let (scene, drawn) = draw(&viewport(false), &rows());
        assert_eq!((drawn, scene), (0, Scene::default()));
    }

    #[test]
    fn an_open_pane_draws_a_cell_per_visible_resource_and_day() {
        let v = viewport(true);
        let (scene, drawn) = draw(&v, &rows());
        assert_eq!(drawn, 2 * 10);
        assert_eq!(
            count(&scene, THEME.crit_fill),
            1,
            "only the 150% cell is tinted"
        );
        assert_eq!(count(&scene, THEME.bar_soft), 9, "the rest of Crew's days");
        assert_eq!(count(&scene, THEME.band), 10, "Ops books nothing");
        let texts: Vec<_> = scene.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"150%") && texts.contains(&"Crew") && texts.contains(&"Ops"));
        let top = (v.height - v.pane_height()) as f32;
        assert_eq!(scene.rects[0].pos[1], top, "the pane sits under the chart");
    }

    #[test]
    fn only_the_cells_in_view_are_drawn() {
        let mut v = viewport(true);
        v.t0 = 4.0 * DAY as f64;
        assert_eq!(draw(&v, &rows()).1, 2 * 6);
    }

    #[test]
    fn a_week_cell_spans_seven_days() {
        let pane = PaneRows {
            weekly: true,
            days: 10,
            rows: vec![("Crew".into(), vec![50.0, 150.0])],
        };
        let v = viewport(true);
        let (scene, drawn) = draw(&v, &pane);
        assert_eq!(drawn, 2);
        let cell = scene.rects.iter().find(|r| r.color == THEME.crit_fill);
        let week = v.x_of(7.0 * DAY as f64) as f32;
        assert_eq!(
            cell.map(|c| c.pos[0]),
            Some(week),
            "the second cell starts at day 7"
        );
    }

    #[test]
    fn the_pane_scrolls_over_its_own_rows() {
        let mut v = viewport(true);
        v.pane_content = 8;
        v.pane_scroll_by(1000.0);
        assert_eq!(v.pane_scroll, 8.0 * v.row_height - v.pane_height());
        v.pane_scroll_by(-1000.0);
        assert_eq!(v.pane_scroll, 0.0);
    }

    #[test]
    fn a_fully_visible_row_keeps_its_labels_under_fractional_scroll() {
        let mut v = viewport(true);
        v.height = 600.0;
        v.pane_scroll = 1.2;
        let pane = PaneRows {
            weekly: false,
            days: 10,
            rows: (0..6)
                .map(|i| {
                    (
                        format!("Crew {i}"),
                        vec![if i == 1 { 75.0 } else { 50.0 }; 10],
                    )
                })
                .collect(),
        };
        let (scene, _) = draw(&v, &pane);
        let texts: Vec<_> = scene.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"Crew 1"), "row 1 keeps its name");
        assert!(texts.contains(&"75%"), "row 1 keeps its percent labels");
    }
}

//! The workload pane's rows (#331): a resource's booked percent per day or week from the origin,
//! summed only while the pane is open and kept for the `(revision, stamp)` they were made at, so a
//! frame reads them and a frame with no edit since pays for no pass. Closed, the session holds none.

use super::{By, MAX_RANGE_DAYS};
use crate::Session;
use engine::DAY;
use std::sync::{Arc, Mutex, PoisonError};
use timeline::Timeline;
use timeline::workload::PaneRows;

type Kept = ((u32, u32), Arc<PaneRows>);

/// Whether the pane is open, by day or week, and the rows kept with the key they were made at.
#[derive(Debug, Default)]
pub(crate) struct Pane {
    by: Option<By>,
    kept: Mutex<Option<Kept>>,
}

impl Session {
    /// Open the workload pane with a cell per `by`, or close it with `None`. Opening sums once, now;
    /// closing drops the rows. The pane takes its height off the chart (`Viewport::pane_height`).
    pub fn set_workload_pane(&mut self, by: Option<By>) {
        self.workload_pane = Pane {
            by,
            kept: Mutex::default(),
        };
        let v = &mut self.timeline.viewport;
        (v.pane_open, v.pane_scroll, v.pane_content) = (by.is_some(), 0.0, 0);
        v.scroll_y = v.scroll_y.clamp(0.0, v.max_scroll());
        self.refresh_pane_content();
    }

    /// Bring the wheel's bound on the pane's scroll up to the rows as of now, so rows an edit added
    /// while the pane is open can be scrolled to. A closed pane costs this one check, and the read
    /// is the kept rows unless an edit has happened since.
    pub(crate) fn refresh_pane_content(&mut self) {
        if let Some(pane) = self.workload_pane_rows() {
            self.timeline.viewport.pane_content = pane.rows.len();
        }
    }

    /// Draw the open pane under the chart into the draw list: the last thing a frame draws, over the bars.
    /// A frame with no edit since the rows were kept reads them; a closed pane costs this one check.
    pub(crate) fn add_workload_pane(&self, scene: &mut timeline::Scene) {
        if let Some(rows) = self.workload_pane_rows() {
            let Timeline { viewport, dpr, .. } = self.timeline();
            let over = super::is_over;
            timeline::workload::add_pane(scene, viewport, *dpr, &rows, over, self.theme());
        }
    }

    /// How the pane's cells are cut, or `None` while it is closed.
    #[must_use]
    pub fn workload_pane(&self) -> Option<By> {
        self.workload_pane.by
    }

    /// The pane's rows as of the last change, or `None` while it is closed. During a bar drag, which
    /// makes a new solution every frame, a frame reads what was last kept; at the release the key
    /// has moved on and the read is exact.
    pub(crate) fn workload_pane_rows(&self) -> Option<Arc<PaneRows>> {
        let by = self.workload_pane.by?;
        let key = (self.revision(), self.stamp());
        let mut kept = (self.workload_pane.kept.lock()).unwrap_or_else(PoisonError::into_inner);
        match &*kept {
            Some((at, rows)) if *at == key || self.drag_started() => Some(Arc::clone(rows)),
            _ => {
                let rows = Arc::new(self.pane_rows(by));
                *kept = Some((key, Arc::clone(&rows)));
                Some(rows)
            }
        }
    }

    /// One pass over the sums of [`Session::workload`] from the origin to the last finish, at most
    /// [`MAX_RANGE_DAYS`] days.
    fn pane_rows(&self, by: By) -> PaneRows {
        let last = |ef: i64| (ef - 1).div_euclid(DAY) + 1;
        let ends = self.solution().dates.iter().map(|d| last(d.ef));
        let days = ends.max().unwrap_or(0).clamp(0, MAX_RANGE_DAYS);
        PaneRows {
            weekly: by == By::Week,
            days,
            rows: self.workload(by, 0, days).into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assigned, meta::TaskMeta};
    use engine::{Calendar, Schedule, Task, TaskId};

    /// Two one-day tasks on the same Monday, both booking `Crew`: 60% and 50%.
    fn open_session() -> Session {
        let mut schedule = Schedule::new();
        let week = std::array::from_fn(|d| vec![(480_u16, 1020_u16); usize::from(d < 5)]);
        let calendar = schedule.add_calendar(Calendar::new(week, &[]).unwrap());
        for _ in 0..2 {
            let task = Task {
                duration: 540,
                calendar,
                snet: None,
                limit: engine::Limit::default(),
                deleted: false,
                actual_start: None,
                actual_finish: None,
                remaining: None,
            };
            schedule.add_task(task).unwrap();
        }
        let solution = schedule.compute().unwrap();
        let order = timeline::order_by_start(&solution.dates);
        let crew = |units| {
            vec![Assigned {
                name: "Crew".into(),
                units,
            }]
        };
        Session::new(
            schedule,
            solution,
            Timeline::new(order, 1200.0, 600.0, 1.0),
            vec![TaskMeta::default(); 2],
            || 0.0,
        )
        .with_assignments(vec![crew(60), crew(50)])
    }

    fn kept(s: &Session) -> bool {
        s.workload_pane.kept.lock().unwrap().is_some()
    }

    #[test]
    fn the_rows_are_summed_on_open_and_not_while_closed() {
        let mut s = open_session();
        assert!(s.workload_pane_rows().is_none() && !kept(&s));
        s.set_workload_pane(Some(By::Day));
        assert!(kept(&s), "opening sums once");
        let rows = s.workload_pane_rows().unwrap();
        assert_eq!(rows.rows[0].0, "Crew");
        assert_eq!(rows.rows[0].1[0], 110.0);
        assert!(Arc::ptr_eq(&rows, &s.workload_pane_rows().unwrap()));
        s.set_workload_pane(None);
        assert!(
            s.workload_pane_rows().is_none() && !kept(&s),
            "closing drops them"
        );
        assert!(!s.timeline().viewport.pane_open);
    }

    #[test]
    fn an_edit_while_open_makes_new_rows_at_the_next_read() {
        let mut s = open_session();
        s.set_workload_pane(Some(By::Week));
        let before = s.workload_pane_rows().unwrap();
        s.set_resources_text(TaskId(1), "Crew [30%]").unwrap();
        let after = s.workload_pane_rows().unwrap();
        assert!(!Arc::ptr_eq(&before, &after));
        assert!(after.weekly && (after.rows[0].1[0] - 90.0).abs() < 1e-9);
    }

    #[test]
    fn the_pane_scrolls_to_resources_added_while_it_is_open() {
        let mut s = open_session();
        s.set_workload_pane(Some(By::Day));
        s.set_resources_text(TaskId(1), "A, B, C, D, E, F, G, H, I")
            .unwrap();
        let y = s.timeline().viewport.height - 1.0;
        s.wheel(10.0, y, 0.0, 10_000.0, false);
        let v = &s.timeline().viewport;
        let rows = s.workload_pane_rows().unwrap().rows.len();
        assert_eq!(rows, 10);
        #[expect(clippy::cast_precision_loss, reason = "ten rows")]
        let last = rows as f64 * v.row_height - v.pane_height();
        assert!(last > 0.0 && (v.pane_scroll - last).abs() < 1e-9);
    }

    #[test]
    fn a_closed_pane_leaves_the_frame_as_it_was() {
        let mut s = open_session();
        let draw = |s: &Session| s.frame_scene(|_, _, _| 10.0);
        let plain = draw(&s);
        s.set_workload_pane(Some(By::Day));
        let open = draw(&s);
        assert!(open.rects.len() > plain.rects.len());
        s.set_workload_pane(None);
        assert_eq!(draw(&s), plain);
    }
}

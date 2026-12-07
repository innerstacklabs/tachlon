//! Booked resource percentages on each task's working calendar.

use crate::Session;
use engine::{CalendarId, DAY, TaskId, WEEK};
use std::collections::{BTreeMap, HashMap};

pub(crate) mod over_booked;
pub(crate) mod pane;

/// The width of one workload cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// One origin-relative day.
    Day,
    /// One origin-aligned Monday through Sunday week.
    Week,
}

/// The largest date window accepted by the workload query.
pub const MAX_RANGE_DAYS: i64 = 3_660;

/// Whether booked percent strictly exceeds the resource's capacity.
#[must_use]
pub fn is_over(percent: f64) -> bool {
    percent > f64::from(crate::resources::FULL_UNITS)
}

impl Session {
    /// Read resource rows and their booked percentages for `[from, to)`.
    /// Takes day or week cells and real YYYY-MM-DD dates, at most 3,660 days apart.
    ///
    /// # Errors
    /// The reason, as a sentence, for a `by` that is not `day` or `week`, a date that is not a real
    /// `YYYY-MM-DD`, a `to` not after `from`, or a range over [`MAX_RANGE_DAYS`].
    pub fn workload_query(
        &self,
        by: &str,
        from: &str,
        to: &str,
    ) -> Result<BTreeMap<String, Vec<f64>>, String> {
        let by = match by {
            "day" => By::Day,
            "week" => By::Week,
            _ => return Err("by is day or week".into()),
        };
        let day = |text: &str, field: &str| {
            text.is_ascii()
                .then(|| self.parse_lookahead_day(text))
                .flatten()
                .map(|t| t.div_euclid(DAY))
                .ok_or_else(|| format!("{field} is not a date"))
        };
        let (from, to) = (day(from, "from")?, day(to, "to")?);
        if to <= from {
            return Err("to is not after from".into());
        }
        if to - from > MAX_RANGE_DAYS {
            return Err(format!("the range is over {MAX_RANGE_DAYS} days"));
        }
        Ok(self.workload(by, from, to))
    }

    /// Sum booked percentages by resource in `from_day..to_day`, relative to the origin Monday.
    /// Only live leaves with positive-length spans count, on their own calendar's working days.
    /// Week cells average their in-range days, including unbooked days before the origin.
    /// Empty or reversed ranges and resources with no counting assignment produce no entries.
    #[must_use]
    pub fn workload(&self, by: By, from_day: i64, to_day: i64) -> BTreeMap<String, Vec<f64>> {
        let mut totals = BTreeMap::new();
        let n = to_day
            .checked_sub(from_day)
            .and_then(|n| usize::try_from(n).ok());
        let Some(n) = n.filter(|&n| n > 0) else {
            return totals;
        };
        let mut changes: HashMap<(String, CalendarId), Vec<f64>> = HashMap::new();
        let mut working: HashMap<CalendarId, Vec<bool>> = HashMap::new();
        for (id, task) in (0_u32..).zip(self.schedule().tasks()) {
            let id = TaskId(id);
            if !self.is_live(id) || self.outline().is_some_and(|o| o.is_summary(id)) {
                continue;
            }
            let dates = self.solution().get(id);
            if dates.ef <= dates.es {
                continue;
            }
            let first = dates.es.div_euclid(DAY).max(from_day).max(0);
            let end = ((dates.ef - 1).div_euclid(DAY) + 1).min(to_day);
            if first >= end {
                continue;
            }
            let (Ok(first), Ok(end)) = (
                usize::try_from(first - from_day),
                usize::try_from(end - from_day),
            ) else {
                continue;
            };
            for a in self.resources(id).iter().filter(|a| a.units > 0) {
                working.entry(task.calendar).or_insert_with(|| {
                    let calendar = self.schedule().calendar_of(id);
                    (from_day..to_day)
                        .map(|d| d >= 0 && calendar.working_between(d * DAY, (d + 1) * DAY) > 0)
                        .collect()
                });
                let delta = changes
                    .entry((a.name.clone(), task.calendar))
                    .or_insert_with(|| vec![0.0; n + 1]);
                delta[first] += f64::from(a.units);
                delta[end] -= f64::from(a.units);
            }
        }
        for ((name, calendar), delta) in changes {
            let mut booked = 0.0;
            let days = totals.entry(name).or_insert_with(|| vec![0.0; n]);
            for (i, (&change, &works)) in delta.iter().zip(&working[&calendar]).enumerate() {
                booked += change;
                if works && booked > 0.0 {
                    days[i] += booked;
                }
            }
        }
        totals.retain(|_, days| days.iter().any(|&booked| booked > 0.0));
        if by == By::Week {
            for days in totals.values_mut() {
                let mut weeks = Vec::new();
                let (mut sum, mut count) = (0.0, 0_u32);
                for (day, booked) in (from_day..to_day).zip(days.iter()) {
                    sum += booked;
                    count += 1;
                    if (day + 1).rem_euclid(WEEK / DAY) == 0 || day == to_day - 1 {
                        weeks.push(sum / f64::from(count));
                        (sum, count) = (0.0, 0);
                    }
                }
                *days = weeks;
            }
        }
        totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assigned, meta::TaskMeta};
    use engine::{Calendar, Schedule, Task};
    use timeline::Timeline;

    fn session(calendars: &[usize], tasks: &[(i64, usize, Vec<Assigned>)]) -> Session {
        session_working(calendars, (480, 1020), tasks)
    }

    fn session_working(
        calendars: &[usize],
        period: (u16, u16),
        tasks: &[(i64, usize, Vec<Assigned>)],
    ) -> Session {
        let mut schedule = Schedule::new();
        let mut ids = Vec::new();
        for &days in calendars {
            let week = std::array::from_fn(|d| vec![period; usize::from(d < days)]);
            ids.push(schedule.add_calendar(Calendar::new(week, &[]).unwrap()));
        }
        for &(duration, calendar, _) in tasks {
            let task = Task {
                duration,
                calendar: ids[calendar],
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
        Session::new(
            schedule,
            solution,
            Timeline::new(order, 1200.0, 600.0, 1.0),
            vec![TaskMeta::default(); tasks.len()],
            || 0.0,
        )
        .with_assignments(tasks.iter().map(|t| t.2.clone()).collect())
    }

    #[test]
    fn capacity_is_strict() {
        assert!(is_over(150.0));
        assert!(is_over(100.000_000_1));
        assert!(!is_over(100.0));
        assert!(!is_over(99.9));
    }

    #[test]
    fn query_marks_over_capacity_days() {
        let a = |units| Assigned {
            name: "Crew".into(),
            units,
        };
        let s = session(&[5], &[(2 * 540, 0, vec![a(100)]), (540, 0, vec![a(50)])]);
        let rows = s.workload_query("day", "2026-01-05", "2026-01-07").unwrap();
        assert_eq!(rows, BTreeMap::from([("Crew".into(), vec![150.0, 100.0])]));
        assert_eq!(
            rows["Crew"]
                .iter()
                .copied()
                .map(is_over)
                .collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn queries_refuse_invalid_input_and_cap_the_range() {
        let s = session(&[5], &[]);
        for (by, from, to, problem) in [
            ("month", "2026-01-05", "2026-01-06", "by"),
            ("day", "not a date", "2026-01-06", "from"),
            ("day", "2026-01-05", "2026-02-30", "to"),
            ("day", "2026-01-05", "2026-01-05", "to is not after from"),
            ("day", "2026-01-06", "2026-01-05", "to is not after from"),
        ] {
            assert!(
                s.workload_query(by, from, to)
                    .unwrap_err()
                    .contains(problem)
            );
        }
        let last = s.origin().day_text(MAX_RANGE_DAYS * DAY);
        let beyond = s.origin().day_text((MAX_RANGE_DAYS + 1) * DAY);
        assert!(
            s.workload_query("day", "2026-01-05", &last)
                .unwrap()
                .is_empty()
        );
        assert!(
            s.workload_query("day", "2026-01-05", &beyond)
                .unwrap_err()
                .contains("3660")
        );
    }

    #[test]
    fn weekdays_and_clipped_days() {
        let a = Assigned {
            name: "Crew".into(),
            units: 50,
        };
        let s = session(&[5], &[(5 * 540, 0, vec![a])]);
        let full = s.workload(By::Day, 0, 7);
        assert_eq!(full["Crew"], [50.0, 50.0, 50.0, 50.0, 50.0, 0.0, 0.0]);
        assert_eq!(s.workload(By::Day, 2, 4)["Crew"], full["Crew"][2..4]);
        assert_eq!(s.workload(By::Day, -2, 1)["Crew"], [0.0, 0.0, 50.0]);
        for (from, to) in [(5, 7), (7, 9), (-2, 0), (2, 2), (4, 2)] {
            assert!(s.workload(By::Day, from, to).is_empty());
        }
    }

    #[test]
    fn overlapping_assignments_add() {
        let a = |units| Assigned {
            name: "Crew".into(),
            units,
        };
        let s = session(&[5], &[(3 * 540, 0, vec![a(100)]), (540, 0, vec![a(50)])]);
        let days = s.workload(By::Day, 0, 4);
        assert_eq!(days["Crew"], [150.0, 100.0, 100.0, 0.0]);
    }

    #[test]
    fn weeks_average_only_in_range_days() {
        let a = Assigned {
            name: "Crew".into(),
            units: 70,
        };
        let s = session(&[5], &[(5 * 540, 0, vec![a])]);
        assert_eq!(s.workload(By::Week, 0, 7)["Crew"], [50.0]);
        assert_eq!(s.workload(By::Week, 2, 4)["Crew"], [70.0]);
        assert_eq!(s.workload(By::Week, -1, 8)["Crew"], [0.0, 50.0, 0.0]);
        assert!((s.workload(By::Week, 3, 6)["Crew"][0] - 140.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn each_calendar_controls_its_own_days() {
        let a = |units| Assigned {
            name: "Crew".into(),
            units,
        };
        let tasks = [(7 * 540, 0, vec![a(50)]), (9 * 540, 1, vec![a(100)])];
        let s = session(&[5, 7], &tasks);
        let days = s.workload(By::Day, 4, 10);
        assert_eq!(days["Crew"], [150.0, 100.0, 100.0, 150.0, 150.0, 0.0]);
    }

    #[test]
    fn a_task_ending_at_midnight_does_not_count_the_next_day() {
        let a = Assigned {
            name: "Crew".into(),
            units: 100,
        };
        let s = session_working(&[7], (0, 1440), &[(1440, 0, vec![a])]);
        assert_eq!(s.workload(By::Day, 0, 3)["Crew"], [100.0, 0.0, 0.0]);
    }

    #[test]
    fn no_resources_or_milestones_add_nothing() {
        let s = session(&[5], &[(540, 0, vec![])]);
        assert!(s.workload(By::Day, 0, 7).is_empty());
        let a = Assigned {
            name: "Crew".into(),
            units: 100,
        };
        let s = session(&[5], &[(0, 0, vec![a])]);
        assert!(s.workload(By::Day, 0, 7).is_empty());
    }

    fn crew(name: &str, units: u16) -> Vec<Assigned> {
        vec![Assigned {
            name: name.into(),
            units,
        }]
    }

    fn over(s: &Session, task: u32) -> Vec<(i64, f64)> {
        let days = s.over_booked_days(TaskId(task));
        days.iter().map(|d| (d.day, d.percent)).collect()
    }

    fn lines(s: &Session, task: u32) -> Vec<String> {
        s.task_details(task).unwrap().over_booked
    }

    #[test]
    fn a_task_is_over_booked_past_100_percent_only_on_days_it_works() {
        let s = session(&[5], &[(540, 0, crew("B", 100)), (540, 0, crew("B", 50))]);
        assert_eq!(over(&s, 0), [(0, 150.0)]);
        let s = session(&[5], &[(540, 0, crew("B", 60)), (540, 0, crew("B", 40))]);
        assert!(over(&s, 0).is_empty(), "exactly at capacity is not over");
        let (all, half) = (crew("B", 100), crew("B", 50));
        let tasks = [
            (14 * 540, 1, all),
            (14 * 540, 1, half.clone()),
            (7 * 540, 0, half),
        ];
        let s = session(&[5, 7], &tasks);
        assert_eq!(
            over(&s, 0)[5],
            (5, 150.0),
            "a seven-day task works the weekend"
        );
        let days: Vec<i64> = over(&s, 2).iter().map(|d| d.0).collect();
        assert_eq!(
            days,
            [0, 1, 2, 3, 4, 7, 8],
            "not the weekend of a five-day task"
        );
    }

    #[test]
    fn the_card_names_each_over_booked_resource_with_its_first_day_and_run() {
        let two = [crew("B", 100), crew("C", 100)].concat();
        let tasks = [
            (3 * 540, 0, two),
            (3 * 540, 0, crew("B", 50)),
            (540, 0, crew("C", 20)),
            (540, 0, vec![]),
        ];
        let s = session(&[5], &tasks);
        assert_eq!(
            lines(&s, 0),
            ["B 150% on Jan 5 to Jan 7", "C 120% on Jan 5"]
        );
        assert_eq!(lines(&s, 1), ["B 150% on Jan 5 to Jan 7"]);
        assert_eq!(lines(&s, 3), Vec::<String>::new());
        let tasks = [(7 * 540, 0, crew("B", 100)), (7 * 540, 0, crew("B", 50))];
        let s = session(&[5], &tasks);
        assert_eq!(
            lines(&s, 0),
            ["B 150% on Jan 5 to Jan 13"],
            "a weekend keeps the run"
        );
    }

    #[test]
    fn the_days_are_kept_until_an_edit_and_follow_it() {
        let mut s = session(&[5], &[(540, 0, crew("B", 60)), (540, 0, crew("B", 50))]);
        let first = s.over_booked_found();
        assert!(std::sync::Arc::ptr_eq(&first, &s.over_booked_found()));
        s.set_resources_text(TaskId(1), "B [30%]").unwrap();
        assert!(over(&s, 0).is_empty() && over(&s, 1).is_empty());
        s.undo().unwrap();
        assert_eq!(over(&s, 1), [(0, 110.0)]);
    }

    #[test]
    fn the_session_gives_the_scene_the_joined_runs_of_all_a_tasks_resources() {
        let two = [crew("B", 100), crew("C", 100)].concat();
        let tasks = [
            (7 * 540, 0, two),
            (7 * 540, 0, crew("B", 50)),
            (2 * 540, 0, crew("C", 50)),
            (540, 0, crew("D", 100)),
        ];
        let s = session(&[5], &tasks);
        let asked = s
            .backdrop()
            .over_booked
            .expect("the backdrop asks the session");
        let runs = |task| {
            let mut runs = Vec::new();
            asked.over_booked(task, &mut |run| runs.push(run));
            runs
        };
        assert_eq!(
            runs(0),
            [0..5, 7..9],
            "B over on 7 days, C on 2 of them: sorted, joined, the weekend kept"
        );
        assert_eq!(runs(2), vec![0..2]);
        assert!(
            runs(3).is_empty(),
            "a task whose resource is at capacity has none"
        );
    }
}

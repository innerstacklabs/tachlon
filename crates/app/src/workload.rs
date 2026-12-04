//! Booked resource percentages on each task's working calendar.

use crate::Session;
use engine::{CalendarId, DAY, TaskId, WEEK};
use std::collections::{BTreeMap, HashMap};

/// The width of one workload cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// One origin-relative day.
    Day,
    /// One origin-aligned Monday through Sunday week.
    Week,
}

/// The largest date window accepted by the workload JSON query.
pub const MAX_RANGE_DAYS: i64 = 3_660;

/// Whether booked percent strictly exceeds the resource's capacity.
#[must_use]
pub fn is_over(percent: f64) -> bool {
    percent > f64::from(crate::resources::FULL_UNITS)
}

impl Session {
    /// Read resource rows and their percent/over cells as JSON for `[from, to)`.
    /// Takes day or week cells and real YYYY-MM-DD dates, at most 3,660 days apart.
    ///
    /// # Errors
    /// The reason, as a sentence, for a `by` that is not `day` or `week`, a date that is not a real
    /// `YYYY-MM-DD`, a `to` not after `from`, or a range over [`MAX_RANGE_DAYS`].
    pub fn workload_json(&self, by: &str, from: &str, to: &str) -> Result<String, String> {
        let by = match by {
            "day" => By::Day,
            "week" => By::Week,
            _ => return Err("by must be \"day\" or \"week\"".into()),
        };
        let day = |text: &str, field: &str| {
            text.is_ascii()
                .then(|| self.parse_lookahead_day(text))
                .flatten()
                .map(|t| t.div_euclid(DAY))
                .ok_or_else(|| format!("{field} must be a real YYYY-MM-DD date"))
        };
        let (from, to) = (day(from, "from")?, day(to, "to")?);
        if to <= from {
            return Err("to must be after from".into());
        }
        if to - from > MAX_RANGE_DAYS {
            return Err(format!(
                "workload range must be at most {MAX_RANGE_DAYS} days"
            ));
        }
        let rows = self
            .workload(by, from, to)
            .into_iter()
            .map(|(name, cells)| {
                let cells = cells
                    .into_iter()
                    .map(|percent| {
                        format!(r#"{{"percent":{percent},"over":{}}}"#, is_over(percent))
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    r#"{{"resource":{},"cells":[{cells}]}}"#,
                    crate::json::quote(&name)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        Ok(format!("[{rows}]"))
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
    fn json_marks_over_capacity_days() {
        let a = |units| Assigned {
            name: "Crew".into(),
            units,
        };
        let s = session(&[5], &[(2 * 540, 0, vec![a(100)]), (540, 0, vec![a(50)])]);
        assert_eq!(
            s.workload_json("day", "2026-01-05", "2026-01-07").unwrap(),
            r#"[{"resource":"Crew","cells":[{"percent":150,"over":true},{"percent":100,"over":false}]}]"#
        );
    }

    #[test]
    fn json_refuses_invalid_queries_and_caps_the_range() {
        let s = session(&[5], &[]);
        for (by, from, to, problem) in [
            ("month", "2026-01-05", "2026-01-06", "by"),
            ("day", "not a date", "2026-01-06", "from"),
            ("day", "2026-01-05", "2026-02-30", "to"),
            ("day", "2026-01-05", "2026-01-05", "to must be after from"),
            ("day", "2026-01-06", "2026-01-05", "to must be after from"),
        ] {
            assert!(s.workload_json(by, from, to).unwrap_err().contains(problem));
        }
        let last = s.origin().day_text(MAX_RANGE_DAYS * DAY);
        let beyond = s.origin().day_text((MAX_RANGE_DAYS + 1) * DAY);
        assert_eq!(s.workload_json("day", "2026-01-05", &last).unwrap(), "[]");
        assert!(
            s.workload_json("day", "2026-01-05", &beyond)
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
}

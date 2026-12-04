//! What a record of an update says of a task's actual dates and remaining work.

use super::{Progress, UpdateError, Values};
use crate::{
    Assigned, Session,
    document::{json_read::Value, read_resources},
    edit::EditError,
    host::read::read_duration,
};
use engine::{Task, TaskId, UnstartedRemaining};

impl Progress {
    pub(super) fn of(task: &Task) -> Self {
        Self {
            start: task.actual_start,
            finish: task.actual_finish,
            remaining: task.remaining,
        }
    }

    /// `self` as a record naming the members `said` leaves it, and whether that record gives `progress` beside an
    /// actual start that is a date and no actual finish: the percent then sets the remaining work against that
    /// start, so a finish and a remaining the task held are dropped.
    pub(super) fn beside_start_in(self, said: &[&str]) -> (Self, bool) {
        let named = |member| said.contains(&member);
        let beside = self.start.is_some()
            && named("progress")
            && named("actualStart")
            && !named("actualFinish");
        let dropped = Self {
            finish: None,
            remaining: None,
            ..self
        };
        (if beside { dropped } else { self }, beside)
    }

    /// `self`, worked out from a typed `percent`, as read beside an actual start: no finish (`100` leaves the
    /// task started with no remaining work), and no remaining work for `0` or a zero `duration`.
    pub(super) fn beside_start(self, percent: u8, duration: i64) -> Self {
        let none = percent == 0 || duration == 0;
        Self {
            finish: None,
            remaining: self.remaining.filter(|_| !none),
            ..self
        }
    }
}

/// The list `value` gives as a document reads it (the reader of decision 0010), or `badValue` naming its path from `resources` on.
pub(super) fn resources_of(at: usize, value: &Value) -> Result<Vec<Assigned>, UpdateError> {
    read_resources(value).map_err(|path| UpdateError::new("badValue", Some(at), Some(&path)))
}

/// An opaque color from `"#rrggbb"`, hex digits in either case, as a document reads one.
fn opaque(text: &str) -> Option<[u8; 4]> {
    let hex = (text.strip_prefix('#'))
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    let byte = |i: usize| u8::from_str_radix(hex?.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?, 255])
}

impl Values {
    /// Read `color` ("#rrggbb"), `label` (text) or `icon` (a known name), `null` for none; `None` means invalid.
    pub(super) fn read_look(&mut self, name: &str, value: &Value) -> Option<()> {
        match (name, value) {
            ("icon", Value::Null) => self.icon = None,
            ("icon", text) => self.icon = Some(timeline::icons::Icon::from_name(text.as_str()?)?),
            ("label", Value::Null) => self.label = None,
            ("label", text) => self.label = Some(text.as_str()?.to_owned()),
            (_, Value::Null) => self.color = None,
            (_, text) => self.color = Some(opaque(text.as_str()?)?),
        }
        Some(())
    }

    /// The first changed look member, in color, label, icon order; no undo step holds these values.
    pub(super) fn look_changed(&self, old: &Values) -> Option<&'static str> {
        if self.color != old.color {
            return Some("color");
        }
        let icon = (self.icon != old.icon).then_some("icon");
        (self.label != old.label).then_some("label").or(icon)
    }
}

impl Session {
    /// What `task` holds of the values an update sets, and no progress.
    pub(super) fn values_of(&self, task: TaskId) -> Values {
        let current = &self.schedule.tasks()[task.0 as usize];
        let meta = &self.meta[task.0 as usize];
        Values {
            duration: current.duration,
            snet: current.snet,
            limit: current.limit,
            name: meta.name.clone(),
            resources: self.resources(task).to_vec(),
            color: meta.color,
            label: meta.label.clone(),
            icon: meta.icon,
            progress: None,
            percent: None,
        }
    }

    /// Set the member `name` of `given`, `actualStart`, `actualFinish` or `remaining`, to what `value` says
    /// (`null` for none), or `None` when `value` is not one.
    pub(super) fn read_actual(
        &self,
        task: TaskId,
        name: &str,
        value: &Value,
        given: &mut Progress,
    ) -> Option<()> {
        let null = matches!(value, Value::Null);
        let date = || {
            (null)
                .then_some(None)
                .or_else(|| (self.read_limit(task, value, name == "actualFinish")).map(Some))
        };
        let minutes = || read_duration(value).map(Some).or(null.then_some(None));
        match name {
            "remaining" => given.remaining = minutes()?,
            "actualFinish" => given.finish = date()?,
            _ => given.start = date()?,
        }
        Some(())
    }

    /// Refuse the actuals `given` that record `at` sets on `task`, with a `remaining` beside `progress` (the
    /// record `said` the members it names), a finish before the start, a finish or remaining with no start (a remaining alone is read when the
    /// schedule's `unstartedRemaining` is on), or a date after the data date, as `validate` and a typed actual do.
    pub(super) fn check_actuals(
        &self,
        at: usize,
        task: TaskId,
        given: Progress,
        said: &[&str],
    ) -> Result<(), UpdateError> {
        let refuse = |kind, member| Err(UpdateError::new(kind, Some(at), Some(member)));
        let unstarted = self.schedule.options().unstarted_remaining == UnstartedRemaining::On;
        let lone = (given.finish.map(|_| "actualFinish"))
            .or(given.remaining.filter(|_| !unstarted).map(|_| "remaining"));
        match (given.start, given.finish, lone) {
            _ if said.contains(&"progress") && said.contains(&"remaining") => {
                return refuse("badValue", "progress");
            }
            (Some(start), Some(finish), _) if finish < start => {
                return refuse(EditError::FinishBeforeStart.kind(), "actualFinish");
            }
            (None, _, Some(member)) => {
                let cleared = said.contains(&"actualStart");
                return refuse("badValue", if cleared { "actualStart" } else { member });
            }
            _ => {}
        }
        for (member, start, finish) in [
            ("actualStart", given.start, None),
            ("actualFinish", None, given.finish),
        ] {
            let late = self.check_actuals_not_after_data_date(task, start, finish);
            late.or_else(|error| refuse(error.kind(), member))?;
        }
        Ok(())
    }
}

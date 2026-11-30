//! A host's baseline as dates by key (tl#2086): made the baseline a person could set, so the bars, columns and hover card read it.

use super::update::UpdateError;
use crate::Session;
use crate::baseline::{Baseline, BaselineTask};
use crate::document::json_read::{Value, parse};
use crate::edit::{Edit, EditError};
use engine::Instant;
use std::sync::Arc;

/// Why [`Session::set_baseline_records`] set nothing: a record it could not read, or the edit's own refusal.
#[derive(Debug)]
pub enum BaselineRecordsError {
    Record(UpdateError),
    Edit(EditError),
}

impl Session {
    /// Make `json`, an array of `{"key","start","finish"}` records, the baseline: an entry with no float for each keyed
    /// task. A date-only `start` is that day's start, a date-only `finish` its end (decision 0017, rule 6). One undo step.
    ///
    /// # Errors
    ///
    /// [`BaselineRecordsError::Record`] for the first record read wrong: `badJson` (or no records), `noKey`, `unknownKey`,
    /// `duplicateKey`, `badValue` (its `member`) or `finishBeforeStart`, with its position from 0; else the edit's refusal.
    pub fn set_baseline_records(&mut self, json: &str) -> Result<(), BaselineRecordsError> {
        self.set_named_baseline_records(json, None)
    }

    /// [`Self::set_baseline_records`] under `name`, which becomes the selected baseline: the one in force moves to
    /// [`Baseline::others`], and a baseline already under `name` is replaced. One undo step.
    ///
    /// # Errors
    ///
    /// `badValue` of member `name` when it is `Some` and empty, before any record is read; else as `set_baseline_records`.
    pub fn set_named_baseline_records(
        &mut self,
        json: &str,
        name: Option<&str>,
    ) -> Result<(), BaselineRecordsError> {
        if name == Some("") {
            let bad = UpdateError::new("badValue", None, Some("name"));
            return Err(BaselineRecordsError::Record(bad));
        }
        let baseline = self.read_baseline_records(json);
        let baseline = baseline.map_err(BaselineRecordsError::Record)?;
        let baseline = baseline.with_name(name.map(Arc::from));
        let baseline = Some(Arc::new(baseline.joined(self.baseline.as_ref())));
        self.edit(Edit::SetBaseline { baseline })
            .map_err(BaselineRecordsError::Edit)
    }

    /// Hold the baselines in `sets`, an array of `{"name","records"}` with records as [`Self::set_baseline_records`] reads
    /// them, and compare against `selected`, else the last one given. Each set joins what is held, starting from the
    /// session's own: a baseline already held stays, and one under the same name (also one given twice) is replaced by
    /// the later. Not an edit: no undo step and no gate, so a read-only chart takes it. Call it once, as the chart starts,
    /// never on a restart that carries the saved baselines. An empty list with no `selected` changes nothing.
    ///
    /// # Errors
    ///
    /// `badValue` of member `name` for a set name or a `selected` that is not a text of at least one character;
    /// `badJson` for `sets` that is not an array or a set with no records; a record's refusal as `set_baseline_records`
    /// names it, its position from 0 in its set; `unknownBaseline` when `selected` names none held. On any refusal nothing
    /// is held or selected that was not before.
    pub fn hold_baselines(
        &mut self,
        sets: &str,
        selected: Option<&str>,
    ) -> Result<(), UpdateError> {
        let bad_json = || UpdateError::new("badJson", None, None);
        let bad_name = || UpdateError::new("badValue", None, Some("name"));
        if selected == Some("") {
            return Err(bad_name());
        }
        let root = parse(sets).map_err(|_| bad_json())?;
        let sets = root.as_array().ok_or_else(bad_json)?;
        let mut held = self.baseline.clone();
        for set in sets {
            let name = set.get("name").and_then(Value::as_str);
            let name = name.filter(|name| !name.is_empty()).ok_or_else(bad_name)?;
            let records = set.get("records").ok_or_else(bad_json)?;
            let baseline = self.read_baseline_value(records)?;
            let baseline = baseline.with_name(Some(Arc::from(name)));
            held = Some(Arc::new(baseline.joined(held.as_ref())));
        }
        if let Some(name) = selected {
            let chosen = held
                .as_ref()
                .and_then(|held| Baseline::selecting(held, name));
            held = Some(chosen.ok_or_else(|| UpdateError::new("unknownBaseline", None, None))?);
        }
        if sets.is_empty() && selected.is_none() {
            return Ok(());
        }
        self.baseline = held;
        self.baseline_changed();
        Ok(())
    }

    pub(super) fn read_baseline_records(&self, json: &str) -> Result<Baseline, UpdateError> {
        let root = parse(json).map_err(|_| UpdateError::new("badJson", None, None))?;
        self.read_baseline_value(&root)
    }

    fn read_baseline_value(&self, root: &Value) -> Result<Baseline, UpdateError> {
        let fail = |kind, at, member: Option<&str>| UpdateError::new(kind, at, member);
        let records = root.as_array().filter(|records| !records.is_empty());
        let records = records.ok_or_else(|| fail("badJson", None, None))?;
        let mut tasks = vec![None; self.schedule.tasks().len()];
        let mut last = Instant::MIN;
        for (at, record) in records.iter().enumerate() {
            let key = record.get("key").and_then(Value::as_str).unwrap_or("");
            let slot = match self.task_for_key(key) {
                _ if key.is_empty() => return Err(fail("noKey", Some(at), None)),
                None => return Err(fail("unknownKey", Some(at), None)),
                Some(task) => task.0 as usize,
            };
            if tasks[slot].is_some() {
                return Err(fail("duplicateKey", Some(at), None));
            }
            let date = |member, read: fn(&Session, &Value) -> Option<Instant>| {
                let found = record.get(member).and_then(|value| read(self, value));
                found.ok_or_else(|| fail("badValue", Some(at), Some(member)))
            };
            let es = date("start", Session::read_date)?;
            let ef = date("finish", Session::read_finish)?;
            // A day's end is never a start: a date-only finish that only reaches the start is the day before it.
            let day = record
                .get("finish")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.contains('T'));
            if ef < es || (ef == es && day) {
                return Err(fail("finishBeforeStart", Some(at), None));
            }
            tasks[slot] = Some(BaselineTask {
                es,
                ef,
                float: None,
            });
            last = last.max(ef);
        }
        Ok(Baseline::from_parts(tasks, last))
    }
}

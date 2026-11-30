//! The document's `baseline` object.

use super::{Field, fields_allowing, int, list, opt, text_of, within};
use crate::baseline::{Baseline, BaselineTask};
use crate::document::json_read::Value;
use std::sync::Arc;

/// The selected baseline and the `others` it holds. No two of them share a name, and at most one
/// has none.
pub(super) fn read_baseline(value: &Value, count: usize) -> Field<Baseline> {
    let baseline = read_one(value, count, false)?;
    let Some(others) = value.get("others") else {
        return Ok(baseline);
    };
    let mut held: Vec<Arc<Baseline>> = Vec::new();
    for (i, item) in list(others, "others")?.iter().enumerate() {
        let other = read_one(item, count, true).map_err(|e| within(&format!("others[{i}]"), &e))?;
        let mut all = std::iter::once(&baseline).chain(held.iter().map(|b| &**b));
        if all.any(|b| b.name() == other.name()) {
            let what = other
                .name()
                .map_or("a second unnamed baseline", |_| "a repeated name");
            return Err(format!("others[{i}]: {what}"));
        }
        held.push(Arc::new(other));
    }
    Ok(baseline.with_others(held))
}

fn read_one(value: &Value, count: usize, nested: bool) -> Field<Baseline> {
    let allowed: &[&str] = if nested {
        &["name"]
    } else {
        &["name", "others"]
    };
    // A file written before the data date was kept has no such key: read it as none.
    let dated = matches!(value, Value::Object(m) if m.iter().any(|(k, _)| k == "data_date"));
    let (data_date, finish, tasks) = if dated {
        let keys = ["data_date", "project_finish", "tasks"];
        let [at, finish, tasks] = fields_allowing(value, &keys, allowed)?;
        (opt(at, |v| int(v, "data_date"))?, finish, tasks)
    } else {
        let [finish, tasks] = fields_allowing(value, &["project_finish", "tasks"], allowed)?;
        (None, finish, tasks)
    };
    let items = list(tasks, "tasks")?;
    if items.len() != count {
        return Err(format!(
            "tasks: expected {count} entries, one per task, found {}",
            items.len()
        ));
    }
    let mut slots = Vec::with_capacity(count);
    for (i, item) in items.iter().enumerate() {
        let slot = opt(item, |v| match list(v, "entry")? {
            [es, ef, float] => Ok(BaselineTask {
                es: int(es, "es")?,
                ef: int(ef, "ef")?,
                float: opt(float, |v| int(v, "float"))?,
            }),
            _ => Err("expected [early start, early finish, float]".to_string()),
        });
        slots.push(slot.map_err(|e| within(&format!("tasks[{i}]"), &e))?);
    }
    let name = match value.get("name").map(|v| text_of(v, "name")).transpose()? {
        Some(text) if text.is_empty() => {
            return Err("name: expected a text of at least one character".to_string());
        }
        text => text.map(Arc::from),
    };
    let finish = int(finish, "project_finish")?;
    Ok(Baseline::from_parts(slots, finish)
        .with_data_date(data_date)
        .with_name(name))
}

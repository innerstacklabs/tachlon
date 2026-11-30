//! The document's `baseline` value.

use super::push_opt;
use crate::baseline::Baseline;
use crate::json::quote;
use engine::TaskId;
use std::fmt::Write;

/// `name` follows `tasks` when the baseline has one, then `others` when it holds any, so a lone
/// unnamed baseline keeps the bytes it always had.
pub(super) fn push_baseline(out: &mut String, baseline: Option<&Baseline>, order: &[TaskId]) {
    match baseline {
        None => out.push_str("null"),
        Some(baseline) => {
            out.push_str("{\"data_date\":");
            push_opt(out, baseline.data_date());
            let _ = write!(
                out,
                ",\"project_finish\":{},\"tasks\":[",
                baseline.project_finish()
            );
            for (i, &old) in order.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match baseline.task(old) {
                    Some(t) => {
                        let _ = write!(out, "[{},{},", t.es, t.ef);
                        match t.float {
                            Some(float) => {
                                let _ = write!(out, "{float}]");
                            }
                            None => out.push_str("null]"),
                        }
                    }
                    None => out.push_str("null"),
                }
            }
            out.push(']');
            if let Some(name) = baseline.name() {
                let _ = write!(out, ",\"name\":{}", quote(name));
            }
            for (i, other) in baseline.others().iter().enumerate() {
                out.push_str(if i == 0 { ",\"others\":[" } else { "," });
                push_baseline(out, Some(&**other), order);
            }
            out.push_str(if baseline.others().is_empty() {
                "}"
            } else {
                "]}"
            });
        }
    }
}

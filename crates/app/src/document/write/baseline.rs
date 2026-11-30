//! The document's `baseline` value.

use super::push_opt;
use crate::Session;
use engine::TaskId;
use std::fmt::Write;

pub(super) fn push_baseline(out: &mut String, session: &Session, order: &[TaskId]) {
    match session.baseline() {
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
            out.push_str("]}");
        }
    }
}

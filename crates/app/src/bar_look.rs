//! A task's own look on its bar: the color and the label a saved document gives it (gantt#1875).

use crate::{Session, bar_template};
use engine::TaskId;
use std::borrow::Cow;

impl timeline::scene::BarColors for Session {
    /// The task's color, always opaque: the scene mixes the body from it, so no alpha reaches it.
    fn bar_color(&self, task: u32) -> Option<[f32; 4]> {
        let [r, g, b, _] = self.meta.get(task as usize)?.color?;
        let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.0);
        Some([r, g, b, 1.0])
    }
}

impl Session {
    /// The host's icon for a live task, or none for an absent or deleted task.
    #[must_use]
    pub fn bar_icon(&self, task: u32) -> Option<timeline::icons::Icon> {
        let meta = self.meta.get(task as usize)?;
        meta.icon.filter(|_| self.is_live(TaskId(task)))
    }
    /// Set the host's bar-text template; `None` or an empty string restores labels or names.
    pub fn set_bar_text(&mut self, template: Option<String>) {
        self.bar_text = template.filter(|text| !text.is_empty());
    }

    /// Set or remove the host's computed text for each task key.
    pub fn set_bar_texts(&mut self, texts: Vec<(String, Option<String>)>) {
        for (key, text) in texts {
            match text {
                Some(text) => self.bar_texts.insert(key, text),
                None => self.bar_texts.remove(&key),
            };
        }
    }

    /// Set the host's side for every bar's text ("inside", "left" or "right").
    ///
    /// # Errors
    /// A message naming the value when it is not one of the three.
    pub fn set_bar_text_position(&mut self, name: &str) -> Result<(), String> {
        use timeline::labels::Placement;
        self.bar_text_position = Some(match name {
            "inside" => Placement::Inside,
            "left" => Placement::Left,
            "right" => Placement::Right,
            _ => {
                return Err(format!(
                    "barTextPosition {name:?} is not inside, left or right"
                ));
            }
        });
        Ok(())
    }

    /// The text on task `task`'s bar: the host's computed text or template wins over its
    /// saved label without saving the computed text. Otherwise its non-blank label or name is borrowed;
    /// absent or deleted tasks give an empty string. The table shows the name.
    #[must_use]
    pub fn bar_label(&self, task: u32) -> Cow<'_, str> {
        let meta = self.meta.get(task as usize);
        let label = match meta.and_then(|m| m.label.as_deref()) {
            Some(label) if self.is_live(TaskId(task)) && !label.trim().is_empty() => label,
            _ => self.task_label(task),
        };
        if let Some(text) = self.host_bar_text(task) {
            return Cow::Borrowed(text);
        }
        let Some(template) = self
            .bar_text
            .as_deref()
            .filter(|_| self.is_live(TaskId(task)))
        else {
            return Cow::Borrowed(label);
        };
        bar_template::fill(template, |hole| {
            Some(match hole {
                "name" => Cow::Borrowed(self.task_label(task)),
                "id" => Cow::Borrowed(self.task_code(task)),
                "label" => Cow::Borrowed(label),
                "start" | "finish" => {
                    let (start, finish) = self.summary_span(task).unwrap_or_else(|| {
                        let dates = &self.solution().dates[task as usize];
                        (dates.es, dates.ef)
                    });
                    Cow::Owned(self.date_text(if hole == "start" { start } else { finish }))
                }
                "duration" => Cow::Owned(self.task_duration(task)),
                "percent" => Cow::Owned(match self.task_percent(task).trim_end_matches('%') {
                    "" => "0".into(),
                    percent => percent.into(),
                }),
                "resources" => Cow::Owned(self.task_resources_text(task)),
                _ => return None,
            })
        })
    }
}

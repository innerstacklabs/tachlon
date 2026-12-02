//! How many tasks of the opened MS Project file carry a saved Baseline 0.

use crate::document::{Extras, SourceFormat};

/// How many tasks of the opened MS Project file carry a saved Baseline 0, `None` when there is no
/// source file, it is not one, or none does. Dates or not. The file is read once more, as the
/// importer reads it: by element, under `Project/Tasks/Task/Baseline/Number`, whatever the
/// namespace prefix, attributes or spacing, and with comments, processing instructions and
/// CDATA kept out of the markup.
pub(super) fn source_baselines(extras: &Extras<'_>) -> Option<usize> {
    let source = extras.source.filter(|s| s.format == SourceFormat::Mspdi)?;
    let text = String::from_utf8_lossy(source.bytes);
    let mut rest: &str = &text;
    let (mut path, mut number) = (Vec::<&str>::new(), String::new());
    let (mut zero, mut count) = (false, 0);
    let at_number =
        |path: &[&str]| path.len() == 5 && path[1..] == ["Tasks", "Task", "Baseline", "Number"];
    while let Some(open) = rest.find('<') {
        if at_number(&path) {
            number.push_str(&rest[..open]);
        }
        rest = &rest[open..];
        let skip = |end: &str| rest.find(end).map(|at| at + end.len());
        if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>")?;
            if at_number(&path) {
                number.push_str(&rest["<![CDATA[".len()..end]);
            }
            rest = &rest[end + 3..];
        } else if rest.starts_with("<!--") {
            rest = &rest[skip("-->")?..];
        } else if rest.starts_with("<?") {
            rest = &rest[skip("?>")?..];
        } else if rest.starts_with("<!") {
            rest = &rest[skip(">")?..];
        } else {
            // A tag ends at the first `>` outside a quoted attribute value.
            let mut quote = None;
            let end = rest.char_indices().find_map(|(at, c)| match (quote, c) {
                (None, '"' | '\'') => {
                    quote = Some(c);
                    None
                }
                (Some(q), c) if c == q => {
                    quote = None;
                    None
                }
                (None, '>') => Some(at),
                _ => None,
            })?;
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            let closing = tag.starts_with('/');
            let name = tag.trim_start_matches('/');
            let name = name.split(|c: char| c.is_whitespace() || c == '/').next();
            let name = name.unwrap_or("");
            let local = name.rsplit(':').next().unwrap_or(name);
            if closing {
                if at_number(&path) {
                    zero |= number.trim() == "0";
                    number.clear();
                } else if path.len() == 3 && path[2] == "Task" {
                    count += usize::from(std::mem::take(&mut zero));
                }
                path.pop();
            } else if !tag.ends_with('/') {
                path.push(local);
            }
        }
    }
    (count > 0).then_some(count)
}

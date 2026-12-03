//! A host's bar-text template filled from a lookup (gantt#332).

use std::borrow::Cow;

/// Fills a host's bar-text template, such as `{name} · {percent}%`, with text from a lookup
/// that answers each hole. Unknown holes stay as typed, and doubled braces become literal braces.
#[must_use]
pub fn fill<'a>(template: &'a str, lookup: impl Fn(&str) -> Option<Cow<'a, str>>) -> Cow<'a, str> {
    let mut remaining = template;
    let mut pending = template;
    let mut output: Option<String> = None;
    while let Some(at) = remaining.find(['{', '}']) {
        remaining = &remaining[at..];
        let (end, value) = if remaining.starts_with("{{") {
            (2, Cow::Borrowed("{"))
        } else if remaining.starts_with("}}") {
            (2, Cow::Borrowed("}"))
        } else if remaining.starts_with('{') {
            let Some(end) = remaining.find('}') else {
                break;
            };
            let name = &remaining[1..end];
            if let Some(open) = name.find('{') {
                remaining = &remaining[open + 1..];
                continue;
            }
            let value = if name.is_empty() { None } else { lookup(name) };
            if let Some(value) = value {
                (end + 1, value)
            } else {
                remaining = &remaining[end + 1..];
                continue;
            }
        } else {
            remaining = &remaining[1..];
            continue;
        };
        let out = output.get_or_insert_with(String::new);
        out.push_str(&pending[..pending.len() - remaining.len()]);
        out.push_str(&value);
        remaining = &remaining[end..];
        pending = remaining;
    }
    if let Some(mut out) = output {
        out.push_str(pending);
        Cow::Owned(out)
    } else {
        Cow::Borrowed(template)
    }
}

#[cfg(test)]
mod tests {
    use super::fill;
    use std::borrow::Cow;
    use std::cell::Cell;

    fn lookup(name: &str) -> Option<Cow<'static, str>> {
        match name {
            "name" => Some(Cow::Borrowed("Pour")),
            "percent" => Some(Cow::Owned(String::from("40"))),
            _ => None,
        }
    }

    #[test]
    fn fills_each_known_hole() {
        let calls = Cell::new(0);
        let out = fill("{name} · {percent}%", |name| {
            assert_eq!(name, if calls.get() == 0 { "name" } else { "percent" });
            calls.set(calls.get() + 1);
            lookup(name)
        });
        assert_eq!(out, "Pour · 40%");
        assert!(matches!(out, Cow::Owned(_)));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn copies_text_outside_holes() {
        assert_eq!(
            fill("Before {name}: {percent}% after", lookup),
            "Before Pour: 40% after"
        );
        assert_eq!(
            fill("{ name }", |name| {
                assert_eq!(name, " name ");
                Some(Cow::Borrowed("exact"))
            }),
            "exact"
        );
    }

    #[test]
    fn unknown_hole_stays_as_typed_with_braces() {
        let out = fill("{unknown}", lookup);
        assert_eq!(out, "{unknown}");
        assert!(matches!(out, Cow::Borrowed(_)));
        assert_eq!(
            fill("{unknown} {name} {other}", lookup),
            "{unknown} Pour {other}"
        );
    }

    #[test]
    fn template_with_no_hole_is_borrowed() {
        for template in ["Plain text", "", "{unknown}{other}"] {
            let out = fill(template, lookup);
            assert_eq!(out, template);
            assert!(matches!(out, Cow::Borrowed(_)));
        }
    }

    #[test]
    fn doubled_braces_are_literal_braces() {
        let calls = Cell::new(0);
        for (template, expected) in [("{{name}}", "{name}"), ("}}{{", "}{")] {
            let out = fill(template, |name| {
                calls.set(calls.get() + 1);
                lookup(name)
            });
            assert_eq!(out, expected);
            assert!(matches!(out, Cow::Owned(_)));
        }
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn unclosed_open_brace_is_copied_as_typed() {
        for template in ["a {b", "{name", "{a{{"] {
            let out = fill(template, lookup);
            assert_eq!(out, template);
            assert!(matches!(out, Cow::Borrowed(_)));
        }
        assert_eq!(fill("{name} {", lookup), "Pour {");
    }

    #[test]
    fn empty_hole_is_copied_as_typed() {
        let calls = Cell::new(0);
        let out = fill("x{}y", |name| {
            calls.set(calls.get() + 1);
            lookup(name)
        });
        assert_eq!(out, "x{}y");
        assert!(matches!(out, Cow::Borrowed(_)));
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn lone_close_brace_is_copied_as_typed() {
        let out = fill("a } b", lookup);
        assert_eq!(out, "a } b");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn non_ascii_text_on_both_sides_of_a_hole() {
        assert_eq!(fill("é{name}ü · {percent}%", lookup), "éPourü · 40%");
        let out = fill("éü · 日本語", lookup);
        assert_eq!(out, "éü · 日本語");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn a_value_is_not_scanned_again() {
        let echo = |name: &str| match name {
            "x" => Some(Cow::Borrowed("{name}")),
            _ => lookup(name),
        };
        let out = fill("{x} {name}", echo);
        assert_eq!(out, "{name} Pour");
        assert!(matches!(out, Cow::Owned(_)));
    }

    #[test]
    fn a_second_open_brace_restarts_the_hole() {
        assert_eq!(fill("{a{name}", lookup), "{aPour");
        assert_eq!(fill("{a{{name}}", lookup), "{a{name}");
    }
}

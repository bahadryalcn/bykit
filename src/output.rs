use std::io::Write;

pub struct Rendered {
    pub text: String,
    pub chars: usize,
    pub saved: usize,
}

fn encode_command(value: &str, saved: usize, json: bool) -> Rendered {
    let text = if json {
        serde_json::json!({"output": value, "truncatedChars": saved}).to_string()
    } else {
        value.to_owned()
    };
    Rendered {
        chars: text.chars().count() + 1,
        text,
        saved,
    }
}

/// Whether this call has `--json`. A command to run, and any other value that could look like
/// the flag, comes after `--`.
pub fn json_flag() -> bool {
    std::env::args_os()
        .skip(1)
        .take_while(|arg| arg != "--")
        .any(|arg| arg == "--json")
}

/// The characters that `text` needs inside a JSON string.
pub fn json_chars(text: &str) -> usize {
    serde_json::Value::from(text).to_string().chars().count() - 2
}

/// How many characters of the `--json` output of `run` are left for text before `end`.
pub fn json_room(end: &str, budget: usize) -> usize {
    command_room(end, budget, true)
}

pub(crate) fn command_room(end: &str, budget: usize, json: bool) -> usize {
    budget.saturating_sub(encode_command(end, 0, json).chars)
}

// Log location and exit status remain available even when diagnostic context is clipped.
pub fn render_command(text: &str, budget: usize, json: bool) -> Rendered {
    let exit = text.rfind("\nexit: ").map(|index| index + 1);
    let footer = exit.and_then(|end| {
        text[..end]
            .rfind("\nlog: ")
            .map(|index| index + 1)
            .or_else(|| text.starts_with("log: ").then_some(0))
    });
    let index = if let Some(index) = footer {
        index
    } else {
        let rendered = crate::paging::render_plain(text, budget, json);
        if rendered.chars <= budget {
            return rendered;
        }
        text.len()
    };
    let (head, mut tail) = text.split_at(index);
    let encode = |value: &str, saved| encode_command(value, saved, json);
    let full = encode(text, 0);
    if full.chars <= budget {
        return full;
    }
    let count = head.chars().count();
    let mut footer_saved = 0;
    let mut minimum = encode(tail, count);
    if minimum.chars > budget {
        if let Some(exit) = exit.filter(|_| footer.is_some()) {
            if let Some(hint) = text[exit..].find('\n') {
                let essential = &text[index..exit + hint];
                footer_saved = tail[essential.len()..].chars().count();
                tail = essential;
                minimum = encode(tail, count + footer_saved);
            }
        }
    }
    if minimum.chars > budget {
        if let Some(exit) = exit.filter(|_| footer.is_some()) {
            let line = text[exit..].lines().next().unwrap_or_default();
            let rendered = encode(line, text.chars().count() - line.chars().count());
            if rendered.chars <= budget {
                return rendered;
            }
        }
        let fallback = if json && budget >= 3 {
            "{}"
        } else if json {
            "0"
        } else if budget >= 2 {
            "…"
        } else {
            ""
        };
        return Rendered {
            text: fallback.into(),
            chars: fallback.chars().count() + usize::from(budget > 1),
            saved: text.chars().count(),
        };
    }

    let starts: Vec<_> = head
        .char_indices()
        .rev()
        .take(budget)
        .map(|(index, _)| index)
        .collect();
    let make = |keep: usize, marker: &str| {
        let start = if keep == 0 {
            head.len()
        } else {
            starts[keep - 1]
        };
        encode(
            &format!("{marker}{}{tail}", &head[start..]),
            count - keep + footer_saved,
        )
    };
    let (mut low, mut high) = (0, starts.len());
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if make(mid, "").chars <= budget {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    // Keep complete final rows when they fit. Spend room left by a dropped
    // partial row on the truncation notice.
    if low > 0 {
        let start = starts[low - 1];
        if start > 0 && !head[..start].ends_with('\n') {
            if let Some((_, rest)) = head[start..].split_once('\n') {
                if !rest.is_empty() {
                    low = rest.chars().count();
                }
            }
        }
    }
    ["… more (see full log)\n", "…\n", ""]
        .into_iter()
        .map(|marker| make(low, marker))
        .find(|rendered| rendered.chars <= budget)
        .unwrap_or(minimum)
}

pub fn print_command(rendered: &Rendered, code: i32) {
    if rendered.chars > rendered.text.chars().count() {
        print(&rendered.text, code);
    } else if code == 0 {
        let _ = std::io::stdout().lock().write_all(rendered.text.as_bytes());
    } else {
        let _ = std::io::stderr().lock().write_all(rendered.text.as_bytes());
    }
}

#[cfg(feature = "daemon")]
thread_local! {
    static CAPTURE: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "daemon")]
pub(crate) fn capture(run: impl FnOnce() -> i32) -> (i32, String, String) {
    CAPTURE.with(|slot| *slot.borrow_mut() = Some((String::new(), String::new())));
    let code = run();
    let (stdout, stderr) = CAPTURE.with(|slot| slot.borrow_mut().take().unwrap());
    (code, stdout, stderr)
}

pub fn print(text: &str, code: i32) {
    #[cfg(feature = "daemon")]
    if CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some((stdout, stderr)) = slot.as_mut() else {
            return false;
        };
        let stream = if code == 0 { stdout } else { stderr };
        stream.push_str(text);
        stream.push('\n');
        true
    }) {
        return;
    }
    // A closed pipe must not panic or prevent best-effort statistics.
    if code == 0 {
        let _ = writeln!(std::io::stdout().lock(), "{text}");
    } else {
        let _ = writeln!(std::io::stderr().lock(), "{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::{command_room, json_chars, json_room, render_command};

    #[test]
    fn text_budget_counts_gaps_and_the_full_timeout_footer() {
        let footer = "log: /tmp/run.log\nexit: 124 (deadline exceeded)\n\
                      timed out after 1s (processes may still be running)";
        let head = "error: first\n…\nerror: second\n";
        let budget = head.chars().count() + footer.chars().count() + 1;
        assert_eq!(command_room(footer, budget, false), head.chars().count());
        let rendered = render_command(&format!("{head}{footer}"), budget, false);
        assert_eq!(rendered.saved, 0);
        assert!(rendered.text.starts_with(head));
    }

    #[test]
    fn json_room_is_exactly_what_fits() {
        let end = "\nlog: a\\b.log\nexit: 1";
        let room = json_room(end, 100);
        let fits = "\"".repeat(room / 2) + &"x".repeat(room % 2);
        assert_eq!(json_chars(&fits), room);
        let output = render_command(&(fits.clone() + end), 100, true);
        assert_eq!((output.chars, output.saved), (100, 0));
        assert!(render_command(&(fits + "x" + end), 100, true).saved > 0);
        assert_eq!(json_room(end, 10), 0);
    }

    #[test]
    fn still_keeps_both_runner_totals_and_the_full_footer() {
        let input = format!(
            "FAILED case: {}\nTotals: 3 failed\nSuites: 2 passed\nlog: path with log: in name\nexit: 7",
            "\"\\".repeat(100)
        );
        let output = render_command(&input, 125, true);
        let row: serde_json::Value = serde_json::from_str(&output.text).unwrap();
        let shown = row["output"].as_str().unwrap();
        assert!(shown
            .ends_with("Totals: 3 failed\nSuites: 2 passed\nlog: path with log: in name\nexit: 7"));
        assert!(output.chars <= 125);
        assert!(output.saved > 0);
    }

    #[test]
    fn output_that_fits_keeps_existing_shape() {
        let input = "warning: \"unusual\"\nlog: fixture.log\nexit: 0";
        let expected = serde_json::json!({"output": input, "truncatedChars": 0}).to_string();
        let output = render_command(input, expected.chars().count() + 1, true);
        assert_eq!(output.text, expected);
        assert_eq!(output.saved, 0);
        assert_eq!(render_command(input, 500, false).text, input);
    }

    #[test]
    fn long_timeout_hint_yields_to_log_and_exit() {
        let input = format!(
            "total\nlog: fixture.log\nexit: 124 (deadline exceeded)\n{}",
            "hint ".repeat(50)
        );
        let output = render_command(&input, 96, true);
        let row: serde_json::Value = serde_json::from_str(&output.text).unwrap();
        assert!(row["output"]
            .as_str()
            .unwrap()
            .ends_with("log: fixture.log\nexit: 124 (deadline exceeded)"));
        assert!(output.chars <= 96);
    }
}

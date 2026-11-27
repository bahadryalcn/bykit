use std::io::Write;

pub struct Rendered {
    pub text: String,
    pub chars: usize,
    pub saved: usize,
}

// Log location and exit status remain available even when diagnostic context is clipped.
pub fn render_command(text: &str, budget: usize, json: bool) -> Rendered {
    let Some(index) = text.rfind("log: ") else {
        return crate::paging::render_plain(text, budget, json);
    };
    let (head, tail) = text.split_at(index);
    let encode = |value: &str, saved| {
        if json {
            serde_json::json!({"output": value, "truncatedChars": saved}).to_string()
        } else {
            value.to_owned()
        }
    };
    let full = encode(text, 0);
    if full.chars().count() < budget {
        return Rendered {
            chars: full.chars().count() + 1,
            text: full,
            saved: 0,
        };
    }
    let chars: Vec<_> = head.chars().collect();
    let make = |keep| {
        let prefix: String = chars[..keep].iter().collect();
        encode(
            &format!("{prefix}… more (see full log)\n{tail}"),
            chars.len() - keep,
        )
    };
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if make(mid).chars().count() < budget {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let text = make(low);
    Rendered {
        chars: text.chars().count() + 1,
        text,
        saved: chars.len() - low,
    }
}

pub fn print(text: &str, code: i32) {
    // A closed pipe must not panic or prevent best-effort statistics.
    if code == 0 {
        let _ = writeln!(std::io::stdout().lock(), "{text}");
    } else {
        let _ = writeln!(std::io::stderr().lock(), "{text}");
    }
}

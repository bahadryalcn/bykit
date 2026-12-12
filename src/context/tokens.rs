//! Bounded, local approximate token estimation for `bykit context`.
//!
//! No external tokenizer or network service is used. Estimates are clearly
//! approximate and intentionally monotonic and zero-allocation.

/// Explicit upper bound for `--max-tokens` to prevent unbounded output or large allocations.
pub const MAX_TOKENS_CAP: usize = 100_000;

/// Conservative upper bound of characters per estimated token when translating
/// `--max-tokens` into a character paging budget (when `--budget` is not explicitly set).
const CHARS_PER_TOKEN_CEIL: usize = 6;

/// Hard upper bound in characters for the automatic paging budget derived from `--max-tokens`.
const MAX_TOKEN_BUDGET_CHARS: usize = 400_000;

/// Maximum characters allowed for automatic paging when `--max-tokens` is set without `--budget`.
pub fn token_budget_chars(max_tokens: usize) -> usize {
    max_tokens
        .min(MAX_TOKENS_CAP)
        .saturating_mul(CHARS_PER_TOKEN_CEIL)
        .min(MAX_TOKEN_BUDGET_CHARS)
}

/// Approximate local token count for code and prose (heuristic, no external tokenizer).
///
/// Mirrors typical BPE code tokenization in O(n) time with zero heap allocations:
/// - ASCII identifier/number runs: ~1 token per 5 characters (`len.div_ceil(5)`)
/// - ASCII punctuation/operator runs: ~1 token per 3 characters (`len.div_ceil(3)`)
/// - Newlines: 1 token each; multi-space indentation runs: `(spaces - 1) / 4`
/// - Non-ASCII Unicode characters: `c.len_utf8().div_ceil(2)` (1 for 2-byte, 2 for 3–4 byte)
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut tokens = 0usize;
    let mut word_len = 0usize;
    let mut punct_len = 0usize;
    let mut space_len = 0usize;

    let flush = |tokens: &mut usize, word: &mut usize, punct: &mut usize, space: &mut usize| {
        if *word > 0 {
            *tokens = tokens.saturating_add(word.div_ceil(5));
            *word = 0;
        }
        if *punct > 0 {
            *tokens = tokens.saturating_add(punct.div_ceil(3));
            *punct = 0;
        }
        if *space > 1 {
            *tokens = tokens.saturating_add((*space - 1) / 4);
        }
        *space = 0;
    };

    for c in text.chars() {
        if c == '\n' {
            flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
            tokens = tokens.saturating_add(1);
        } else if c == '\r' {
            continue;
        } else if c == ' ' || c == '\t' {
            if word_len > 0 || punct_len > 0 {
                flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
            }
            space_len = space_len.saturating_add(if c == '\t' { 4 } else { 1 });
        } else if c.is_ascii_alphanumeric() || c == '_' {
            if punct_len > 0 || space_len > 0 {
                flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
            }
            word_len += 1;
        } else if c.is_ascii() {
            if word_len > 0 || space_len > 0 {
                flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
            }
            punct_len += 1;
        } else {
            flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
            tokens = tokens.saturating_add(c.len_utf8().div_ceil(2));
        }
    }
    flush(&mut tokens, &mut word_len, &mut punct_len, &mut space_len);
    tokens.max(1)
}

/// Clip `text` on UTF-8 character boundaries so `estimate_tokens(&result) <= max_tokens`.
/// Appends `…` when truncated and room permits.
pub fn clip_to_tokens(text: &str, max_tokens: usize) -> String {
    if max_tokens == 0 || text.is_empty() {
        return String::new();
    }
    if estimate_tokens(text) <= max_tokens {
        return text.to_owned();
    }
    // Binary search over character boundary byte offsets (monotonic token estimate).
    let boundaries: Vec<usize> = text
        .char_indices()
        .map(|(idx, _)| idx)
        .chain(std::iter::once(text.len()))
        .collect();
    let reserve_ellipsis = max_tokens >= 3;
    let target = if reserve_ellipsis {
        max_tokens - 2
    } else {
        max_tokens
    };
    let mut lo = 0usize;
    let mut hi = boundaries.len() - 1;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let prefix = &text[..boundaries[mid]];
        if estimate_tokens(prefix) <= target {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let prefix = text[..boundaries[lo]].trim_end();
    if reserve_ellipsis {
        let candidate = format!("{prefix}…");
        if estimate_tokens(&candidate) <= max_tokens {
            return candidate;
        }
    }
    if !prefix.is_empty() && estimate_tokens(prefix) <= max_tokens {
        return prefix.to_owned();
    }
    if max_tokens >= 2 {
        "…".to_owned()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_is_zero_for_empty_and_reasonable_for_code_and_unicode() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens(" "), 1);
        let code = "fn parse(x: usize) -> usize {";
        let est = estimate_tokens(code);
        assert!((6..=14).contains(&est), "unexpected estimate {est}");
        let jp = "ユーザー設定";
        let jp_est = estimate_tokens(jp);
        assert!(
            jp_est >= 6,
            "expected conservative CJK estimate, got {jp_est}"
        );
    }

    #[test]
    fn clip_to_tokens_respects_bound_on_ascii_and_unicode() {
        let long = "fn validateUserToken(token: &str, secret: &str) -> Result<Claims, Error> { Ok(Claims::default()) }";
        for cap in [1, 2, 5, 10, 20] {
            let clipped = clip_to_tokens(long, cap);
            assert!(
                estimate_tokens(&clipped) <= cap,
                "cap={cap} got {} for {clipped:?}",
                estimate_tokens(&clipped)
            );
        }
        let uni = "café überprüfen ユーザー設定 авторизация";
        for cap in [2, 5, 8] {
            let clipped = clip_to_tokens(uni, cap);
            assert!(
                estimate_tokens(&clipped) <= cap,
                "cap={cap} got {} for {clipped:?}",
                estimate_tokens(&clipped)
            );
        }
    }
}

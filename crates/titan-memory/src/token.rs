//! Token estimation utilities.

/// Estimate token count for a text.
/// Simple heuristic: characters / 4 (rough approximation for English).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    // Simple heuristic: ~4 characters per token on average
    (text.chars().count() + 3) / 4
}

/// Estimate tokens for multiple texts.
pub fn estimate_tokens_batch(texts: &[&str]) -> usize {
    texts.iter().map(|t| estimate_tokens(t)).sum()
}

/// Truncate text to fit within a token budget.
/// Returns the truncated text and the actual token count.
pub fn truncate_to_tokens(text: &str, max_tokens: usize) -> (String, usize) {
    if max_tokens == 0 {
        return (String::new(), 0);
    }
    
    let chars = text.chars().collect::<Vec<_>>();
    let max_chars = max_tokens * 4;
    
    if chars.len() <= max_chars {
        return (text.to_string(), estimate_tokens(text));
    }
    
    let truncated: String = chars[..max_chars].iter().collect();
    (truncated, max_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_empty() {
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn test_estimate_simple() {
        // "hello world" = 11 chars -> ~3 tokens
        let tokens = estimate_tokens("hello world");
        assert!(tokens >= 2 && tokens <= 4);
    }

    #[test]
    fn test_batch() {
        let total = estimate_tokens_batch(&["hello", "world"]);
        assert!(total > 0);
    }

    #[test]
    fn test_truncate() {
        let long = "This is a very long text that should be truncated";
        let (truncated, tokens) = truncate_to_tokens(long, 5);
        assert!(tokens <= 5);
        assert!(truncated.len() < long.len());
    }

    #[test]
    fn test_truncate_zero() {
        let (truncated, tokens) = truncate_to_tokens("hello", 0);
        assert_eq!(tokens, 0);
        assert!(truncated.is_empty());
    }
}
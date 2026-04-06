//! Text similarity utilities (MVP: simple word overlap).

use std::collections::HashSet;

/// Calculate simple word overlap similarity between two texts.
/// Returns a value between 0.0 and 1.0.
pub fn word_overlap_similarity(a: &str, b: &str) -> f32 {
    let a_lower = a.to_lowercase();
    let b_lower = b.to_lowercase();
    
    let a_words: HashSet<&str> = a_lower.split_whitespace().collect();
    let b_words: HashSet<&str> = b_lower.split_whitespace().collect();
    
    if a_words.is_empty() || b_words.is_empty() {
        return 0.0;
    }
    
    let intersection = a_words.intersection(&b_words).count();
    let union = a_words.union(&b_words).count();
    
    if union == 0 {
        0.0
    } else {
        intersection as f32 / union as f32
    }
}

/// Check if all query words appear in the text.
pub fn all_words_match(query: &str, text: &str) -> bool {
    let query_lower = query.to_lowercase();
    let text_lower = text.to_lowercase();
    
    query_lower
        .split_whitespace()
        .all(|word| text_lower.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_word_overlap() {
        let sim = word_overlap_similarity("hello world", "hello there");
        assert!(sim > 0.0 && sim < 1.0);
    }

    #[test]
    fn test_identical_texts() {
        let sim = word_overlap_similarity("same text", "same text");
        assert!((sim - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_no_overlap() {
        let sim = word_overlap_similarity("apple orange", "banana grape");
        assert_eq!(sim, 0.0);
    }

    #[test]
    fn test_all_words_match() {
        assert!(all_words_match("hello world", "hello beautiful world"));
        assert!(!all_words_match("hello world", "hello there"));
    }
}
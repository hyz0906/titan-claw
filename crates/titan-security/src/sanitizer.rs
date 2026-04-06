//! Data sanitization module.
//!
//! Redacts sensitive information like API keys, passwords, tokens, emails, and phone numbers.

use regex::Regex;

/// Data sanitizer for redacting sensitive information.
pub struct DataSanitizer {
    patterns: Vec<(Regex, &'static str)>,
}

impl DataSanitizer {
    /// Create a new data sanitizer with built-in patterns.
    pub fn new() -> Self {
        let patterns = vec![
            // API keys (sk-xxx, key-xxx)
            (
                Regex::new(r"(?i)(sk-[a-zA-Z0-9_-]{20,})").unwrap(),
                "[REDACTED_API_KEY]",
            ),
            (
                Regex::new(r"(?i)(key-[a-zA-Z0-9_-]{20,})").unwrap(),
                "[REDACTED_API_KEY]",
            ),
            // Passwords (password=xxx, pwd=xxx)
            (
                Regex::new(r"(?i)(password\s*=\s*)[^\s;,&]+").unwrap(),
                "$1[REDACTED]",
            ),
            (
                Regex::new(r"(?i)(pwd\s*=\s*)[^\s;,&]+").unwrap(),
                "$1[REDACTED]",
            ),
            // Bearer tokens
            (
                Regex::new(r"(?i)(Bearer\s+)[a-zA-Z0-9_-]+").unwrap(),
                "$1[REDACTED]",
            ),
            // Generic tokens
            (
                Regex::new(r"(?i)(token\s*=\s*)[^\s;,&]+").unwrap(),
                "$1[REDACTED]",
            ),
            // Email addresses
            (
                Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").unwrap(),
                "[REDACTED_EMAIL]",
            ),
            // Phone numbers (various formats)
            (
                Regex::new(r"(?:\+?1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}").unwrap(),
                "[REDACTED_PHONE]",
            ),
            // Chinese phone numbers
            (
                Regex::new(r"\+?86[-.\s]?\d{3}[-.\s]?\d{4}[-.\s]?\d{4}").unwrap(),
                "[REDACTED_PHONE]",
            ),
        ];

        Self { patterns }
    }

    /// Sanitize text by redacting sensitive information.
    ///
    /// # Arguments
    /// * `text` - The text to sanitize.
    ///
    /// # Returns
    /// Sanitized text with sensitive data replaced by `[REDACTED]` markers.
    pub fn sanitize(&self, text: &str) -> String {
        let mut result = text.to_string();
        
        for (regex, replacement) in &self.patterns {
            result = regex.replace_all(&result, *replacement).to_string();
        }
        
        result
    }
}

impl Default for DataSanitizer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_api_key() {
        let sanitizer = DataSanitizer::new();
        let input = "API key: sk-1234567890abcdefghijklmnop";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("[REDACTED_API_KEY]"));
        assert!(!result.contains("sk-1234567890abcdefghijklmnop"));
    }

    #[test]
    fn test_redact_password() {
        let sanitizer = DataSanitizer::new();
        let input = "password=secret123 and pwd=another456";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("password=[REDACTED]"));
        assert!(result.contains("pwd=[REDACTED]"));
        assert!(!result.contains("secret123"));
        assert!(!result.contains("another456"));
    }

    #[test]
    fn test_redact_email() {
        let sanitizer = DataSanitizer::new();
        let input = "Contact us at user@example.com for support";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("[REDACTED_EMAIL]"));
        assert!(!result.contains("user@example.com"));
    }

    #[test]
    fn test_redact_bearer_token() {
        let sanitizer = DataSanitizer::new();
        let input = "Authorization: Bearer abc123token456";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("Bearer [REDACTED]"));
        assert!(!result.contains("abc123token456"));
    }

    #[test]
    fn test_redact_phone() {
        let sanitizer = DataSanitizer::new();
        let input = "Call me at 555-123-4567 or +86 138 1234 5678";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("[REDACTED_PHONE]"));
        assert!(!result.contains("555-123-4567"));
    }

    #[test]
    fn test_multiple_redactions() {
        let sanitizer = DataSanitizer::new();
        let input = "Email: user@test.com, Password: pwd=secret, Key: sk-test123456789012345678";
        let result = sanitizer.sanitize(input);
        assert!(result.contains("[REDACTED_EMAIL]"));
        assert!(result.contains("[REDACTED]"));
        assert!(result.contains("[REDACTED_API_KEY]"));
    }
}

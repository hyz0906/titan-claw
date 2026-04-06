use chrono::{DateTime, Utc};
use std::collections::HashMap;

use titan_core::TitanError;

/// A stored credential entry.
#[derive(Debug, Clone)]
pub struct CredentialEntry {
    /// Unique identifier for this credential.
    pub id: String,
    /// Service name (e.g. "openai", "anthropic").
    pub service: String,
    /// XOR-encrypted key value.
    pub key: String,
    /// When this credential was created.
    pub created_at: DateTime<Utc>,
    /// When this credential was last updated.
    pub updated_at: DateTime<Utc>,
}

/// In-memory credential vault with XOR encryption.
pub struct Vault {
    encryption_key: String,
    entries: HashMap<String, CredentialEntry>,
    /// service -> credential id (last stored wins)
    service_index: HashMap<String, String>,
}

impl Vault {
    /// Create a new vault with the given encryption key.
    pub fn new(encryption_key: &str) -> Self {
        Self {
            encryption_key: encryption_key.to_string(),
            entries: HashMap::new(),
            service_index: HashMap::new(),
        }
    }

    /// Store a credential. Returns the credential ID.
    pub fn store(&mut self, service: &str, key: &str) -> String {
        let now = Utc::now();
        let encrypted = xor_encrypt(key, &self.encryption_key);

        // Check if a credential for this service already exists — rotate in-place
        if let Some(existing_id) = self.service_index.get(service) {
            if let Some(entry) = self.entries.get_mut(existing_id) {
                entry.key = encrypted;
                entry.updated_at = now;
                return existing_id.clone();
            }
        }

        let id = uuid::Uuid::new_v4().to_string();
        let entry = CredentialEntry {
            id: id.clone(),
            service: service.to_string(),
            key: encrypted,
            created_at: now,
            updated_at: now,
        };
        self.service_index.insert(service.to_string(), id.clone());
        self.entries.insert(id.clone(), entry);
        id
    }

    /// Retrieve a credential by ID, decrypting the key.
    pub fn retrieve(&self, id: &str) -> Result<String, TitanError> {
        self.entries
            .get(id)
            .map(|e| xor_decrypt(&e.key, &self.encryption_key))
            .ok_or_else(|| TitanError::Config(format!("credential not found: {}", id)))
    }

    /// Retrieve a credential by service name, decrypting the key.
    pub fn retrieve_by_service(&self, service: &str) -> Result<String, TitanError> {
        let id = self
            .service_index
            .get(service)
            .ok_or_else(|| TitanError::Config(format!("no credential for service: {}", service)))?;
        self.retrieve(id)
    }

    /// Delete a credential by ID. Returns true if it existed.
    pub fn delete(&mut self, id: &str) -> bool {
        if let Some(entry) = self.entries.remove(id) {
            // Clean up service index if it still points to this id
            if self.service_index.get(&entry.service) == Some(&id.to_string()) {
                self.service_index.remove(&entry.service);
            }
            true
        } else {
            false
        }
    }

    /// List all credential entries (key values are left encrypted — not exposed).
    pub fn list(&self) -> Vec<&CredentialEntry> {
        self.entries.values().collect()
    }

    /// Rotate (replace) the key for an existing credential.
    pub fn rotate(&mut self, id: &str, new_key: &str) -> Result<(), TitanError> {
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| TitanError::Config(format!("credential not found: {}", id)))?;
        entry.key = xor_encrypt(new_key, &self.encryption_key);
        entry.updated_at = Utc::now();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// XOR helpers — XOR is symmetric, so encrypt == decrypt
// ---------------------------------------------------------------------------

fn xor_encrypt(data: &str, key: &str) -> String {
    let bytes: Vec<u8> = data
        .bytes()
        .zip(key.bytes().cycle())
        .map(|(d, k)| d ^ k)
        .collect();
    // XOR of valid UTF-8 bytes with ASCII key bytes may produce invalid UTF-8,
    // so we store the encrypted form as a hex string for safety.
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn xor_decrypt(data: &str, key: &str) -> String {
    // Decode hex back to bytes, then XOR
    let bytes: Vec<u8> = (0..data.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&data[i..i + 2], 16).unwrap())
        .collect();
    let decrypted: Vec<u8> = bytes
        .into_iter()
        .zip(key.bytes().cycle())
        .map(|(d, k)| d ^ k)
        .collect();
    String::from_utf8(decrypted).expect("decrypted bytes should be valid UTF-8")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vault() -> Vault {
        Vault::new("super-secret-key")
    }

    #[test]
    fn store_and_retrieve() {
        let mut vault = make_vault();
        let id = vault.store("openai", "sk-test-12345");
        assert_eq!(vault.retrieve(&id).unwrap(), "sk-test-12345");
    }

    #[test]
    fn retrieve_by_service() {
        let mut vault = make_vault();
        vault.store("anthropic", "sk-ant-abcde");
        assert_eq!(vault.retrieve_by_service("anthropic").unwrap(), "sk-ant-abcde");
    }

    #[test]
    fn delete_credential() {
        let mut vault = make_vault();
        let id = vault.store("openai", "sk-test");
        assert!(vault.delete(&id));
        assert!(vault.retrieve(&id).is_err());
    }

    #[test]
    fn list_does_not_expose_plaintext_key() {
        let mut vault = make_vault();
        vault.store("openai", "sk-test-12345");
        let list = vault.list();
        assert_eq!(list.len(), 1);
        // The stored key should NOT equal the plaintext
        assert_ne!(list[0].key, "sk-test-12345");
        // But the id and service should be correct
        assert_eq!(list[0].service, "openai");
    }

    #[test]
    fn rotate_key() {
        let mut vault = make_vault();
        let id = vault.store("openai", "old-key");
        vault.rotate(&id, "new-key").unwrap();
        assert_eq!(vault.retrieve(&id).unwrap(), "new-key");
    }

    #[test]
    fn nonexistent_credential_errors() {
        let vault = make_vault();
        let result = vault.retrieve("nonexistent-id");
        assert!(result.is_err());
        let result = vault.retrieve_by_service("no-such-service");
        assert!(result.is_err());
    }

    #[test]
    fn empty_vault() {
        let vault = make_vault();
        assert!(vault.list().is_empty());
    }

    #[test]
    fn special_characters_in_key() {
        let mut vault = make_vault();
        let special = "sk-!@#$%^&*()_+-=[]{}|;':\",./<>?中文🔑";
        let id = vault.store("service", special);
        assert_eq!(vault.retrieve(&id).unwrap(), special);
    }
}

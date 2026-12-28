//! MCP OAuth Credential Storage
//!
//! Stores OAuth tokens separately from LLM provider credentials.
//! Credentials are bound to specific MCP server URLs.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::Result;
use forge_domain::Environment;
use serde::{Deserialize, Serialize};

use crate::private_file::replace_private_file;

/// Held from reading the file to the end of the write, so that changes in this
/// process follow one another. Other processes are not kept out.
static FILE_LOCK: Mutex<()> = Mutex::new(());

/// Takes the lock of the file. It guards no data, so a panic of another holder
/// does not matter.
fn lock_file() -> MutexGuard<'static, ()> {
    FILE_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// MCP OAuth tokens for a single server.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpOAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
    pub scope: Option<String>,
}

/// Client registration info (for dynamic registration)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpClientRegistration {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub client_id_issued_at: Option<u64>,
    pub client_secret_expires_at: Option<u64>,
}

/// Complete credential entry for an MCP server
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCredentialEntry {
    /// Server URL (credential binding)
    pub server_url: String,
    /// OAuth tokens
    pub tokens: McpOAuthTokens,
    /// Client registration (if dynamically registered)
    pub client_registration: Option<McpClientRegistration>,
}

/// Credential store for all MCP servers
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpCredentialStore {
    pub credentials: HashMap<String, McpCredentialEntry>,
}

impl McpCredentialStore {
    /// Load the credential store from disk
    ///
    /// # Arguments
    /// * `env` - The environment containing the base path for storage
    ///
    /// # Returns
    /// * `Ok(McpCredentialStore)` - The loaded store, or empty if file doesn't
    ///   exist
    /// * `Err(...)` - If there was an error reading or parsing the file
    pub async fn load(env: &Environment) -> Result<Self> {
        let path = Self::credential_path(env);
        tokio::task::spawn_blocking(move || Self::read(&path)).await?
    }

    /// Reads the file, or returns an empty store if it does not exist
    fn read(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&content)?)
    }

    /// Changes the credentials on disk and returns the new state
    ///
    /// Reads the file directly before the change, so that changes made since
    /// an earlier load, such as new tokens of other servers, are kept. Replaces
    /// the file in one step, so that an interrupted write or a parallel read
    /// never leaves or sees a part of it. On Unix only the owner can read the
    /// file (`0o600`), from its creation on.
    ///
    /// # Arguments
    /// * `env` - The environment containing the base path for storage
    /// * `change` - Changes the store. It blocks other changes, so it must not
    ///   wait for anything
    ///
    /// # Errors
    /// Fails when the file cannot be read, parsed or written. An existing file
    /// is unchanged then.
    pub async fn update(
        env: &Environment,
        change: impl FnOnce(&mut Self) + Send + 'static,
    ) -> Result<Self> {
        let path = Self::credential_path(env);
        // In one blocking task, because it also finishes when the caller is
        // cancelled
        tokio::task::spawn_blocking(move || {
            let _guard = lock_file();
            let mut store = Self::read(&path)?;
            change(&mut store);
            replace_private_file(&path, &serde_json::to_vec_pretty(&store)?)?;
            Ok(store)
        })
        .await?
    }

    /// Deletes the file with the credentials of all servers, if it exists
    ///
    /// # Arguments
    /// * `env` - The environment containing the base path for storage
    ///
    /// # Errors
    /// Fails when the file cannot be deleted.
    pub async fn delete(env: &Environment) -> Result<()> {
        let path = Self::credential_path(env);
        tokio::task::spawn_blocking(move || {
            let _guard = lock_file();
            if path.exists() {
                std::fs::remove_file(&path)?;
            }
            Ok(())
        })
        .await?
    }

    /// Get the path to the credential file
    ///
    /// The file is stored at `<base_path>/.mcp-credentials.json`
    pub fn credential_path(env: &Environment) -> std::path::PathBuf {
        env.base_path.join(".mcp-credentials.json")
    }

    /// Get a credential entry by server URL
    pub fn get(&self, server_url: &str) -> Option<&McpCredentialEntry> {
        self.credentials.get(server_url)
    }

    /// Set a credential entry
    pub fn set(&mut self, entry: McpCredentialEntry) {
        self.credentials.insert(entry.server_url.clone(), entry);
    }

    /// Remove a credential entry by server URL
    pub fn remove(&mut self, server_url: &str) {
        self.credentials.remove(server_url);
    }

    /// Check if credentials exist for a server URL
    #[allow(dead_code)]
    pub fn has_credentials(&self, server_url: &str) -> bool {
        self.credentials.contains_key(server_url)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;
    use tempfile::TempDir;

    use super::*;

    fn test_env(base_path: PathBuf) -> Environment {
        Environment {
            os: "test".to_string(),
            cwd: PathBuf::from("/tmp"),
            home: Some(PathBuf::from("/home/test")),
            shell: "bash".to_string(),
            base_path,
        }
    }

    #[tokio::test]
    async fn test_credential_store_save_load() {
        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().to_path_buf());

        let entry = McpCredentialEntry {
            server_url: "https://api.example.com/mcp".to_string(),
            tokens: McpOAuthTokens {
                access_token: "test-access-token".to_string(),
                refresh_token: Some("test-refresh-token".to_string()),
                expires_at: Some(1234567890),
                scope: Some("read write".to_string()),
            },
            client_registration: None,
        };

        McpCredentialStore::update(&env, |store| store.set(entry))
            .await
            .unwrap();

        let loaded = McpCredentialStore::load(&env).await.unwrap();
        assert!(loaded.has_credentials("https://api.example.com/mcp"));
        let entry = loaded.get("https://api.example.com/mcp").unwrap();
        assert_eq!(entry.tokens.access_token, "test-access-token");
        assert_eq!(
            entry.tokens.refresh_token,
            Some("test-refresh-token".to_string())
        );
    }

    #[tokio::test]
    async fn test_credential_store_remove() {
        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().to_path_buf());
        let mut store = McpCredentialStore::default();

        store.set(McpCredentialEntry {
            server_url: "https://api.example.com/mcp".to_string(),
            tokens: McpOAuthTokens {
                access_token: "test".to_string(),
                refresh_token: None,
                expires_at: None,
                scope: None,
            },
            client_registration: None,
        });

        store.remove("https://api.example.com/mcp");
        assert!(!store.has_credentials("https://api.example.com/mcp"));

        // Ensure the env reference is retained to keep the TempDir alive.
        let _ = McpCredentialStore::credential_path(&env);
    }

    #[tokio::test]
    async fn test_credential_store_empty() {
        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().to_path_buf());
        let store = McpCredentialStore::load(&env).await.unwrap();
        assert!(store.credentials.is_empty());
    }

    #[cfg(unix)]
    fn mode(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_update_creates_private_file_and_leaves_no_other() {
        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().join("missing"));

        McpCredentialStore::update(&env, |_| {}).await.unwrap();

        let files = std::fs::read_dir(&env.base_path).unwrap().count();
        let actual = (mode(&McpCredentialStore::credential_path(&env)), files);
        let expected = (0o600, 1);
        assert_eq!(actual, expected);
    }

    /// A reader that opened the old file still sees all of it, so the file was
    /// replaced and not written in place.
    #[cfg(unix)]
    #[tokio::test]
    async fn test_update_replaces_readable_file() {
        use std::io::Read;
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().to_path_buf());
        let path = McpCredentialStore::credential_path(&env);
        let content = r#"{"credentials":{}}"#;
        std::fs::write(&path, content).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let mut reader = std::fs::File::open(&path).unwrap();

        McpCredentialStore::update(&env, |_| {}).await.unwrap();

        let mut old = String::new();
        reader.read_to_string(&mut old).unwrap();
        let actual = (mode(&path), old);
        let expected = (0o600, content.to_string());
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_parallel_updates_are_all_saved() {
        let tmp = TempDir::new().unwrap();
        let env = test_env(tmp.path().to_path_buf());
        let expected: Vec<String> = (10..30).map(|n| format!("https://{n}.example")).collect();

        let updates = expected.iter().map(|url| {
            let server_url = url.clone();
            McpCredentialStore::update(&env, |store| {
                store.set(McpCredentialEntry {
                    server_url,
                    tokens: McpOAuthTokens::default(),
                    client_registration: None,
                })
            })
        });
        futures::future::try_join_all(updates).await.unwrap();

        let store = McpCredentialStore::load(&env).await.unwrap();
        let mut actual: Vec<String> = store.credentials.into_keys().collect();
        actual.sort();
        assert_eq!(actual, expected);
    }
}

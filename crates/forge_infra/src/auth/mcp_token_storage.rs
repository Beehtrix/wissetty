//! Token Storage Adapter for rmcp OAuth
//!
//! Implements rmcp's `CredentialStore` trait to persist credentials
//! using our McpCredentialStore.

use std::sync::Arc;

use async_trait::async_trait;
use forge_domain::Environment;
use rmcp::transport::auth::{CredentialStore, StoredCredentials};
use tokio::sync::Mutex;

use crate::auth::mcp_credentials::{
    McpClientRegistration, McpCredentialEntry, McpCredentialStore, McpOAuthTokens,
};

/// Adapter that implements rmcp's CredentialStore trait
/// using our file-based McpCredentialStore
pub struct McpTokenStorage {
    server_url: String,
    env: Environment,
    store: Arc<Mutex<Option<McpCredentialStore>>>,
}

impl McpTokenStorage {
    /// Create a new token storage adapter for a specific MCP server
    ///
    /// # Arguments
    /// * `server_url` - The URL of the MCP server (used as credential key)
    /// * `env` - The environment for file system paths
    pub fn new(server_url: String, env: Environment) -> Self {
        Self { server_url, env, store: Arc::new(Mutex::new(None)) }
    }

    /// Get the credential store, loading it if necessary
    async fn get_store(&self) -> anyhow::Result<McpCredentialStore> {
        let mut guard = self.store.lock().await;
        if guard.is_none() {
            *guard = Some(McpCredentialStore::load(&self.env).await?);
        }
        Ok(guard.as_ref().unwrap().clone())
    }

    /// Change the stored credentials and keep the new state. Entries of other
    /// servers stay as they are in the file at that moment.
    async fn update_store(
        &self,
        change: impl FnOnce(&mut McpCredentialStore) + Send + 'static,
    ) -> anyhow::Result<()> {
        let store = McpCredentialStore::update(&self.env, change).await?;
        *self.store.lock().await = Some(store);
        Ok(())
    }

    /// Load stored credentials for this server
    ///
    /// Returns the stored credential entry if one exists, or None.
    pub async fn load_credentials(&self) -> anyhow::Result<Option<McpCredentialEntry>> {
        let store = self.get_store().await?;
        Ok(store.get(&self.server_url).cloned())
    }

    /// Remove stored credentials for this server.
    pub async fn remove_credentials(&self) -> anyhow::Result<()> {
        let server_url = self.server_url.clone();
        self.update_store(move |store| store.remove(&server_url))
            .await
    }

    /// Remove only tokens while keeping client registration.
    /// Useful when tokens are expired/invalid but the client registration
    /// (from dynamic registration) is still valid.
    #[allow(dead_code)]
    pub async fn remove_tokens_only(&self) -> anyhow::Result<()> {
        let server_url = self.server_url.clone();
        self.update_store(move |store| {
            if let Some(entry) = store.credentials.get_mut(&server_url) {
                entry.tokens = McpOAuthTokens::default();
            }
        })
        .await
    }
}

#[async_trait]
impl CredentialStore for McpTokenStorage {
    /// Load credentials from storage
    ///
    /// Converts our file-based credentials to rmcp's StoredCredentials format.
    /// Preserves refresh_token and expiry information for token refresh.
    async fn load(&self) -> Result<Option<StoredCredentials>, rmcp::transport::auth::AuthError> {
        let store = self
            .get_store()
            .await
            .map_err(|e| rmcp::transport::auth::AuthError::InternalError(format!("{e:#}")))?;

        if let Some(entry) = store.get(&self.server_url) {
            use oauth2::basic::BasicTokenType;
            use oauth2::{AccessToken, RefreshToken};
            use rmcp::transport::auth::{OAuthTokenResponse, VendorExtraTokenFields};

            let access_token = AccessToken::new(entry.tokens.access_token.clone());
            let token_type = BasicTokenType::Bearer;
            let extra_fields = VendorExtraTokenFields::default();

            let mut token_response =
                OAuthTokenResponse::new(access_token, token_type, extra_fields);

            // Set refresh token if available
            if let Some(ref rt) = entry.tokens.refresh_token {
                token_response.set_refresh_token(Some(RefreshToken::new(rt.clone())));
            }

            // rmcp checks the expiry only when it knows both the lifetime and
            // the moment it counts from. The lifetime set here is what is left
            // as of now (zero for an expired token), so it has to be paired
            // with now.
            let token_received_at = entry.tokens.expires_at.map(|expires_at| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let remaining = std::time::Duration::from_secs(expires_at.saturating_sub(now));
                token_response.set_expires_in(Some(&remaining));
                now
            });

            Ok(Some(StoredCredentials::new(
                entry
                    .client_registration
                    .as_ref()
                    .map(|r| r.client_id.clone())
                    .unwrap_or_default(),
                Some(token_response),
                vec![],
                token_received_at,
            )))
        } else {
            Ok(None)
        }
    }

    /// Save credentials to storage
    ///
    /// Converts rmcp's StoredCredentials to our file-based format,
    /// preserving all token metadata including refresh_token, expiry,
    /// and client registration info.
    async fn save(
        &self,
        credentials: StoredCredentials,
    ) -> Result<(), rmcp::transport::auth::AuthError> {
        use oauth2::TokenResponse;

        let server_url = self.server_url.clone();
        self.update_store(move |store| {
            // Get existing entry to preserve client_secret and registration
            // info
            let existing = store.get(&server_url).cloned();

            let tokens = if let Some(ref response) = credentials.token_response {
                let access_token = response.access_token().secret().to_string();
                let refresh_token = response.refresh_token().map(|rt| rt.secret().to_string());
                let expires_at = response.expires_in().map(|d| {
                    (std::time::SystemTime::now() + d)
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs()
                });
                let scope = response.scopes().map(|scopes| {
                    scopes
                        .iter()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                });

                McpOAuthTokens {
                    access_token,
                    refresh_token: refresh_token.or_else(|| {
                        existing
                            .as_ref()
                            .and_then(|e| e.tokens.refresh_token.clone())
                    }),
                    expires_at,
                    scope,
                }
            } else {
                McpOAuthTokens {
                    access_token: String::new(),
                    refresh_token: None,
                    expires_at: None,
                    scope: None,
                }
            };

            // Preserve client_secret from dynamic registration
            let client_registration = if credentials.client_id.is_empty() {
                existing.and_then(|e| e.client_registration)
            } else {
                let existing_reg = existing
                    .as_ref()
                    .and_then(|e| e.client_registration.as_ref());
                Some(McpClientRegistration {
                    client_id: credentials.client_id,
                    client_secret: existing_reg.and_then(|r| r.client_secret.clone()),
                    client_id_issued_at: existing_reg.and_then(|r| r.client_id_issued_at),
                    client_secret_expires_at: existing_reg.and_then(|r| r.client_secret_expires_at),
                })
            };

            let entry = McpCredentialEntry { server_url, tokens, client_registration };

            store.set(entry);
        })
        .await
        .map_err(|e| rmcp::transport::auth::AuthError::InternalError(format!("{e:#}")))
    }

    /// Clear credentials from storage
    async fn clear(&self) -> Result<(), rmcp::transport::auth::AuthError> {
        self.remove_credentials()
            .await
            .map_err(|e| rmcp::transport::auth::AuthError::InternalError(format!("{e:#}")))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bstr::ByteSlice;
    use oauth2::TokenResponse;
    use pretty_assertions::assert_eq;
    use rmcp::transport::auth::{AuthError, AuthorizationManager};
    use tempfile::TempDir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    fn test_env() -> Environment {
        Environment {
            os: "test".to_string(),
            cwd: PathBuf::from("/tmp"),
            home: Some(PathBuf::from("/home/test")),
            shell: "bash".to_string(),
            base_path: PathBuf::from("/tmp/test-forge"),
        }
    }

    #[tokio::test]
    async fn test_token_storage_new() {
        let env = test_env();
        let storage = McpTokenStorage::new("https://example.com/mcp".to_string(), env);

        // Should start with no credentials
        let result = storage.load().await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// Stores a token with the given expiry and refresh token in `dir`.
    async fn storage_fixture(
        dir: &TempDir,
        server_url: &str,
        expires_at: Option<u64>,
        refresh_token: Option<&str>,
    ) -> anyhow::Result<McpTokenStorage> {
        let mut env = test_env();
        env.base_path = dir.path().to_path_buf();
        let entry = McpCredentialEntry {
            server_url: server_url.to_string(),
            tokens: McpOAuthTokens {
                access_token: "old-access".to_string(),
                refresh_token: refresh_token.map(str::to_string),
                expires_at,
                scope: None,
            },
            client_registration: Some(McpClientRegistration {
                client_id: "client".to_string(),
                client_secret: None,
                client_id_issued_at: None,
                client_secret_expires_at: None,
            }),
        };
        McpCredentialStore::update(&env, |store| store.set(entry)).await?;
        Ok(McpTokenStorage::new(server_url.to_string(), env))
    }

    /// Starts a local OAuth server that answers a refresh request with a new
    /// access token and no new refresh token. Returns its base URL.
    async fn oauth_server_fixture() -> anyhow::Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let url = base.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = String::new();
                let mut buf = [0u8; 4096];
                // Headers and body may arrive separately, so read until the
                // announced length is there.
                loop {
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    request.push_str(&buf.get(..n).unwrap_or(&[]).to_str_lossy());
                    let complete = request.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                        let length = head
                            .lines()
                            .filter_map(|line| line.split_once(':'))
                            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                            .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        body.len() >= length
                    });
                    if n == 0 || complete {
                        break;
                    }
                }
                let (status, body) =
                    if request.starts_with("GET /.well-known/oauth-authorization-server") {
                        (
                            "200 OK",
                            serde_json::json!({
                                "issuer": url,
                                "authorization_endpoint": format!("{url}/authorize"),
                                "token_endpoint": format!("{url}/token"),
                                "response_types_supported": ["code"],
                                "code_challenge_methods_supported": ["S256"],
                            }),
                        )
                    } else if request.starts_with("POST /token")
                        && request.contains("grant_type=refresh_token")
                        && request.contains("refresh_token=old-refresh")
                    {
                        (
                            "200 OK",
                            serde_json::json!({
                                "access_token": "new-access",
                                "token_type": "Bearer",
                                "expires_in": 3600,
                            }),
                        )
                    } else {
                        ("404 Not Found", serde_json::json!({}))
                    };
                let body = body.to_string();
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        Ok(base)
    }

    /// Asks rmcp for an access token the way the MCP client does.
    async fn access_token(url: &str, storage: McpTokenStorage) -> Result<String, AuthError> {
        let mut manager = AuthorizationManager::new(url).await?;
        manager.set_credential_store(storage);
        assert!(manager.initialize_from_store().await?);
        manager.get_access_token().await
    }

    #[tokio::test]
    async fn test_load_valid_token_keeps_expiry() {
        let dir = TempDir::new().unwrap();
        let expires_at = now() + 3600;
        let fixture = storage_fixture(&dir, "https://example.com/mcp", Some(expires_at), None)
            .await
            .unwrap();

        let actual = fixture.load().await.unwrap().unwrap();

        let actual = actual
            .token_response
            .unwrap()
            .expires_in()
            .unwrap()
            .as_secs()
            + actual.token_received_at.unwrap();
        let expected = expires_at;
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_load_token_without_expiry() {
        let dir = TempDir::new().unwrap();
        let fixture = storage_fixture(&dir, "https://example.com/mcp", None, None)
            .await
            .unwrap();

        let actual = fixture.load().await.unwrap().unwrap();

        let actual = (
            actual.token_response.unwrap().expires_in(),
            actual.token_received_at,
        );
        let expected = (None, None);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_valid_token_is_used_as_is() {
        let dir = TempDir::new().unwrap();
        let url = oauth_server_fixture().await.unwrap();
        let fixture = storage_fixture(&dir, &url, Some(now() + 3600), Some("old-refresh"))
            .await
            .unwrap();

        let actual = access_token(&url, fixture).await.unwrap();

        let expected = "old-access";
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_expired_token_is_refreshed_and_saved() {
        let dir = TempDir::new().unwrap();
        let url = oauth_server_fixture().await.unwrap();
        let fixture = storage_fixture(&dir, &url, Some(now() - 60), Some("old-refresh"))
            .await
            .unwrap();
        let env = fixture.env.clone();

        let actual = access_token(&url, fixture).await.unwrap();

        let saved = McpTokenStorage::new(url, env)
            .load_credentials()
            .await
            .unwrap()
            .unwrap()
            .tokens;
        assert!(saved.expires_at.unwrap() > now());
        let actual = (actual, saved.access_token, saved.refresh_token);
        let expected = (
            "new-access".to_string(),
            "new-access".to_string(),
            Some("old-refresh".to_string()),
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_expired_token_without_refresh_token_requires_login() {
        let dir = TempDir::new().unwrap();
        let url = oauth_server_fixture().await.unwrap();
        let fixture = storage_fixture(&dir, &url, Some(now() - 60), None)
            .await
            .unwrap();

        let actual = access_token(&url, fixture).await;

        assert!(matches!(actual, Err(AuthError::AuthorizationRequired)));
    }

    /// Credentials with the given access token, as rmcp saves them.
    fn credentials_fixture(access_token: &str) -> StoredCredentials {
        use oauth2::AccessToken;
        use oauth2::basic::BasicTokenType;
        use rmcp::transport::auth::{OAuthTokenResponse, VendorExtraTokenFields};

        let response = OAuthTokenResponse::new(
            AccessToken::new(access_token.to_string()),
            BasicTokenType::Bearer,
            VendorExtraTokenFields::default(),
        );
        StoredCredentials::new("client".to_string(), Some(response), vec![], None)
    }

    /// The access tokens in the file for each of the servers.
    async fn saved_tokens(env: &Environment, servers: &[&str]) -> Vec<Option<String>> {
        let store = McpCredentialStore::load(env).await.unwrap();
        servers
            .iter()
            .map(|url| {
                store
                    .get(url)
                    .map(|entry| entry.tokens.access_token.clone())
            })
            .collect()
    }

    #[tokio::test]
    async fn test_save_and_clear_keep_changes_of_other_servers() {
        let dir = TempDir::new().unwrap();
        let mut env = test_env();
        env.base_path = dir.path().to_path_buf();
        let servers = [
            "https://a.example",
            "https://b.example",
            "https://c.example",
        ];
        let [a, b, c] = servers.map(|url| McpTokenStorage::new(url.to_string(), env.clone()));
        // All three know the file from before the changes of the others
        for storage in [&a, &b, &c] {
            storage.load_credentials().await.unwrap();
        }

        a.save(credentials_fixture("new-a")).await.unwrap();
        b.save(credentials_fixture("new-b")).await.unwrap();
        c.clear().await.unwrap();

        let actual = saved_tokens(&env, &servers).await;
        let expected = vec![Some("new-a".to_string()), Some("new-b".to_string()), None];
        assert_eq!(actual, expected);
    }
}

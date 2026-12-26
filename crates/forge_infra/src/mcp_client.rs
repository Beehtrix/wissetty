use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock, RwLock};

use backon::{ExponentialBuilder, Retryable};
use bstr::ByteSlice;
use forge_app::McpClientInfra;
use forge_domain::{
    Environment, Image, McpHttpServer, McpOAuthConfig, McpOAuthSetting, McpServerConfig,
    ToolDefinition, ToolName, ToolOutput,
};
use http::{HeaderName, HeaderValue};
use rmcp::model::{CallToolRequestParams, ClientConfig, Implementation, InitializeRequestParams};
use rmcp::service::RunningService;
use rmcp::transport::auth::{
    AuthorizationManager, AuthorizationMetadata, AuthorizationSession, CredentialStore,
    OAuthClientConfig, StoredCredentials,
};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{AuthorizationRequest, StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use schemars::Schema;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::auth::McpTokenStorage;
use crate::error::Error;

const VERSION: &str = match option_env!("APP_VERSION") {
    Some(val) => val,
    None => env!("CARGO_PKG_VERSION"),
};

/// Redirect URI used when the server configuration does not set one.
const DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:8765/callback";

type RmcpClient = RunningService<RoleClient, InitializeRequestParams>;

#[derive(Clone)]
pub struct ForgeMcpClient {
    client: Arc<RwLock<Option<Arc<RmcpClient>>>>,
    config: McpServerConfig,
    env_vars: BTreeMap<String, String>,
    environment: Environment,
    resolved_config: Arc<OnceLock<anyhow::Result<McpServerConfig>>>,
}

impl ForgeMcpClient {
    pub fn new(
        config: McpServerConfig,
        env_vars: &BTreeMap<String, String>,
        environment: Environment,
    ) -> Self {
        Self {
            client: Default::default(),
            config,
            env_vars: env_vars.clone(),
            environment,
            resolved_config: Arc::new(OnceLock::new()),
        }
    }

    /// Gets the resolved configuration, lazily initializing templates if needed
    fn get_resolved_config(&self) -> anyhow::Result<&McpServerConfig> {
        self.resolved_config
            .get_or_init(|| match &self.config {
                McpServerConfig::Http(http) => {
                    resolve_http_templates(http.clone(), &self.env_vars).map(McpServerConfig::Http)
                }
                x => Ok(x.clone()),
            })
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))
    }

    fn client_info(&self) -> ClientConfig {
        ClientConfig::new(Default::default(), Implementation::new("Wissetty", VERSION))
    }

    /// Connects to the MCP server. If `force` is true, it will reconnect even
    /// if already connected.
    async fn connect(&self) -> anyhow::Result<Arc<RmcpClient>> {
        if let Some(client) = self.get_client() {
            Ok(client.clone())
        } else {
            let client = self.create_connection().await?;
            self.set_client(client.clone());
            Ok(client.clone())
        }
    }

    fn get_client(&self) -> Option<Arc<RmcpClient>> {
        self.client.read().ok().and_then(|guard| guard.clone())
    }

    fn set_client(&self, client: Arc<RmcpClient>) {
        if let Ok(mut guard) = self.client.write() {
            *guard = Some(client);
        }
    }

    async fn create_connection(&self) -> anyhow::Result<Arc<RmcpClient>> {
        let config = self.get_resolved_config()?;
        let client = match config {
            McpServerConfig::Stdio(stdio) => {
                let mut cmd = Command::new(stdio.command.clone());

                for (key, value) in &stdio.env {
                    cmd.env(key, value);
                }

                cmd.args(&stdio.args).kill_on_drop(true);

                // Use builder pattern to capture stderr
                let (transport, stderr) = TokioChildProcess::builder(cmd)
                    .stderr(std::process::Stdio::piped())
                    .spawn()?;

                // Spawn a task to drain stderr to prevent buffer overflow
                // If stderr fills up, the child process will block
                if let Some(stderr) = stderr {
                    tokio::spawn(async move {
                        let mut reader = BufReader::new(stderr).lines();
                        while let Ok(Some(line)) = reader.next_line().await {
                            tracing::warn!("MCP server stderr: {}", line);
                        }
                    });
                }
                Arc::new(self.client_info().serve(transport).await?)
            }
            McpServerConfig::Http(http) => {
                // Check if OAuth is explicitly disabled
                if http.is_oauth_disabled() {
                    // OAuth explicitly disabled - only try standard connection
                    Arc::new(self.create_standard_http_connection(http).await?)
                } else if let Some(oauth_config) = http.oauth_config() {
                    // OAuth explicitly configured - use it directly
                    // Do NOT allow interactive auth during normal connection
                    self.create_oauth_connection(http, oauth_config).await?
                } else {
                    // Auto-detect: try standard first, fall back to OAuth on
                    // auth errors
                    match self.create_standard_http_connection(http).await {
                        Ok(client) => Arc::new(client),
                        Err(e) => {
                            let error_str = e.to_string().to_lowercase();
                            if error_str.contains("401")
                                || error_str.contains("unauthorized")
                                || error_str.contains("authentication required")
                                || error_str.contains("auth required")
                                || error_str.contains("oauth")
                            {
                                tracing::info!(
                                    "Standard connection failed with auth error for: {}, trying stored credentials",
                                    http.url
                                );
                                // Try OAuth with stored credentials
                                // (non-interactive)
                                // If stored credentials exist, use them;
                                // otherwise error
                                self.create_oauth_connection(http, &McpOAuthConfig::default())
                                    .await?
                            } else {
                                return Err(e);
                            }
                        }
                    }
                }
            }
        };

        Ok(client)
    }

    /// Create a standard HTTP connection without OAuth
    async fn create_standard_http_connection(
        &self,
        http: &McpHttpServer,
    ) -> anyhow::Result<RmcpClient> {
        let config = StreamableHttpClientTransportConfig::with_uri(http.url.clone())
            .custom_headers(build_header_map(&http.headers));
        let transport = StreamableHttpClientTransport::from_config(config);
        Ok(self.client_info().serve(transport).await?)
    }

    /// Connects with the OAuth credentials stored by `mcp login`, refreshing
    /// the access token when it has expired.
    ///
    /// # Errors
    /// Returns an error that asks for `mcp login` if there is no usable token,
    /// or the connection error itself.
    async fn create_oauth_connection(
        &self,
        http: &McpHttpServer,
        oauth: &McpOAuthConfig,
    ) -> anyhow::Result<Arc<RmcpClient>> {
        match stored_access_token(&http.url, oauth, &self.environment).await {
            Ok(Some(token)) => {
                tracing::debug!("Using stored/refreshed OAuth token for: {}", http.url);
                return self.connect_with_token(http, &token).await;
            }
            Ok(None) => tracing::info!("No stored credentials for: {}", http.url),
            Err(e) => {
                tracing::warn!("Stored credentials unusable for {}: {}", http.url, e)
            }
        }

        Err(anyhow::anyhow!(
            "MCP server '{}' requires authentication. Run 'mcp login <name>' to authenticate.",
            http.url
        ))
    }

    /// Connect to an MCP server using a bearer token.
    ///
    /// Uses StreamableHTTP transport only - does NOT fall back to SSE
    /// since SSE transport doesn't support auth headers in the same way.
    /// Auth errors are transport-independent so falling back to SSE
    /// with the same auth issue would be pointless.
    async fn connect_with_token(
        &self,
        http: &McpHttpServer,
        token: &str,
    ) -> anyhow::Result<Arc<RmcpClient>> {
        let config =
            StreamableHttpClientTransportConfig::with_uri(http.url.clone()).auth_header(token);
        let transport = StreamableHttpClientTransport::from_config(config);
        Ok(Arc::new(self.client_info().serve(transport).await?))
    }

    async fn list(&self) -> anyhow::Result<Vec<ToolDefinition>> {
        let client = self.connect().await?;
        let tools = client.list_tools(None).await?;
        Ok(tools
            .tools
            .into_iter()
            .filter_map(|tool| {
                Some(
                    ToolDefinition::new(tool.name)
                        .description(tool.description.unwrap_or_default())
                        .input_schema(
                            serde_json::from_value::<Schema>(Value::Object(
                                tool.input_schema.as_ref().clone(),
                            ))
                            .ok()?,
                        ),
                )
            })
            .collect())
    }

    async fn call(&self, tool_name: &ToolName, input: &Value) -> anyhow::Result<ToolOutput> {
        let client = self.connect().await?;
        let result = client
            .call_tool({
                let mut params = CallToolRequestParams::new(Cow::Owned(tool_name.to_string()));
                if let Value::Object(args) = input {
                    params = params.with_arguments(args.clone());
                }
                params
            })
            .await?;

        let tool_contents: Vec<ToolOutput> = result
            .content
            .into_iter()
            .map(|content| match content {
                rmcp::model::ContentBlock::Text(raw_text_content) => {
                    Ok(ToolOutput::text(raw_text_content.text))
                }
                rmcp::model::ContentBlock::Image(raw_image_content) => Ok(ToolOutput::image(
                    Image::new_base64(raw_image_content.data, raw_image_content.mime_type.as_str()),
                )),
                rmcp::model::ContentBlock::Resource(_) => {
                    Err(Error::UnsupportedMcpResponse("Resource").into())
                }
                rmcp::model::ContentBlock::ResourceLink(_) => {
                    Err(Error::UnsupportedMcpResponse("ResourceLink").into())
                }
                rmcp::model::ContentBlock::Audio(_) => {
                    Err(Error::UnsupportedMcpResponse("Audio").into())
                }
                _ => Err(Error::UnsupportedMcpResponse("Unknown").into()),
            })
            .collect::<anyhow::Result<Vec<ToolOutput>>>()?;

        Ok(ToolOutput::from(tool_contents.into_iter())
            .is_error(result.is_error.unwrap_or_default()))
    }

    async fn attempt_with_retry<T, F>(&self, call: impl Fn() -> F) -> anyhow::Result<T>
    where
        F: Future<Output = anyhow::Result<T>>,
    {
        call.retry(
            ExponentialBuilder::default()
                .with_max_times(5)
                .with_jitter(),
        )
        .when(|err| {
            let is_transport = err
                .downcast_ref::<rmcp::ServiceError>()
                .map(|e| {
                    matches!(
                        e,
                        rmcp::ServiceError::TransportSend(_) | rmcp::ServiceError::TransportClosed
                    )
                })
                .unwrap_or(false);

            if is_transport && let Ok(mut guard) = self.client.write() {
                guard.take();
            }

            is_transport
        })
        .await
    }
}

#[async_trait::async_trait]
impl McpClientInfra for ForgeMcpClient {
    async fn list(&self) -> anyhow::Result<Vec<ToolDefinition>> {
        self.attempt_with_retry(|| self.list()).await
    }

    async fn call(&self, tool_name: &ToolName, input: Value) -> anyhow::Result<ToolOutput> {
        self.attempt_with_retry(|| self.call(tool_name, &input))
            .await
    }
}

/// Resolves mustache templates in McpHttpServer headers and in the OAuth client
/// id and secret using Handlebars and provided environment variables
fn resolve_http_templates(
    mut http: McpHttpServer,
    env_vars: &BTreeMap<String, String>,
) -> anyhow::Result<McpHttpServer> {
    let handlebars = forge_app::TemplateEngine::handlebar_instance();

    // Create template data with env variables nested under "env"
    let template_data = serde_json::json!({"env": env_vars});

    let oauth_values = match &mut http.oauth {
        McpOAuthSetting::Configured(oauth) => vec![&mut oauth.client_id, &mut oauth.client_secret],
        McpOAuthSetting::AutoDetect | McpOAuthSetting::Disabled => vec![],
    };

    // Resolve templates in headers and OAuth client credentials
    for value in http
        .headers
        .values_mut()
        .chain(oauth_values.into_iter().flatten())
    {
        // Try to render the template, but keep original value if it fails
        if let Ok(resolved) = handlebars.render_template(value, &template_data) {
            *value = resolved;
        }
    }

    Ok(http)
}

fn build_header_map(
    headers: &BTreeMap<String, String>,
) -> std::collections::HashMap<HeaderName, HeaderValue> {
    headers
        .iter()
        .filter_map(|(k, v)| {
            let name = k.parse::<HeaderName>().ok()?;
            let val = v.parse::<HeaderValue>().ok()?;
            Some((name, val))
        })
        .collect()
}

/// Parameters an authorization server sends to the local OAuth callback.
#[derive(Debug, PartialEq)]
struct OAuthCallback {
    code: String,
    state: String,
    /// Issuer identifier (RFC 9207), which servers that advertise it require
    /// the client to check
    issuer: Option<String>,
}

impl OAuthCallback {
    /// Reads the callback parameters from the raw HTTP request.
    ///
    /// # Errors
    /// Returns an error if the server reported one, or if the code or the state
    /// is missing.
    fn from_request(request: &str) -> anyhow::Result<Self> {
        let first_line = request.lines().next().unwrap_or("");
        let path = first_line.split_whitespace().nth(1).unwrap_or("/");
        let query = path.split_once('?').map(|(_, query)| query).unwrap_or("");
        let mut params: std::collections::HashMap<String, String> =
            url::form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect();

        let code = params.remove("code").ok_or_else(|| {
            let error = params.get("error").map(|e| e.as_str()).unwrap_or("unknown");
            let desc = params
                .get("error_description")
                .map(|d| d.as_str())
                .unwrap_or("No description");
            anyhow::anyhow!("OAuth error: {} - {}", error, desc)
        })?;
        let state = params
            .remove("state")
            .ok_or_else(|| anyhow::anyhow!("Missing state parameter in OAuth callback"))?;

        Ok(Self { code, state, issuer: params.remove("iss") })
    }
}

/// Creates an authorization manager that uses the configured endpoints instead
/// of the discovered ones.
///
/// # Errors
/// Returns an error if the server URL is invalid, or if the server metadata is
/// needed and cannot be read.
async fn authorization_manager(
    server_url: &str,
    oauth: &McpOAuthConfig,
) -> anyhow::Result<AuthorizationManager> {
    let mut manager = AuthorizationManager::new(server_url)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to create OAuth manager: {}", e))?;

    let mut metadata = match manager.resolve_metadata().await {
        Ok(resolution) => resolution.metadata,
        // With both endpoints configured, discovery only adds details
        Err(e) if oauth.auth_url.is_some() && oauth.token_url.is_some() => {
            tracing::warn!("OAuth metadata discovery failed for {}: {}", server_url, e);
            AuthorizationMetadata::default()
        }
        Err(e) => return Err(anyhow::anyhow!("OAuth metadata discovery failed: {}", e)),
    };
    if let Some(auth_url) = &oauth.auth_url {
        metadata.authorization_endpoint = auth_url.clone();
    }
    if let Some(token_url) = &oauth.token_url {
        metadata.token_endpoint = token_url.clone();
    }
    manager.set_metadata(metadata);

    Ok(manager)
}

/// Returns the stored access token for a server, refreshed if it has expired,
/// or `None` if there are no stored credentials.
///
/// # Errors
/// Returns an error if the credentials cannot be read or refreshed.
async fn stored_access_token(
    server_url: &str,
    oauth: &McpOAuthConfig,
    env: &Environment,
) -> anyhow::Result<Option<String>> {
    let storage = McpTokenStorage::new(server_url.to_string(), env.clone());
    if storage.load_credentials().await?.is_none() {
        return Ok(None);
    }

    let mut manager = authorization_manager(server_url, oauth).await?;
    manager.set_credential_store(storage);
    if !manager.initialize_from_store().await? {
        return Ok(None);
    }

    // The store keeps only the id of the client, and a confidential client also
    // needs its secret to refresh the token
    if let Some(client_id) = &oauth.client_id {
        let redirect_uri = oauth
            .redirect_uri
            .as_deref()
            .unwrap_or(DEFAULT_REDIRECT_URI);
        let mut client =
            OAuthClientConfig::new(client_id, redirect_uri).with_scopes(oauth.scopes.clone());
        if let Some(secret) = &oauth.client_secret {
            client = client.with_client_secret(secret);
        }
        manager.configure_client(client)?;
    }

    Ok(Some(manager.get_access_token().await?))
}

/// Returns the local address on which to wait for the OAuth callback.
///
/// # Errors
/// Returns an error if the redirect URI is not an `http` address of this
/// machine, because the callback could not be received there.
fn callback_addr(redirect_uri: &str) -> anyhow::Result<SocketAddr> {
    let url: url::Url = redirect_uri
        .parse()
        .map_err(|e| anyhow::anyhow!("Invalid OAuth redirect URI '{}': {}", redirect_uri, e))?;
    let ip = match url.host() {
        Some(url::Host::Domain("localhost")) => Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        Some(url::Host::Ipv4(ip)) => Some(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => Some(IpAddr::V6(ip)),
        _ => None,
    };

    match (url.scheme(), ip, url.port_or_known_default()) {
        ("http", Some(ip), Some(port)) if ip.is_loopback() => Ok(SocketAddr::new(ip, port)),
        _ => Err(anyhow::anyhow!(
            "OAuth redirect URI '{}' must be an http address on localhost",
            redirect_uri
        )),
    }
}

/// Trigger OAuth authentication for a specific MCP server.
///
/// Runs the full OAuth flow: metadata discovery, dynamic registration unless
/// the server configuration names a client, browser-based authorization, and
/// token persistence.
///
/// # Arguments
/// * `http` - The MCP server to authenticate with, including its OAuth settings
/// * `env_vars` - Variables available to templates in the server configuration
/// * `env` - The environment for file system paths
///
/// # Errors
/// Returns an error if the OAuth settings are unusable, or if any step of the
/// flow fails.
pub async fn mcp_auth(
    http: &McpHttpServer,
    env_vars: &BTreeMap<String, String>,
    env: &Environment,
) -> anyhow::Result<()> {
    let http = resolve_http_templates(http.clone(), env_vars)?;
    let oauth = http.oauth_config().cloned().unwrap_or_default();

    authorize(&http.url, &oauth, env, |auth_url| {
        if let Err(e) = open::that(auth_url) {
            tracing::warn!("Failed to open browser: {}", e);
            eprintln!(
                "\nPlease open this URL in your browser to authenticate:\n{}\n",
                auth_url
            );
        } else {
            eprintln!("\nOpening browser for OAuth authentication...\n");
        }
    })
    .await
}

/// Runs the OAuth flow and stores the resulting credentials.
///
/// # Arguments
/// * `open_browser` - Called with the authorization URL once the callback
///   server is listening
async fn authorize(
    server_url: &str,
    oauth: &McpOAuthConfig,
    env: &Environment,
    open_browser: impl FnOnce(&str),
) -> anyhow::Result<()> {
    for (name, value) in [
        ("clientId", &oauth.client_id),
        ("clientSecret", &oauth.client_secret),
    ] {
        if value.as_ref().is_some_and(|value| value.contains("{{")) {
            return Err(anyhow::anyhow!(
                "OAuth setting '{}' could not be resolved. Is its environment variable set?",
                name
            ));
        }
    }

    // Listen first, so that a busy port is reported before a client is
    // registered
    let redirect_uri = oauth
        .redirect_uri
        .as_deref()
        .unwrap_or(DEFAULT_REDIRECT_URI);
    let addr = callback_addr(redirect_uri)?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to start OAuth callback server on {}: {}", addr, e))?;

    let mut request = AuthorizationRequest::new(redirect_uri)
        .with_scopes(oauth.scopes.iter().map(|s| s.as_str()))
        .with_client_name("Wissetty");
    if let Some(client_id) = &oauth.client_id {
        request = request.with_preregistered_client(client_id);
    }
    if let Some(client_secret) = &oauth.client_secret {
        request = request.with_client_secret(client_secret);
    }

    let manager = authorization_manager(server_url, oauth).await?;
    let session = AuthorizationSession::new(manager, request)
        .await
        .map_err(|(_, e)| anyhow::anyhow!("OAuth authorization flow failed: {}", e))?;

    open_browser(session.get_authorization_url());

    let timeout = tokio::time::Duration::from_secs(300);
    let (mut stream, _) = tokio::time::timeout(timeout, listener.accept())
        .await
        .map_err(|_| anyhow::anyhow!("OAuth callback timed out after 5 minutes"))?
        .map_err(|e| anyhow::anyhow!("Failed to accept OAuth callback: {}", e))?;

    // Read HTTP request and parse callback params
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await?;
    let request = buf.get(..n).unwrap_or(&[]).to_str_lossy();
    let callback = OAuthCallback::from_request(&request)?;

    // Send styled response
    let body = r#"<!doctype html><html><head><title>Wissetty - Authorization Successful</title></head><body style="font-family:-apple-system,sans-serif;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;background:#111827;color:#f9fafb;"><div style="text-align:center;"><h1>Authorization Successful</h1><p style="color:#d1d5db;">You can close this window and return to Wissetty.</p></div><script>setTimeout(()=>window.close(),2000)</script></body></html>"#;
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes()).await;

    // Exchange code for tokens
    session
        .handle_callback_with_issuer(&callback.code, &callback.state, callback.issuer.as_deref())
        .await
        .map_err(|e| anyhow::anyhow!("Failed to exchange authorization code: {}", e))?;

    // Save credentials
    let credentials = session
        .get_credentials()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to get credentials: {}", e))?;

    let save_store = McpTokenStorage::new(server_url.to_string(), env.clone());
    let stored = StoredCredentials::new(credentials.0, credentials.1, vec![], None);
    save_store
        .save(stored)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to save credentials: {}", e))?;

    Ok(())
}

/// Remove stored OAuth credentials for a specific MCP server.
///
/// # Arguments
/// * `server_url` - The URL of the MCP server to remove credentials for
/// * `env` - The environment for file system paths
pub async fn mcp_logout(server_url: &str, env: &Environment) -> anyhow::Result<()> {
    let storage = McpTokenStorage::new(server_url.to_string(), env.clone());
    storage.remove_credentials().await
}

/// Remove all stored MCP OAuth credentials.
///
/// # Arguments
/// * `env` - The environment for file system paths
pub async fn mcp_logout_all(env: &Environment) -> anyhow::Result<()> {
    use crate::auth::McpCredentialStore;
    let path = McpCredentialStore::credential_path(env);
    if path.exists() {
        tokio::fs::remove_file(&path).await?;
    }
    Ok(())
}

/// Get the auth status for a specific MCP server.
///
/// Returns one of: "authenticated", "expired", "not_authenticated"
///
/// # Arguments
/// * `server_url` - The URL of the MCP server
/// * `env` - The environment for file system paths
pub async fn mcp_auth_status(server_url: &str, env: &Environment) -> String {
    let storage = McpTokenStorage::new(server_url.to_string(), env.clone());
    match storage.load_credentials().await {
        Ok(Some(entry)) => {
            if let Some(expires_at) = entry.tokens.expires_at {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                if expires_at <= now {
                    if entry.tokens.refresh_token.is_some() {
                        "expired (has refresh token)".to_string()
                    } else {
                        "expired".to_string()
                    }
                } else {
                    "authenticated".to_string()
                }
            } else {
                "authenticated".to_string()
            }
        }
        Ok(None) => "not authenticated".to_string(),
        Err(_) => "unknown (error reading credentials)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use pretty_assertions::assert_eq;
    use tempfile::TempDir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;
    use crate::auth::{
        McpClientRegistration, McpCredentialEntry, McpCredentialStore, McpOAuthTokens,
    };

    #[test]
    fn test_oauth_callback_with_issuer() {
        let fixture = "GET /callback?code=abc%2F1&state=xyz&iss=https%3A%2F%2Fauth.example.com HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";

        let actual = OAuthCallback::from_request(fixture).unwrap();

        let expected = OAuthCallback {
            code: "abc/1".to_string(),
            state: "xyz".to_string(),
            issuer: Some("https://auth.example.com".to_string()),
        };
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_oauth_callback_without_issuer() {
        let fixture = "GET /callback?code=abc&state=xyz HTTP/1.1\r\n\r\n";

        let actual = OAuthCallback::from_request(fixture).unwrap();

        let expected = OAuthCallback {
            code: "abc".to_string(),
            state: "xyz".to_string(),
            issuer: None,
        };
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_oauth_callback_reports_server_error() {
        let fixture =
            "GET /callback?error=access_denied&error_description=No+access HTTP/1.1\r\n\r\n";

        let actual = OAuthCallback::from_request(fixture)
            .unwrap_err()
            .to_string();

        let expected = "OAuth error: access_denied - No access";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_resolve_http_templates_with_env() {
        let env_vars = BTreeMap::from([
            ("GH_TOKEN".to_string(), "secret_token_123".to_string()),
            ("API_KEY".to_string(), "api_key_456".to_string()),
        ]);

        let http = McpHttpServer {
            url: "https://api.example.com".to_string(),
            headers: BTreeMap::from([
                (
                    "Authorization".to_string(),
                    "Bearer {{env.GH_TOKEN}}".to_string(),
                ),
                ("X-API-Key".to_string(), "{{env.API_KEY}}".to_string()),
                ("Content-Type".to_string(), "application/json".to_string()),
            ]),
            timeout: None,
            disable: false,
            oauth: Default::default(),
            protocol_version: Default::default(),
        };

        let resolved = resolve_http_templates(http, &env_vars).unwrap();

        assert_eq!(
            resolved.headers.get("Authorization"),
            Some(&"Bearer secret_token_123".to_string())
        );
        assert_eq!(
            resolved.headers.get("X-API-Key"),
            Some(&"api_key_456".to_string())
        );
        assert_eq!(
            resolved.headers.get("Content-Type"),
            Some(&"application/json".to_string())
        );
    }

    #[test]
    fn test_resolve_http_templates_in_oauth_client() {
        let env_vars = BTreeMap::from([("SECRET".to_string(), "s3cret".to_string())]);
        let fixture = McpHttpServer {
            url: "https://api.example.com".to_string(),
            headers: BTreeMap::new(),
            timeout: None,
            disable: false,
            oauth: McpOAuthSetting::Configured(
                McpOAuthConfig::default()
                    .client_id("my-client")
                    .client_secret("{{env.SECRET}}"),
            ),
            protocol_version: Default::default(),
        };

        let actual = resolve_http_templates(fixture, &env_vars).unwrap().oauth;

        let expected = McpOAuthSetting::Configured(
            McpOAuthConfig::default()
                .client_id("my-client")
                .client_secret("s3cret"),
        );
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_callback_addr() {
        let fixture = [
            DEFAULT_REDIRECT_URI,
            "http://localhost:9000/cb",
            "http://[::1]:9000/cb",
            "https://localhost:9000/cb",
            "http://example.com:9000/cb",
            "http://192.168.0.1:9000/cb",
        ];

        let actual = fixture.map(|uri| callback_addr(uri).ok().map(|addr| addr.to_string()));

        let expected = [
            Some("127.0.0.1:8765".to_string()),
            Some("127.0.0.1:9000".to_string()),
            Some("[::1]:9000".to_string()),
            None,
            None,
            None,
        ];
        assert_eq!(actual, expected);
    }

    fn env_fixture(dir: &TempDir) -> Environment {
        Environment {
            os: "test".to_string(),
            cwd: dir.path().to_path_buf(),
            home: Some(dir.path().to_path_buf()),
            shell: "bash".to_string(),
            base_path: dir.path().to_path_buf(),
        }
    }

    /// Returns a redirect URI with a port that is currently free.
    async fn redirect_uri_fixture() -> anyhow::Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        Ok(format!("http://{}/cb", listener.local_addr()?))
    }

    /// Starts an OAuth server that accepts every client and records the
    /// requests it gets. Its metadata names `/authorize` and `/token`, and
    /// tokens are also issued at `/custom/token`.
    async fn oauth_server_fixture() -> anyhow::Result<(String, Arc<Mutex<Vec<String>>>)> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (url, log) = (base.clone(), requests.clone());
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
                let path = request.split_whitespace().nth(1).unwrap_or("").to_string();
                let (status, body) = match path.as_str() {
                    "/.well-known/oauth-authorization-server" => (
                        "200 OK",
                        serde_json::json!({
                            "issuer": url,
                            "authorization_endpoint": format!("{url}/authorize"),
                            "token_endpoint": format!("{url}/token"),
                            "registration_endpoint": format!("{url}/register"),
                            "response_types_supported": ["code"],
                            "code_challenge_methods_supported": ["S256"],
                        }),
                    ),
                    "/register" => (
                        "201 Created",
                        serde_json::json!({
                            "client_id": "registered-client",
                            "redirect_uris": [],
                        }),
                    ),
                    "/token" | "/custom/token" => (
                        "200 OK",
                        serde_json::json!({
                            "access_token": "new-access",
                            "token_type": "Bearer",
                            "expires_in": 3600,
                        }),
                    ),
                    _ => ("404 Not Found", serde_json::json!({})),
                };
                log.lock().unwrap().push(request);
                let body = body.to_string();
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        Ok((base, requests))
    }

    /// Logs in with a browser that approves at once. Returns the path and the
    /// chosen query parameters of the authorization URL it was given.
    async fn login(
        url: &str,
        oauth: &McpOAuthConfig,
        env: &Environment,
    ) -> anyhow::Result<(String, Vec<Option<String>>)> {
        let mut opened = None;
        authorize(url, oauth, env, |auth_url| {
            let auth_url: url::Url = auth_url.parse().unwrap();
            let params: BTreeMap<String, String> = auth_url.query_pairs().into_owned().collect();
            let mut callback: url::Url = params.get("redirect_uri").unwrap().parse().unwrap();
            callback
                .query_pairs_mut()
                .append_pair("code", "the-code")
                .append_pair("state", params.get("state").unwrap());
            tokio::spawn(reqwest::get(callback));
            opened = Some((
                auth_url.path().to_string(),
                ["client_id", "redirect_uri", "scope"]
                    .map(|name| params.get(name).cloned())
                    .to_vec(),
            ));
        })
        .await?;
        opened.ok_or_else(|| anyhow::anyhow!("The browser was not opened"))
    }

    /// Returns the path and the Authorization header of every POST request.
    fn posts(requests: &Mutex<Vec<String>>) -> Vec<(String, Option<String>)> {
        requests
            .lock()
            .unwrap()
            .iter()
            .filter_map(|request| {
                let path = request.strip_prefix("POST ")?.split_whitespace().next()?;
                let authorization = request
                    .lines()
                    .filter_map(|line| line.split_once(": "))
                    .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                    .map(|(_, value)| value.to_string());
                Some((path.to_string(), authorization))
            })
            .collect()
    }

    /// `my-client:my-secret` as HTTP Basic credentials.
    const BASIC_CREDENTIALS: &str = "Basic bXktY2xpZW50Om15LXNlY3JldA==";

    #[tokio::test]
    async fn test_login_uses_oauth_settings() {
        let dir = TempDir::new().unwrap();
        let env = env_fixture(&dir);
        let (url, requests) = oauth_server_fixture().await.unwrap();
        let redirect_uri = redirect_uri_fixture().await.unwrap();
        let fixture = McpOAuthConfig::default()
            .client_id("my-client")
            .client_secret("my-secret")
            .scopes(vec!["read".to_string(), "write".to_string()])
            .auth_url(format!("{url}/custom/authorize"))
            .token_url(format!("{url}/custom/token"))
            .redirect_uri(redirect_uri.clone());

        let opened = login(&url, &fixture, &env).await.unwrap();

        let token = stored_access_token(&url, &fixture, &env).await.unwrap();
        let actual = (opened, posts(&requests), token);
        let expected = (
            (
                "/custom/authorize".to_string(),
                vec![
                    Some("my-client".to_string()),
                    Some(redirect_uri),
                    Some("read write".to_string()),
                ],
            ),
            vec![(
                "/custom/token".to_string(),
                Some(BASIC_CREDENTIALS.to_string()),
            )],
            Some("new-access".to_string()),
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_login_registers_client_without_client_id() {
        let dir = TempDir::new().unwrap();
        let env = env_fixture(&dir);
        let (url, requests) = oauth_server_fixture().await.unwrap();
        let redirect_uri = redirect_uri_fixture().await.unwrap();
        let fixture = McpOAuthConfig::default().redirect_uri(redirect_uri.clone());

        let opened = login(&url, &fixture, &env).await.unwrap();

        let actual = (opened, posts(&requests));
        let expected = (
            (
                "/authorize".to_string(),
                vec![
                    Some("registered-client".to_string()),
                    Some(redirect_uri),
                    None,
                ],
            ),
            vec![
                ("/register".to_string(), None),
                ("/token".to_string(), None),
            ],
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_login_rejects_unresolved_secret() {
        let dir = TempDir::new().unwrap();
        let env = env_fixture(&dir);
        let fixture = McpOAuthConfig::default()
            .client_id("my-client")
            .client_secret("{{env.MISSING}}");

        let actual = login("https://example.com/mcp", &fixture, &env)
            .await
            .unwrap_err()
            .to_string();

        let expected = "OAuth setting 'clientSecret' could not be resolved. \
             Is its environment variable set?";
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_refresh_sends_client_secret() {
        let dir = TempDir::new().unwrap();
        let env = env_fixture(&dir);
        let (url, requests) = oauth_server_fixture().await.unwrap();
        let mut store = McpCredentialStore::default();
        store.set(McpCredentialEntry {
            server_url: url.clone(),
            tokens: McpOAuthTokens {
                access_token: "old-access".to_string(),
                refresh_token: Some("old-refresh".to_string()),
                expires_at: Some(1),
                scope: None,
            },
            client_registration: Some(McpClientRegistration {
                client_id: "my-client".to_string(),
                client_secret: None,
                client_id_issued_at: None,
                client_secret_expires_at: None,
            }),
        });
        store.save(&env).await.unwrap();
        let fixture = McpOAuthConfig::default()
            .client_id("my-client")
            .client_secret("my-secret");

        let token = stored_access_token(&url, &fixture, &env).await.unwrap();

        let actual = (token, posts(&requests));
        let expected = (
            Some("new-access".to_string()),
            vec![("/token".to_string(), Some(BASIC_CREDENTIALS.to_string()))],
        );
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_resolve_http_templates_missing_env_var() {
        let env_vars = BTreeMap::new(); // Empty env vars

        let http = McpHttpServer {
            url: "https://api.example.com".to_string(),
            headers: BTreeMap::from([(
                "Authorization".to_string(),
                "Bearer {{env.MISSING_VAR}}".to_string(),
            )]),
            timeout: None,
            disable: false,
            oauth: Default::default(),
            protocol_version: Default::default(),
        };

        let resolved = resolve_http_templates(http, &env_vars).unwrap();

        // Should keep original value if template rendering fails
        assert_eq!(
            resolved.headers.get("Authorization"),
            Some(&"Bearer {{env.MISSING_VAR}}".to_string())
        );
    }

    #[test]
    fn test_resolve_http_templates_preserves_url_and_disable() {
        let env_vars = BTreeMap::from([("TOKEN".to_string(), "test".to_string())]);

        let http = McpHttpServer {
            url: "https://test.example.com".to_string(),
            headers: BTreeMap::from([("Auth".to_string(), "{{env.TOKEN}}".to_string())]),
            timeout: None,
            disable: true,
            oauth: Default::default(),
            protocol_version: Default::default(),
        };

        let resolved = resolve_http_templates(http, &env_vars).unwrap();

        assert_eq!(resolved.url, "https://test.example.com");
        assert_eq!(resolved.disable, true);
        assert_eq!(resolved.headers.get("Auth"), Some(&"test".to_string()));
    }
}

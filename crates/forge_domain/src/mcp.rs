//!
//! Follows the design specifications of Claude's [.mcp.json](https://docs.anthropic.com/en/docs/claude-code/tutorials#set-up-model-context-protocol-mcp)

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::time::Duration;

use caseless::default_caseless_match_str;
use derive_more::{Deref, Display, From};
use derive_setters::Setters;
use merge::Merge;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use strum::IntoEnumIterator;
use strum_macros::{Display as StrumDisplay, EnumIter, EnumString};

use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    Local,
    User,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Hash)]
#[serde(untagged)]
pub enum McpServerConfig {
    Stdio(McpStdioServer),
    Http(McpHttpServer),
}

impl McpServerConfig {
    /// Create a new stdio-based MCP server
    pub fn new_stdio(
        command: impl Into<String>,
        args: Vec<String>,
        env: Option<BTreeMap<String, String>>,
    ) -> Self {
        Self::Stdio(McpStdioServer {
            command: command.into(),
            args,
            env: env.unwrap_or_default(),
            timeout: None,
            disable: false,
            protocol_version: McpProtocolVersionSetting::Unset,
            connect_timeout: McpConnectTimeout::default(),
        })
    }

    /// Create a new HTTP-based MCP server (auto-detects transport type)
    pub fn new_http(url: impl Into<String>) -> Self {
        Self::Http(McpHttpServer {
            url: url.into(),
            headers: BTreeMap::new(),
            timeout: None,
            disable: false,
            oauth: McpOAuthSetting::AutoDetect,
            protocol_version: McpProtocolVersionSetting::Unset,
            connect_timeout: McpConnectTimeout::default(),
        })
    }

    pub fn is_disabled(&self) -> bool {
        match self {
            McpServerConfig::Stdio(v) => v.disable,
            McpServerConfig::Http(v) => v.disable,
        }
    }

    /// Returns the type of MCP server as a string ("STDIO" or "HTTP")
    pub fn server_type(&self) -> &'static str {
        match self {
            McpServerConfig::Stdio(_) => "STDIO",
            McpServerConfig::Http(_) => "HTTP",
        }
    }

    /// Returns the protocol version to use for this server.
    ///
    /// # Errors
    /// Returns `Error::InvalidMcpProtocolVersion` if the configured value is
    /// not a supported version.
    pub fn protocol_version(&self) -> Result<McpProtocolVersion, Error> {
        match self {
            McpServerConfig::Stdio(v) => v.protocol_version.version(),
            McpServerConfig::Http(v) => v.protocol_version.version(),
        }
    }

    /// Returns the time limit for connecting to this server and reading its
    /// tools.
    pub fn connect_timeout(&self) -> Duration {
        match self {
            McpServerConfig::Stdio(v) => v.connect_timeout.duration(),
            McpServerConfig::Http(v) => v.connect_timeout.duration(),
        }
    }

    /// Returns the time limit for a tool call, or `None` if this server uses
    /// the general limit. The value 0 counts as not set.
    pub fn call_timeout(&self) -> Option<Duration> {
        match self {
            McpServerConfig::Stdio(v) => v.timeout,
            McpServerConfig::Http(v) => v.timeout,
        }
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
    }
}

/// MCP protocol versions that can be set for a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, StrumDisplay, EnumIter, EnumString)]
pub enum McpProtocolVersion {
    #[strum(serialize = "2024-11-05")]
    V2024_11_05,
    #[strum(serialize = "2025-03-26")]
    V2025_03_26,
    #[strum(serialize = "2025-06-18")]
    V2025_06_18,
    /// Newest version with the `initialize` handshake, used when none is set.
    #[strum(serialize = "2025-11-25")]
    V2025_11_25,
    /// Version without a handshake, which starts with `server/discover`.
    #[strum(serialize = "2026-07-28")]
    V2026_07_28,
}

impl McpProtocolVersion {
    /// Returns all versions as a comma-separated list for messages.
    pub fn allowed_values() -> String {
        Self::iter()
            .map(|version| version.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The `protocolVersion` of a server as written in the configuration.
///
/// The JSON value is kept without a check, so that an invalid one fails only
/// its own server and not the whole file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, From)]
#[serde(untagged)]
pub enum McpProtocolVersionSetting {
    /// The field is absent. An explicit `null` is a value and not absent.
    #[default]
    #[serde(skip_deserializing)]
    Unset,
    /// The value from the file, valid or not.
    Set(Value),
}

impl McpProtocolVersionSetting {
    /// Returns true if the field is absent.
    pub fn is_unset(&self) -> bool {
        matches!(self, Self::Unset)
    }

    /// Returns the version to use, `2025-11-25` if the field is absent.
    ///
    /// # Errors
    /// Returns `Error::InvalidMcpProtocolVersion` if the value is not a
    /// supported version.
    pub fn version(&self) -> Result<McpProtocolVersion, Error> {
        match self {
            Self::Unset => Ok(McpProtocolVersion::V2025_11_25),
            Self::Set(value) => value
                .as_str()
                .and_then(|version| version.parse().ok())
                .ok_or_else(|| Error::InvalidMcpProtocolVersion(value.clone())),
        }
    }
}

/// Adds nothing for an absent field, so that a new field does not change the
/// key of a configuration that does not use it.
impl Hash for McpProtocolVersionSetting {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if let Self::Set(value) = self {
            state.write_u8(0xFF);
            value.hash(state);
        }
    }
}

/// The `connectTimeout` of a server in seconds, as written in the
/// configuration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, From)]
#[from(u64)]
#[serde(transparent)]
pub struct McpConnectTimeout(Option<u64>);

impl McpConnectTimeout {
    const DEFAULT: Duration = Duration::from_secs(30);

    /// Returns true if the field is absent.
    pub fn is_unset(&self) -> bool {
        self.0.is_none()
    }

    /// Returns the limit to use, 30 seconds if the field is absent or 0.
    pub fn duration(&self) -> Duration {
        match self.0 {
            None | Some(0) => Self::DEFAULT,
            Some(seconds) => Duration::from_secs(seconds),
        }
    }
}

/// Adds nothing for an absent field, like [`McpProtocolVersionSetting`]. The
/// first byte differs from the one there, so the two fields cannot be confused.
impl Hash for McpConnectTimeout {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if let Some(seconds) = self.0 {
            state.write_u8(0xFE);
            seconds.hash(state);
        }
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize, Setters, PartialEq, Hash)]
#[setters(strip_option, into)]
pub struct McpStdioServer {
    /// Command to execute for starting this MCP server
    #[serde(skip_serializing_if = "String::is_empty")]
    pub command: String,

    /// Arguments to pass to the command
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,

    /// Environment variables to pass to the command
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,

    /// Timeout in seconds for tool calls to this MCP server
    /// If not specified, uses the `tool_timeout_secs` setting (300 by default)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,

    /// Disable it temporarily without having to
    /// remove it from the config.
    #[serde(default)]
    pub disable: bool,

    /// MCP protocol version to use with this server, `2025-11-25` by default.
    #[serde(
        rename = "protocolVersion",
        default,
        skip_serializing_if = "McpProtocolVersionSetting::is_unset"
    )]
    pub protocol_version: McpProtocolVersionSetting,

    /// Time limit in seconds for connecting and reading the tools, 30 by
    /// default.
    #[serde(
        rename = "connectTimeout",
        default,
        skip_serializing_if = "McpConnectTimeout::is_unset"
    )]
    pub connect_timeout: McpConnectTimeout,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize, Setters, PartialEq, Hash)]
#[setters(strip_option, into)]
pub struct McpHttpServer {
    /// Url of the MCP server (auto-detects HTTP vs SSE transport)
    #[serde(skip_serializing_if = "String::is_empty", alias = "serverUrl")]
    pub url: String,

    /// Optional headers for HTTP requests
    /// Supports mustache templates for environment variables: {{.env.VAR_NAME}}
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,

    /// Timeout in seconds for HTTP requests to this MCP server
    /// If not specified, uses the `tool_timeout_secs` setting (300 by default)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,

    /// Disable it temporarily without having to
    /// remove it from the config.
    #[serde(default)]
    pub disable: bool,

    /// OAuth 2.0 configuration for MCP server authentication.
    /// Supports three formats:
    /// - Absent/null: OAuth auto-detection via server 401 response
    /// - `false`: Explicitly disable OAuth (use API key/headers instead)
    /// - `{ ... }`: Explicit OAuth configuration (client_id, scopes, etc.)
    #[serde(
        default,
        skip_serializing_if = "McpOAuthSetting::is_default",
        deserialize_with = "McpOAuthSetting::deserialize_flexible",
        serialize_with = "McpOAuthSetting::serialize_flexible"
    )]
    pub oauth: McpOAuthSetting,

    /// MCP protocol version to use with this server, `2025-11-25` by default.
    #[serde(
        rename = "protocolVersion",
        default,
        skip_serializing_if = "McpProtocolVersionSetting::is_unset"
    )]
    pub protocol_version: McpProtocolVersionSetting,

    /// Time limit in seconds for connecting and reading the tools, 30 by
    /// default.
    #[serde(
        rename = "connectTimeout",
        default,
        skip_serializing_if = "McpConnectTimeout::is_unset"
    )]
    pub connect_timeout: McpConnectTimeout,
}

impl McpHttpServer {
    /// Returns true if OAuth is explicitly disabled for this server.
    pub fn is_oauth_disabled(&self) -> bool {
        matches!(self.oauth, McpOAuthSetting::Disabled)
    }

    /// Returns the OAuth config if OAuth is explicitly configured.
    pub fn oauth_config(&self) -> Option<&McpOAuthConfig> {
        match &self.oauth {
            McpOAuthSetting::Configured(config) => Some(config),
            _ => None,
        }
    }
}

/// Represents the OAuth setting for an MCP server.
/// Supports three states: auto-detect (default), explicitly disabled, or
/// explicitly configured.
#[derive(Debug, Clone, PartialEq, Hash, Default)]
pub enum McpOAuthSetting {
    /// No explicit OAuth config - auto-detect via server 401 response
    #[default]
    AutoDetect,
    /// OAuth explicitly disabled (`oauth: false`)
    Disabled,
    /// OAuth explicitly configured with parameters
    Configured(McpOAuthConfig),
}

impl McpOAuthSetting {
    /// Returns true if the setting is the default (AutoDetect).
    pub fn is_default(&self) -> bool {
        matches!(self, Self::AutoDetect)
    }

    /// Custom deserializer that accepts:
    /// - boolean `false` -> Disabled
    /// - boolean `true` -> AutoDetect
    /// - null/absent -> AutoDetect
    /// - object `{ ... }` -> Configured(McpOAuthConfig)
    fn deserialize_flexible<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de;

        struct McpOAuthSettingVisitor;

        impl<'de> de::Visitor<'de> for McpOAuthSettingVisitor {
            type Value = McpOAuthSetting;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a boolean or an OAuth config object")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Self::Value, E> {
                if v {
                    Ok(McpOAuthSetting::AutoDetect)
                } else {
                    Ok(McpOAuthSetting::Disabled)
                }
            }

            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(McpOAuthSetting::AutoDetect)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(McpOAuthSetting::AutoDetect)
            }

            fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                let config =
                    McpOAuthConfig::deserialize(de::value::MapAccessDeserializer::new(map))?;
                Ok(McpOAuthSetting::Configured(config))
            }
        }

        deserializer.deserialize_any(McpOAuthSettingVisitor)
    }

    /// Custom serializer:
    /// - AutoDetect -> skip (handled by skip_serializing_if)
    /// - Disabled -> `false`
    /// - Configured -> serialize the config object
    fn serialize_flexible<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::AutoDetect => serializer.serialize_none(),
            Self::Disabled => serializer.serialize_bool(false),
            Self::Configured(config) => config.serialize(serializer),
        }
    }
}

/// MCP OAuth 2.0 configuration.
/// Supports automatic OAuth configuration discovery from server metadata.
/// When auth_url/token_url are not provided, Wissetty will automatically
/// discover them using RFC 8414 OAuth 2.0 Authorization Server Metadata.
#[derive(Default, Debug, Clone, Serialize, Deserialize, Setters, PartialEq, Hash)]
#[setters(strip_option, into)]
#[serde(rename_all = "camelCase")]
pub struct McpOAuthConfig {
    /// Pre-registered OAuth client ID (optional for dynamic registration).
    /// If not provided, dynamic client registration will be attempted.
    /// May refer to an environment variable, like the server headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,

    /// Client secret for confidential clients. Requires a client ID.
    /// May refer to an environment variable, like the server headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,

    /// OAuth scopes to request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<String>,

    /// Authorization endpoint URL.
    /// If not provided, discovered automatically from server metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_url: Option<String>,

    /// Token endpoint URL.
    /// If not provided, discovered automatically from server metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_url: Option<String>,

    /// Redirect URI for OAuth callback. Must be an http address on localhost.
    /// Defaults to http://127.0.0.1:8765/callback.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect_uri: Option<String>,
}

#[derive(
    Clone, Display, Serialize, Deserialize, Debug, PartialEq, Hash, Eq, From, PartialOrd, Ord, Deref,
)]
pub struct ServerName(String);

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq, Hash, Merge)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpConfig {
    #[merge(strategy = std::collections::BTreeMap::extend)]
    #[serde(default)]
    pub mcp_servers: BTreeMap<ServerName, McpServerConfig>,
}

impl Deref for McpConfig {
    type Target = BTreeMap<ServerName, McpServerConfig>;

    fn deref(&self) -> &Self::Target {
        &self.mcp_servers
    }
}

impl From<BTreeMap<ServerName, McpServerConfig>> for McpConfig {
    fn from(mcp_servers: BTreeMap<ServerName, McpServerConfig>) -> Self {
        Self { mcp_servers }
    }
}

impl McpConfig {
    /// Compute a deterministic u64 identifier for this config.
    ///
    /// Uses FNV-64, which has no seed, so the same config has the same key
    /// after a restart. `BTreeMap` makes it independent of insertion order.
    /// A config with a given key can be constructed on purpose, so never use
    /// the key for a trust decision.
    pub fn cache_key(&self) -> u64 {
        let mut hasher = fnv::FnvHasher::default();
        Hash::hash(self, &mut hasher);
        hasher.finish()
    }

    /// Finds a server by name: the exact name, or the unique name that
    /// differs only in case under Unicode case folding. Returns `None`
    /// when no name matches or when several names differ only in case.
    pub fn find_server(&self, name: &str) -> Option<(ServerName, &McpServerConfig)> {
        if let Some(config) = self.mcp_servers.get(&ServerName::from(name.to_string())) {
            return Some((ServerName::from(name.to_string()), config));
        }
        let matches: Vec<(&ServerName, &McpServerConfig)> = self
            .mcp_servers
            .iter()
            .filter(|(key, _)| default_caseless_match_str(key.as_str(), name))
            .collect();
        match matches.as_slice() {
            [(key, config)] => Some((ServerName::from(key.to_string()), config)),
            // Absent or ambiguous: the caller lists the configured names
            _ => None,
        }
    }

    /// Returns every server name as it is written in the configuration.
    pub fn server_names(&self) -> Vec<String> {
        self.mcp_servers.keys().map(|key| key.to_string()).collect()
    }
}

/// Changes the `disable` setting of one server in the text of a `.mcp.json`.
/// The rest of the text stays as it is, also settings that are not known.
/// Returns `None` if the text does not contain the server.
///
/// # Arguments
/// * `text` - Content of the file
/// * `name` - Exact name of the server
/// * `disable` - New value of the setting
///
/// # Errors
/// Fails when the text is not a valid configuration.
pub fn set_mcp_server_disable(
    text: &str,
    name: &ServerName,
    disable: bool,
) -> serde_json::Result<Option<String>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Servers<'a> {
        #[serde(borrow, default)]
        mcp_servers: BTreeMap<String, &'a RawValue>,
    }

    let config: Servers = serde_json::from_str(text)?;
    let Some(server) = config.mcp_servers.get(name.as_str()) else {
        return Ok(None);
    };
    let server = server.get();
    let settings: BTreeMap<String, &RawValue> = serde_json::from_str(server)?;

    // A borrowed raw value is a part of `text`, so its address gives its place
    let position = |part: &str| part.as_ptr() as usize - text.as_ptr() as usize;
    let mut text = text.to_string();
    if let Some(value) = settings.get("disable") {
        let start = position(value.get());
        text.replace_range(start..start + value.get().len(), &disable.to_string());
    } else {
        // Goes before the first setting, on a line of its own if that has one
        let content = server.strip_prefix('{').unwrap_or(server);
        let settings = content.trim_start();
        let space = content.strip_suffix(settings).unwrap_or_default();
        let separator = if space.is_empty() { " " } else { space };
        text.insert_str(
            position(settings),
            &format!("\"disable\": {disable},{separator}"),
        );
    }
    Ok(Some(text))
}

/// The two choices presented to the user when an untrusted project-local
/// `.mcp.json` is detected at startup.
#[derive(Debug, Clone, PartialEq, Eq, StrumDisplay, EnumIter, EnumString)]
pub enum McpTrustResponse {
    /// Allow the servers and remember this decision across future sessions.
    /// The config hash is persisted so the prompt is skipped on next startup
    /// as long as the file has not changed.
    #[strum(to_string = "Accept")]
    Accept,
    /// Reject all servers from this config file.
    #[strum(to_string = "Reject")]
    Reject,
}

/// Persists accepted and rejected MCP config hashes across restarts. A path
/// maps to the hash of its content so that any change of the configuration
/// revokes the stored decision and triggers a new prompt. The hash must be a
/// cryptographic one, because the author of the file is not trusted.
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct McpTrustStore {
    #[serde(default)]
    trusted: std::collections::HashMap<String, String>,
    #[serde(default)]
    rejected: std::collections::HashMap<String, String>,
}

impl McpTrustStore {
    /// Returns true if the given path+hash pair has been previously accepted.
    pub fn is_trusted(&self, path: &std::path::Path, content_hash: &str) -> bool {
        self.trusted
            .get(&path.to_string_lossy().into_owned())
            .is_some_and(|stored| stored == content_hash)
    }

    /// Returns true if any version of the file at the given path is recorded as
    /// accepted.
    pub fn has_accepted_version(&self, path: &std::path::Path) -> bool {
        self.trusted
            .contains_key(&path.to_string_lossy().into_owned())
    }

    /// Returns true if the given path+hash pair has been previously rejected.
    pub fn is_rejected(&self, path: &std::path::Path, content_hash: &str) -> bool {
        self.rejected
            .get(&path.to_string_lossy().into_owned())
            .is_some_and(|stored| stored == content_hash)
    }

    /// Records an accepted trust decision for the given path and content hash.
    /// Clears any prior rejection for the same path.
    pub fn remember(&mut self, path: std::path::PathBuf, content_hash: String) {
        let key = path.to_string_lossy().into_owned();
        self.rejected.remove(&key);
        self.trusted.insert(key, content_hash);
    }

    /// Records a rejected trust decision for the given path and content hash.
    /// Clears any prior acceptance for the same path.
    pub fn reject(&mut self, path: std::path::PathBuf, content_hash: String) {
        let key = path.to_string_lossy().into_owned();
        self.trusted.remove(&key);
        self.rejected.insert(key, content_hash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_config_hash_consistency() {
        use pretty_assertions::assert_eq;

        // Create two identical configs
        let fixture1 = McpConfig {
            mcp_servers: BTreeMap::from([
                (
                    "server1".to_string().into(),
                    McpServerConfig::new_http("http://localhost:3000"),
                ),
                (
                    "server2".to_string().into(),
                    McpServerConfig::new_stdio("node", vec![], None),
                ),
            ]),
        };

        let fixture2 = McpConfig {
            mcp_servers: BTreeMap::from([
                (
                    "server1".to_string().into(),
                    McpServerConfig::new_http("http://localhost:3000"),
                ),
                (
                    "server2".to_string().into(),
                    McpServerConfig::new_stdio("node", vec![], None),
                ),
            ]),
        };

        // Hashes should be identical
        let actual = fixture1.cache_key();
        let expected = fixture2.cache_key();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_mcp_config_hash_is_stable() {
        // The stored tool list is found by this value
        let fixture = McpConfig {
            mcp_servers: BTreeMap::from([
                (
                    "server1".to_string().into(),
                    McpServerConfig::new_http("http://localhost:3000"),
                ),
                (
                    "server2".to_string().into(),
                    McpServerConfig::new_stdio("node", vec!["index.js".to_string()], None),
                ),
            ]),
        };

        let actual = fixture.cache_key();

        let expected = 14622380200696748212;
        assert_eq!(actual, expected);
    }

    /// Parses a configuration with one server, local or remote, that has the
    /// given `protocolVersion`.
    fn version_fixture(server: &str, version: Value) -> anyhow::Result<McpConfig> {
        let mut server: Value = serde_json::from_str(server)?;
        server["protocolVersion"] = version;
        Ok(serde_json::from_value(
            serde_json::json!({"mcpServers": {"server": server}}),
        )?)
    }

    fn versions(config: &McpConfig) -> Vec<Result<McpProtocolVersion, String>> {
        config
            .mcp_servers
            .values()
            .map(|server| server.protocol_version().map_err(|error| error.to_string()))
            .collect()
    }

    const LOCAL: &str = r#"{"command":"node"}"#;
    const REMOTE: &str = r#"{"url":"https://example.com/mcp"}"#;

    #[test]
    fn test_mcp_config_hash_without_protocol_version() {
        use pretty_assertions::assert_eq;

        // The expected values were computed before `protocolVersion` existed
        let fixture = [
            r#"{"mcpServers":{"local":{"command":"node","args":["index.js"],"env":{"KEY":"value"},"timeout":30}}}"#,
            r#"{"mcpServers":{"remote":{"url":"https://example.com/mcp","headers":{"X-Key":"value"},"timeout":30,"oauth":{"clientId":"client"}}}}"#,
            r#"{"mcpServers":{"remote":{"url":"https://example.com/mcp"}}}"#,
        ];

        let actual =
            fixture.map(|json| serde_json::from_str::<McpConfig>(json).unwrap().cache_key());

        let expected = [
            1416617860180293622,
            5301660165695730552,
            4874868726060661366,
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_mcp_config_hash_depends_on_protocol_version() {
        use pretty_assertions::assert_eq;

        for server in [LOCAL, REMOTE] {
            let unset = format!(r#"{{"mcpServers":{{"server":{server}}}}}"#);
            let fixture = [
                serde_json::from_str(&unset).unwrap(),
                version_fixture(server, "2025-11-25".into()).unwrap(),
                version_fixture(server, "2026-07-28".into()).unwrap(),
                version_fixture(server, Value::Null).unwrap(),
            ];

            let actual = fixture
                .iter()
                .map(McpConfig::cache_key)
                .collect::<std::collections::BTreeSet<_>>()
                .len();

            let expected = fixture.len();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_mcp_config_hash_depends_on_connect_timeout() {
        use pretty_assertions::assert_eq;

        for server in [LOCAL, REMOTE] {
            let fixture = ["", r#","connectTimeout":5"#, r#","connectTimeout":60"#].map(|field| {
                let server = server.replace('}', &format!("{field}}}"));
                let json = format!(r#"{{"mcpServers":{{"server":{server}}}}}"#);
                serde_json::from_str::<McpConfig>(&json).unwrap()
            });

            let actual = fixture
                .iter()
                .map(McpConfig::cache_key)
                .collect::<std::collections::BTreeSet<_>>()
                .len();

            let expected = fixture.len();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_timeouts_of_a_server() {
        use pretty_assertions::assert_eq;

        for server in [LOCAL, REMOTE] {
            let fixture = [
                "",
                r#","connectTimeout":0,"timeout":0"#,
                r#","connectTimeout":5,"timeout":7"#,
            ]
            .map(|fields| {
                let json = server.replace('}', &format!("{fields}}}"));
                serde_json::from_str::<McpServerConfig>(&json).unwrap()
            });

            let actual = fixture.map(|config| (config.connect_timeout(), config.call_timeout()));

            let expected = [
                (Duration::from_secs(30), None),
                (Duration::from_secs(30), None),
                (Duration::from_secs(5), Some(Duration::from_secs(7))),
            ];
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_protocol_version_allowed_values() {
        use pretty_assertions::assert_eq;

        for server in [LOCAL, REMOTE] {
            let fixture = [
                "2024-11-05",
                "2025-03-26",
                "2025-06-18",
                "2025-11-25",
                "2026-07-28",
            ];

            let actual =
                fixture.map(|version| versions(&version_fixture(server, version.into()).unwrap()));

            let expected = [
                vec![Ok(McpProtocolVersion::V2024_11_05)],
                vec![Ok(McpProtocolVersion::V2025_03_26)],
                vec![Ok(McpProtocolVersion::V2025_06_18)],
                vec![Ok(McpProtocolVersion::V2025_11_25)],
                vec![Ok(McpProtocolVersion::V2026_07_28)],
            ];
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_protocol_version_default() {
        use pretty_assertions::assert_eq;

        let fixture = format!(r#"{{"mcpServers":{{"a":{LOCAL},"b":{REMOTE}}}}}"#);

        let actual = versions(&serde_json::from_str(&fixture).unwrap());

        let expected = vec![Ok(McpProtocolVersion::V2025_11_25); 2];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_protocol_version_invalid_value_fails_only_its_server() {
        use pretty_assertions::assert_eq;

        for value in ["\"2025-01-01\"", "null", "20251125", "{\"a\":1}"] {
            let fixture = format!(
                r#"{{"mcpServers":{{
                    "a":{{"command":"node","protocolVersion":{value}}},
                    "b":{{"url":"https://example.com/mcp","protocolVersion":{value}}},
                    "c":{LOCAL}
                }}}}"#
            );

            let actual = versions(&serde_json::from_str(&fixture).unwrap());

            let error = format!(
                "Invalid protocolVersion {value}. Allowed values: \
                 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25, 2026-07-28"
            );
            let expected = vec![
                Err(error.clone()),
                Err(error),
                Ok(McpProtocolVersion::V2025_11_25),
            ];
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_protocol_version_round_trip() {
        use pretty_assertions::assert_eq;

        // `disable` is always written
        let fixture = serde_json::json!({"mcpServers": {
            "a": {"command": "node", "disable": false, "protocolVersion": "2026-07-28"},
            "b": {"url": "https://example.com", "disable": false, "protocolVersion": "2024-11-05"},
            "c": {"command": "node", "disable": false, "protocolVersion": null},
            "d": {"url": "https://example.com", "disable": false, "protocolVersion": 5},
            "e": {"command": "node", "disable": false},
            "f": {"url": "https://example.com", "disable": false},
        }});

        let config: McpConfig = serde_json::from_value(fixture.clone()).unwrap();
        let actual = serde_json::to_value(config).unwrap();

        let expected = fixture;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_mcp_config_hash_different_configs() {
        use pretty_assertions::assert_ne;

        // Create two different configs
        let fixture1 = McpConfig {
            mcp_servers: BTreeMap::from([(
                "server1".to_string().into(),
                McpServerConfig::new_http("http://localhost:3000"),
            )]),
        };

        let fixture2 = McpConfig {
            mcp_servers: BTreeMap::from([(
                "server1".to_string().into(),
                McpServerConfig::new_http("http://localhost:3001"),
            )]),
        };

        // Hashes should be different
        let actual = fixture1.cache_key();
        let expected = fixture2.cache_key();
        assert_ne!(actual, expected);
    }

    #[test]
    fn test_mcp_config_hash_insertion_order_independent() {
        use pretty_assertions::assert_eq;

        // Create config with servers in one order
        let fixture1 = McpConfig {
            mcp_servers: BTreeMap::from([
                (
                    "a_server".to_string().into(),
                    McpServerConfig::new_http("http://a"),
                ),
                (
                    "z_server".to_string().into(),
                    McpServerConfig::new_http("http://z"),
                ),
            ]),
        };

        // Create config with servers in different order (BTreeMap sorts by key)
        let fixture2 = McpConfig {
            mcp_servers: BTreeMap::from([
                (
                    "z_server".to_string().into(),
                    McpServerConfig::new_http("http://z"),
                ),
                (
                    "a_server".to_string().into(),
                    McpServerConfig::new_http("http://a"),
                ),
            ]),
        };

        // Hashes should be identical because BTreeMap maintains sorted order
        let actual = fixture1.cache_key();
        let expected = fixture2.cache_key();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_mcp_server_config_disabled() {
        let server = McpStdioServer { disable: true, ..Default::default() };

        let config = McpServerConfig::Stdio(server);
        assert!(config.is_disabled());

        let sse_server = McpHttpServer { disable: false, ..Default::default() };

        let config = McpServerConfig::Http(sse_server);
        assert!(!config.is_disabled());
    }

    #[test]
    fn test_mcp_config_deserialization_valid() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "test_server": {
                    "command": "node",
                    "args": ["server.js"]
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();
        let expected = McpConfig {
            mcp_servers: BTreeMap::from([(
                "test_server".to_string().into(),
                McpServerConfig::new_stdio("node", vec!["server.js".to_string()], None),
            )]),
        };

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_mcp_config_deserialization_empty_object() {
        let json = "{}";
        let result = serde_json::from_str::<McpConfig>(json);

        assert!(result.is_ok());
    }

    #[test]
    fn test_mcp_config_deserialization_wrong_field_name() {
        let json = r#"{"servers": {"test": {}}}"#;
        let result = serde_json::from_str::<McpConfig>(json);

        assert!(result.is_err());
    }

    #[test]
    fn test_mcp_config_deserialization_null_mcp_servers() {
        let json = r#"{"mcpServers": null}"#;
        let result = serde_json::from_str::<McpConfig>(json);

        assert!(result.is_err());
    }

    #[test]
    fn test_http_server_with_headers() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "github": {
                    "url": "https://api.githubcopilot.com/mcp/",
                    "headers": {
                        "Authorization": "Bearer test_token",
                        "Content-Type": "application/json"
                    }
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();

        match actual.mcp_servers.get(&"github".to_string().into()) {
            Some(McpServerConfig::Http(server)) => {
                assert_eq!(server.url, "https://api.githubcopilot.com/mcp/");
                assert_eq!(server.headers.len(), 2);
                assert_eq!(
                    server.headers.get("Authorization"),
                    Some(&"Bearer test_token".to_string())
                );
            }
            _ => panic!("Expected Http variant"),
        }
    }

    #[test]
    fn test_http_server_with_timeout() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "slow-server": {
                    "url": "https://api.example.com/mcp/",
                    "timeout": 600
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();

        match actual.mcp_servers.get(&"slow-server".to_string().into()) {
            Some(McpServerConfig::Http(server)) => {
                assert_eq!(server.url, "https://api.example.com/mcp/");
                assert_eq!(server.timeout, Some(600));
            }
            _ => panic!("Expected Http variant"),
        }
    }

    #[test]
    fn test_http_server_without_timeout() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "fast-server": {
                    "url": "https://api.example.com/mcp/"
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();

        match actual.mcp_servers.get(&"fast-server".to_string().into()) {
            Some(McpServerConfig::Http(server)) => {
                assert_eq!(server.url, "https://api.example.com/mcp/");
                assert_eq!(server.timeout, None);
            }
            _ => panic!("Expected Http variant"),
        }
    }

    #[test]
    fn test_server_type() {
        use fake::{Fake, Faker};
        use pretty_assertions::assert_eq;

        let command: String = Faker.fake();
        let stdio_server = McpServerConfig::new_stdio(&command, vec![], None);
        let actual = stdio_server.server_type();
        let expected = "STDIO";
        assert_eq!(actual, expected);

        let url: String = format!("https://{}.example.com", Faker.fake::<String>());
        let http_server = McpServerConfig::new_http(&url);
        let actual = http_server.server_type();
        let expected = "HTTP";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_stdio_server_with_timeout() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "slow-stdio-server": {
                    "command": "node",
                    "args": ["server.js"],
                    "timeout": 600
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();

        match actual
            .mcp_servers
            .get(&"slow-stdio-server".to_string().into())
        {
            Some(McpServerConfig::Stdio(server)) => {
                assert_eq!(server.command, "node");
                assert_eq!(server.args, vec!["server.js"]);
                assert_eq!(server.timeout, Some(600));
            }
            _ => panic!("Expected Stdio variant"),
        }
    }

    /// A configuration with one HTTP server per name.
    fn names_fixture(names: &[&str]) -> McpConfig {
        McpConfig {
            mcp_servers: names
                .iter()
                .map(|name| {
                    (
                        ServerName::from(name.to_string()),
                        McpServerConfig::new_http(format!("https://{name}.example.com")),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn test_find_server_matches_a_name_ignoring_case() {
        use pretty_assertions::assert_eq;

        // Pairs where the case change is not one letter: É/é, ß/ẞ, sigma
        let fixture = names_fixture(&["café", "Straße", "ΟΣ", "Straße-ΟΣ"]);

        let actual = ["CAFÉ", "STRAẞE", "οσ", "STRAẞE-οσ"]
            .map(|name| {
                fixture
                    .find_server(name)
                    .map(|(name, server)| (name.to_string(), server.server_type().to_string()))
            })
            .to_vec();

        let expected = vec![
            Some(("café".to_string(), "HTTP".to_string())),
            Some(("Straße".to_string(), "HTTP".to_string())),
            Some(("ΟΣ".to_string(), "HTTP".to_string())),
            Some(("Straße-ΟΣ".to_string(), "HTTP".to_string())),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_find_server_exact_name_wins() {
        use pretty_assertions::assert_eq;

        let fixture = names_fixture(&["eu", "EU"]);

        let actual = fixture.find_server("EU").map(|(name, _)| name.to_string());

        let expected = Some("EU".to_string());
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_find_server_ambiguous_name_is_none() {
        let fixture = names_fixture(&["eu", "EU"]);

        let actual = fixture.find_server("eU");

        assert!(actual.is_none());
    }

    #[test]
    fn test_find_server_ambiguous_greek_theta_is_none() {
        // Both thetas share one case fold, so the name matches both
        let fixture = names_fixture(&["ϑ", "Θ"]);

        let actual = fixture.find_server("ϴ");

        assert!(actual.is_none());
    }

    #[test]
    fn test_find_server_unknown_name_is_none() {
        let fixture = names_fixture(&["eurocash"]);

        let actual = fixture.find_server("nope");

        assert!(actual.is_none());
    }

    #[test]
    fn test_server_names_lists_configured_names() {
        use pretty_assertions::assert_eq;

        let fixture = names_fixture(&["eurocash", "memory"]);

        let actual = fixture.server_names();

        let expected = vec!["eurocash".to_string(), "memory".to_string()];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_stdio_server_without_timeout() {
        use pretty_assertions::assert_eq;

        let json = r#"{
            "mcpServers": {
                "fast-stdio-server": {
                    "command": "node",
                    "args": ["server.js"]
                }
            }
        }"#;

        let actual: McpConfig = serde_json::from_str(json).unwrap();

        match actual
            .mcp_servers
            .get(&"fast-stdio-server".to_string().into())
        {
            Some(McpServerConfig::Stdio(server)) => {
                assert_eq!(server.command, "node");
                assert_eq!(server.timeout, None);
            }
            _ => panic!("Expected Stdio variant"),
        }
    }

    const TOGGLE_FIXTURE: &str = r#"{
  "mcpServers": {
    "tracker": {
      "url": "https://example.com/mcp",
      "note": "disable",
      "disable" : false
    },
    "caf\u00e9": {"command": "npx", "env": {"disable": "no"}},
    "db": {
        "command": "db"
    }
  }
}
"#;

    #[test]
    fn test_set_mcp_server_disable_changes_only_this_setting() {
        use pretty_assertions::assert_eq;

        let fixture = ["tracker", "café", "db"].map(|name| ServerName::from(name.to_string()));

        let actual = fixture.map(|name| {
            set_mcp_server_disable(TOGGLE_FIXTURE, &name, true)
                .unwrap()
                .unwrap()
        });

        let expected = [
            ("\"disable\" : false", "\"disable\" : true"),
            (
                "{\"command\": \"npx\"",
                "{\"disable\": true, \"command\": \"npx\"",
            ),
            (
                "        \"command\": \"db\"",
                "        \"disable\": true,\n        \"command\": \"db\"",
            ),
        ]
        .map(|(old, new)| TOGGLE_FIXTURE.replace(old, new));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_set_mcp_server_disable_without_the_server() {
        use pretty_assertions::assert_eq;

        let fixture = ServerName::from("DB".to_string());
        let actual = set_mcp_server_disable(TOGGLE_FIXTURE, &fixture, true).unwrap();
        let expected = None;
        assert_eq!(actual, expected);
    }
}

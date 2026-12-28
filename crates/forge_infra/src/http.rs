use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use bytes::Bytes;
use forge_app::HttpInfra;
use forge_config::ForgeConfig;
use forge_eventsource::{EventSource, RequestBuilderExt};
use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{Client, Response, StatusCode, Url};
use tracing::debug;

const VERSION: &str = match option_env!("APP_VERSION") {
    None => env!("CARGO_PKG_VERSION"),
    Some(v) => v,
};

pub struct ForgeHttpInfra<F> {
    client: Client,
    debug_requests: Option<PathBuf>,
    file: Arc<F>,
}

impl<F: forge_app::FileWriterInfra + 'static> ForgeHttpInfra<F> {
    /// Creates a new [`ForgeHttpInfra`] from a resolved [`ForgeConfig`].
    pub fn new(config: ForgeConfig, file_writer: Arc<F>) -> Self {
        Self {
            debug_requests: config.debug_requests,
            client: forge_app::http_client_builder(config.http.as_ref())
                .build()
                .unwrap(),
            file: file_writer,
        }
    }

    async fn get(&self, url: &Url, headers: Option<HeaderMap>) -> anyhow::Result<Response> {
        self.execute_request("GET", url, |client| {
            client.get(url.clone()).headers(self.headers(headers))
        })
        .await
    }

    async fn post(
        &self,
        url: &Url,
        headers: Option<HeaderMap>,
        body: Bytes,
    ) -> anyhow::Result<Response> {
        let mut request_headers = self.headers(headers);
        request_headers.insert("Content-Type", HeaderValue::from_static("application/json"));

        self.write_debug_request(&body);

        self.execute_request("POST", url, |client| {
            client.post(url.clone()).headers(request_headers).body(body)
        })
        .await
    }

    async fn delete(&self, url: &Url) -> anyhow::Result<Response> {
        self.execute_request("DELETE", url, |client| {
            client.delete(url.clone()).headers(self.headers(None))
        })
        .await
    }

    /// Generic helper method to execute HTTP requests with consistent error
    /// handling
    async fn execute_request<B>(
        &self,
        method: &str,
        url: &Url,
        request_builder: B,
    ) -> anyhow::Result<Response>
    where
        B: FnOnce(&Client) -> reqwest::RequestBuilder,
    {
        let response = request_builder(&self.client)
            .send()
            .await
            .with_context(|| format_http_context(None, method, url))?;

        let status = response.status();
        if !status.is_success() {
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unable to read response body".to_string());
            return Err(anyhow::Error::from(
                forge_app::dto::openai::Error::InvalidStatusCode(status.as_u16()),
            ))
            .context(error_body)
            .with_context(|| format_http_context(Some(status), method, url));
        }

        Ok(response)
    }

    // OpenRouter optional headers ref: https://openrouter.ai/docs/api-reference/overview#headers
    // - `HTTP-Referer`: Identifies your app on openrouter.ai
    // - `X-Title`: Sets/modifies your app's title
    fn headers(&self, headers: Option<HeaderMap>) -> HeaderMap {
        let mut headers = headers.unwrap_or_default();
        // These headers only identify the app, so a value of the provider wins
        if !headers.contains_key("User-Agent") {
            headers.insert("User-Agent", HeaderValue::from_static("Wissetty"));
        }
        if !headers.contains_key("X-Title") {
            headers.insert("X-Title", HeaderValue::from_static("wissetty"));
        }
        headers.insert(
            "x-app-version",
            HeaderValue::from_str(format!("v{VERSION}").as_str())
                .unwrap_or(HeaderValue::from_static("v0.1.0-dev")),
        );
        if !headers.contains_key("HTTP-Referer") {
            headers.insert(
                "HTTP-Referer",
                HeaderValue::from_static("https://github.com/aigentist/wissetty"),
            );
        }
        headers.insert(
            reqwest::header::CONNECTION,
            HeaderValue::from_static("keep-alive"),
        );
        debug!(headers = ?sanitize_headers(&headers), "Request Headers");
        headers
    }
}

/// Sanitizes headers for logging by redacting the values of headers whose name
/// suggests a secret, such as authorization tokens, API keys and cookies. Users
/// can set headers with any name, so a fixed list of names is not enough.
///
/// # Arguments
///
/// * `headers` - The headers of the request
pub fn sanitize_headers(headers: &HeaderMap) -> HeaderMap {
    let sensitive_parts = [
        "auth",
        "key",
        "token",
        "secret",
        "password",
        "credential",
        "cookie",
    ];
    headers
        .iter()
        .map(|(name, value)| {
            // Header names are always lowercase in a HeaderMap
            let value_str = if sensitive_parts
                .iter()
                .any(|part| name.as_str().contains(part))
            {
                HeaderValue::from_static("[REDACTED]")
            } else {
                value.clone()
            };
            (name.clone(), value_str)
        })
        .collect()
}

impl<F: forge_app::FileWriterInfra + 'static> ForgeHttpInfra<F> {
    fn write_debug_request(&self, body: &Bytes) {
        if let Some(debug_path) = &self.debug_requests {
            let file_writer = self.file.clone();
            let body_clone = body.clone();
            let debug_path = debug_path.clone();
            tokio::spawn(async move {
                let mut data = body_clone.to_vec();
                data.push(b'\n');
                let _ = file_writer.append(&debug_path, Bytes::from(data)).await;
            });
        }
    }

    async fn eventsource(
        &self,
        url: &Url,
        headers: Option<HeaderMap>,
        body: Bytes,
    ) -> anyhow::Result<EventSource> {
        let mut request_headers = self.headers(headers);
        request_headers.insert("Content-Type", HeaderValue::from_static("application/json"));

        self.write_debug_request(&body);

        self.client
            .post(url.clone())
            .headers(request_headers)
            .body(body)
            .eventsource()
            .with_context(|| format_http_context(None, "POST (EventSource)", url))
    }
}

/// Helper function to format HTTP request/response context for logging and
/// error reporting
fn format_http_context<U: AsRef<str>>(status: Option<StatusCode>, method: &str, url: U) -> String {
    if let Some(status) = status {
        format!("{} {} {}", status.as_u16(), method, url.as_ref())
    } else {
        format!("{} {}", method, url.as_ref())
    }
}

#[async_trait::async_trait]
impl<F: forge_app::FileWriterInfra + 'static> HttpInfra for ForgeHttpInfra<F> {
    async fn http_get(&self, url: &Url, headers: Option<HeaderMap>) -> anyhow::Result<Response> {
        self.get(url, headers).await
    }

    async fn http_post(
        &self,
        url: &Url,
        headers: Option<HeaderMap>,
        body: Bytes,
    ) -> anyhow::Result<Response> {
        self.post(url, headers, body).await
    }

    async fn http_delete(&self, url: &Url) -> anyhow::Result<Response> {
        self.delete(url).await
    }

    async fn http_eventsource(
        &self,
        url: &Url,
        headers: Option<HeaderMap>,
        body: Bytes,
    ) -> anyhow::Result<EventSource> {
        self.eventsource(url, headers, body).await
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use fake::{Fake, Faker};
    use forge_app::FileWriterInfra;
    use forge_config::ForgeConfig;
    use tokio::sync::Mutex;

    use super::*;

    #[derive(Clone)]
    struct MockFileWriter {
        writes: Arc<Mutex<Vec<(PathBuf, Bytes)>>>,
    }

    impl MockFileWriter {
        fn new() -> Self {
            Self { writes: Arc::new(Mutex::new(Vec::new())) }
        }

        async fn get_writes(&self) -> Vec<(PathBuf, Bytes)> {
            self.writes.lock().await.clone()
        }
    }

    #[async_trait::async_trait]
    impl FileWriterInfra for MockFileWriter {
        async fn write(&self, path: &std::path::Path, contents: Bytes) -> anyhow::Result<()> {
            self.writes
                .lock()
                .await
                .push((path.to_path_buf(), contents));
            Ok(())
        }

        async fn append(&self, path: &std::path::Path, contents: Bytes) -> anyhow::Result<()> {
            self.writes
                .lock()
                .await
                .push((path.to_path_buf(), contents));
            Ok(())
        }

        async fn write_temp(
            &self,
            _prefix: &str,
            _extension: &str,
            _content: &str,
        ) -> anyhow::Result<PathBuf> {
            Ok(Faker.fake())
        }
    }

    fn create_test_config(debug_requests: Option<PathBuf>) -> ForgeConfig {
        ForgeConfig { debug_requests, ..Default::default() }
    }

    #[tokio::test]
    async fn test_debug_requests_none_does_not_write() {
        let file_writer = MockFileWriter::new();
        let config = create_test_config(None);
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("https://api.test.com/messages").unwrap();

        // Attempt to create eventsource (which triggers debug write if enabled)
        let _ = http.eventsource(&url, None, body).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        assert_eq!(
            writes.len(),
            0,
            "No files should be written when debug_requests is None"
        );
    }

    #[tokio::test]
    async fn test_debug_requests_with_valid_path() {
        let file_writer = MockFileWriter::new();
        let debug_path = PathBuf::from("/tmp/forge-test/debug.json");
        let config = create_test_config(Some(debug_path.clone()));
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("https://api.test.com/messages").unwrap();

        let _ = http.eventsource(&url, None, body.clone()).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        assert_eq!(writes.len(), 1, "Should write one file");
        assert_eq!(writes[0].0, debug_path);
        let mut expected = body.to_vec();
        expected.push(b'\n');
        assert_eq!(writes[0].1, Bytes::from(expected));
    }

    #[tokio::test]
    async fn test_debug_requests_with_relative_path() {
        let file_writer = MockFileWriter::new();
        let debug_path = PathBuf::from("./debug/requests.json");
        let config = create_test_config(Some(debug_path.clone()));
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("https://api.test.com/messages").unwrap();

        let _ = http.eventsource(&url, None, body.clone()).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        assert_eq!(writes.len(), 1, "Should write one file");
        assert_eq!(writes[0].0, debug_path);
        let mut expected = body.to_vec();
        expected.push(b'\n');
        assert_eq!(writes[0].1, Bytes::from(expected));
    }

    #[tokio::test]
    async fn test_debug_requests_post_none_does_not_write() {
        let file_writer = MockFileWriter::new();
        let config = create_test_config(None);
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("http://127.0.0.1:9/responses").unwrap();

        let _ = http.post(&url, None, body).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        assert_eq!(
            writes.len(),
            0,
            "No files should be written for POST when debug_requests is None"
        );
    }

    #[tokio::test]
    async fn test_debug_requests_post_writes_body() {
        let file_writer = MockFileWriter::new();
        let debug_path = PathBuf::from("/tmp/forge-test/debug-post.json");
        let config = create_test_config(Some(debug_path.clone()));
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("http://127.0.0.1:9/responses").unwrap();

        let _ = http.post(&url, None, body.clone()).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        assert_eq!(
            writes.len(),
            1,
            "Should write one file for POST when debug_requests is set"
        );
        assert_eq!(writes[0].0, debug_path);
        let mut expected = body.to_vec();
        expected.push(b'\n');
        assert_eq!(writes[0].1, Bytes::from(expected));
    }

    #[tokio::test]
    async fn test_debug_requests_fallback_on_dir_creation_failure() {
        let file_writer = MockFileWriter::new();
        // Use a path with a parent that doesn't exist and can't be created
        // (in practice, this would be a permission issue)
        let debug_path = PathBuf::from("test_debug.json");
        let config = create_test_config(Some(debug_path.clone()));
        let http = ForgeHttpInfra::new(config, Arc::new(file_writer.clone()));

        let body = Bytes::from("test request body");
        let url = Url::parse("https://api.test.com/messages").unwrap();

        let _ = http.eventsource(&url, None, body.clone()).await;

        // Give async task time to complete
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let writes = file_writer.get_writes().await;
        // Should write to debug_path (no parent dir needed)
        assert_eq!(writes.len(), 1, "Should write one file");
        assert_eq!(writes[0].0, debug_path);
        let mut expected = body.to_vec();
        expected.push(b'\n');
        assert_eq!(writes[0].1, Bytes::from(expected));
    }

    #[test]
    fn test_headers_identify_the_app() {
        let fixture =
            ForgeHttpInfra::new(create_test_config(None), Arc::new(MockFileWriter::new()));

        let actual = fixture.headers(None);

        let mut expected = HeaderMap::new();
        expected.insert("user-agent", HeaderValue::from_static("Wissetty"));
        expected.insert("x-title", HeaderValue::from_static("wissetty"));
        expected.insert(
            "x-app-version",
            HeaderValue::from_str(&format!("v{VERSION}")).unwrap(),
        );
        expected.insert(
            "http-referer",
            HeaderValue::from_static("https://github.com/aigentist/wissetty"),
        );
        expected.insert("connection", HeaderValue::from_static("keep-alive"));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_headers_keep_the_user_agent_of_the_provider() {
        let mut fixture = HeaderMap::new();
        fixture.insert("user-agent", HeaderValue::from_static("KimiCLI/1.0.0"));

        let actual = ForgeHttpInfra::new(create_test_config(None), Arc::new(MockFileWriter::new()))
            .headers(Some(fixture));

        let expected = HeaderValue::from_static("KimiCLI/1.0.0");
        assert_eq!(actual.get("user-agent"), Some(&expected));
    }

    #[test]
    fn test_headers_keep_the_title_and_referer_of_the_provider() {
        let mut fixture = HeaderMap::new();
        fixture.insert("x-title", HeaderValue::from_static("My gateway"));
        fixture.insert(
            "http-referer",
            HeaderValue::from_static("https://example.com"),
        );

        let infra = ForgeHttpInfra::new(create_test_config(None), Arc::new(MockFileWriter::new()));
        let actual = infra.headers(Some(fixture.clone()));

        let mut expected = infra.headers(None);
        expected.extend(fixture);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sanitize_headers_redacts_custom_secrets() {
        let secrets = [
            "proxy-authorization",
            "x-gateway-token",
            "cf-access-client-secret",
            "ocp-apim-subscription-key",
            "cookie",
        ];
        let mut fixture = HeaderMap::new();
        let mut expected = HeaderMap::new();
        for name in secrets {
            fixture.insert(name, HeaderValue::from_static("secret-value"));
            expected.insert(name, HeaderValue::from_static("[REDACTED]"));
        }
        fixture.insert("x-team", HeaderValue::from_static("docs"));
        expected.insert("x-team", HeaderValue::from_static("docs"));

        let actual = sanitize_headers(&fixture);

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sanitize_headers_redacts_sensitive_values() {
        use reqwest::header::HeaderValue;

        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            HeaderValue::from_static("Bearer secret-api-key"),
        );
        headers.insert("x-api-key", HeaderValue::from_static("another-secret"));
        headers.insert("x-goog-api-key", HeaderValue::from_static("google-secret"));
        headers.insert("api-key", HeaderValue::from_static("generic-secret"));
        headers.insert("x-title", HeaderValue::from_static("wissetty"));
        headers.insert("content-type", HeaderValue::from_static("application/json"));

        let sanitized = sanitize_headers(&headers);

        assert_eq!(
            sanitized.get("authorization"),
            Some(&HeaderValue::from_static("[REDACTED]"))
        );
        assert_eq!(
            sanitized.get("x-api-key"),
            Some(&HeaderValue::from_static("[REDACTED]"))
        );
        assert_eq!(
            sanitized.get("x-goog-api-key"),
            Some(&HeaderValue::from_static("[REDACTED]"))
        );
        assert_eq!(
            sanitized.get("api-key"),
            Some(&HeaderValue::from_static("[REDACTED]"))
        );
        assert_eq!(
            sanitized.get("x-title"),
            Some(&HeaderValue::from_static("wissetty"))
        );
        assert_eq!(
            sanitized.get("content-type"),
            Some(&HeaderValue::from_static("application/json"))
        );
    }
}

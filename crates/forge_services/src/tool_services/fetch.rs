use anyhow::{Context, anyhow};
use forge_app::{
    HttpResponse, NetFetchService, ResponseContext, http_client_builder, is_binary_content_type,
};
use forge_config::HttpConfig;
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};

/// Retrieves content from URLs as markdown or raw text. Enables access to
/// current online information including websites, APIs and documentation. Use
/// for obtaining up-to-date information beyond training data, verifying facts,
/// or retrieving specific online content. Handles HTTP/HTTPS and converts HTML
/// to readable markdown by default. Cannot access private/restricted resources
/// requiring authentication. Respects robots.txt and may be blocked by
/// anti-scraping measures. For large pages, returns the first 40,000 characters
/// and stores the complete content in a temporary file for subsequent access.
#[derive(Debug)]
pub struct ForgeFetch {
    client: Client,
}

impl ForgeFetch {
    /// Creates the service with the network settings of the application.
    ///
    /// # Arguments
    /// * `http` - The `[http]` settings, or `None` for the defaults
    pub fn new(http: Option<&HttpConfig>) -> Self {
        Self {
            client: http_client_builder(http)
                .redirect(same_site_redirects(http))
                .build()
                .expect("HTTP client with built-in certificates should build"),
        }
    }
}

/// Follows redirects only within the same scheme, host and port. The permission
/// rules were checked for the requested address, so another site needs a new
/// call.
fn same_site_redirects(http: Option<&HttpConfig>) -> Policy {
    let max_redirects = http.map_or_else(
        || HttpConfig::default().max_redirects,
        |http| http.max_redirects,
    );
    let limited = Policy::limited(max_redirects);
    Policy::custom(move |attempt| {
        let next = attempt.url().origin();
        if attempt.previous().iter().all(|url| url.origin() == next) {
            limited.redirect(attempt)
        } else {
            attempt.stop()
        }
    })
}

/// Returns the address that a response redirects to, if it was not followed.
fn redirect_target(response: &Response) -> Option<Url> {
    if !response.status().is_redirection() {
        return None;
    }
    let location = response.headers().get(LOCATION)?.to_str().ok()?;
    response.url().join(location).ok()
}

impl ForgeFetch {
    async fn check_robots_txt(&self, url: &Url) -> anyhow::Result<()> {
        let robots_url = format!("{}://{}/robots.txt", url.scheme(), url.authority());
        let robots_response = self.client.get(&robots_url).send().await;

        if let Ok(robots) = robots_response
            && robots.status().is_success()
        {
            let robots_content = robots.text().await.unwrap_or_default();
            let path = url.path();
            for line in robots_content.lines() {
                if let Some(disallowed) = line.strip_prefix("Disallow: ") {
                    let disallowed = disallowed.trim();
                    let disallowed = if !disallowed.starts_with('/') {
                        format!("/{disallowed}")
                    } else {
                        disallowed.to_string()
                    };
                    let path = if !path.starts_with('/') {
                        format!("/{path}")
                    } else {
                        path.to_string()
                    };
                    if path.starts_with(&disallowed) {
                        return Err(anyhow!(
                            "URL {url} cannot be fetched due to robots.txt restrictions"
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    async fn fetch_url(&self, url: &Url, force_raw: bool) -> anyhow::Result<HttpResponse> {
        self.check_robots_txt(url).await?;

        let response = self
            .client
            .get(url.as_str())
            .send()
            .await
            .map_err(|e| anyhow!("Failed to fetch URL {url}: {e}"))?;
        let code = response.status().as_u16();

        // Not an error, because the agent stops after a few failed tool calls
        if let Some(target) = redirect_target(&response) {
            return Ok(HttpResponse {
                content: format!(
                    "The page redirects to another site, which was not requested: {target}\n\
                     To read it, call the fetch tool with this address."
                ),
                context: ResponseContext::Raw,
                code,
                content_type: "text/plain".to_string(),
            });
        }

        if !response.status().is_success() {
            return Err(anyhow!(
                "Failed to fetch {} - status code {}",
                url,
                response.status()
            ));
        }

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        // Detect binary content types before attempting to read as text.
        // The fetch tool is designed for text/HTML content only.
        if is_binary_content_type(&content_type) {
            return Err(anyhow!(
                "URL {} returns binary content (Content-Type: {}). \
                 The fetch tool only handles text content. \
                 Use the shell tool with `curl -fLo <output_file> <url>` to download binary files.",
                url,
                content_type
            ));
        }

        let page_raw = response
            .text()
            .await
            .map_err(|e| anyhow!("Failed to read response content from {url}: {e}"))?;

        // Use floor_char_boundary to avoid panicking on multi-byte UTF-8 chars
        let sniff_end = if page_raw.len() >= 100 {
            // Find the nearest char boundary at or before byte index 100
            let mut end = 100;
            while end > 0 && !page_raw.is_char_boundary(end) {
                end -= 1;
            }
            end
        } else {
            page_raw.len()
        };
        let is_page_html = page_raw
            .get(..sniff_end)
            .map(|s| s.contains("<html"))
            .unwrap_or(false)
            || content_type.contains("text/html")
            || content_type.is_empty();

        if is_page_html && !force_raw {
            let content = html_to_markdown(&page_raw)
                .with_context(|| format!("Failed to convert {url} to markdown"))?;
            Ok(HttpResponse { content, context: ResponseContext::Raw, code, content_type })
        } else {
            Ok(HttpResponse {
                content: page_raw,
                context: ResponseContext::Parsed,
                code,
                content_type,
            })
        }
    }
}

/// Converts an HTML page to markdown
fn html_to_markdown(html: &str) -> anyhow::Result<String> {
    Ok(htmd::convert(html)?)
}

#[async_trait::async_trait]
impl NetFetchService for ForgeFetch {
    async fn fetch(&self, url: String, raw: Option<bool>) -> anyhow::Result<HttpResponse> {
        let url = Url::parse(&url).with_context(|| format!("Failed to parse URL: {url}"))?;

        self.fetch_url(&url, raw.unwrap_or(false)).await
    }
}

#[cfg(test)]
mod tests {
    use forge_test_kit::TlsServer;
    use pretty_assertions::assert_eq;

    use super::*;

    /// Creates the service so that it trusts the certificates of the servers.
    fn fetch_fixture(servers: &[&TlsServer]) -> anyhow::Result<ForgeFetch> {
        let file = tempfile::NamedTempFile::new()?;
        let certificates: String = servers.iter().map(|it| it.authority_pem()).collect();
        std::fs::write(file.path(), certificates)?;
        let config = HttpConfig {
            root_cert_paths: Some(vec![file.path().display().to_string()]),
            ..HttpConfig::default()
        };
        Ok(ForgeFetch::new(Some(&config)))
    }

    #[tokio::test]
    async fn test_fetch_rejects_an_unknown_authority() {
        let server = TlsServer::start("text/plain", "page");
        let fixture = ForgeFetch::new(None);

        let actual = fixture.fetch(server.url("/"), None).await;

        assert!(actual.is_err());
    }

    #[tokio::test]
    async fn test_fetch_trusts_the_configured_certificate() {
        let server = TlsServer::start("text/plain", "page");
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/"), None).await.unwrap().content;

        let expected = "page";
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_fetch_returns_a_redirect_to_another_site() {
        let target = TlsServer::start("text/plain", "page");
        let server = TlsServer::redirect(&target.url("/next"));
        let fixture = fetch_fixture(&[&server, &target]).unwrap();

        let actual = fixture.fetch(server.url("/"), None).await.unwrap();

        let actual = (actual.code, actual.content);
        let expected = (
            307,
            format!(
                "The page redirects to another site, which was not requested: {}\n\
                 To read it, call the fetch tool with this address.",
                target.url("/next")
            ),
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_fetch_follows_redirects_within_a_site_up_to_the_limit() {
        // Every page redirects to the next one, so following them never ends
        let server = TlsServer::redirect("/next");
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/"), None).await;

        assert!(actual.is_err_and(|error| error.to_string().contains("/next")));
    }

    #[test]
    fn test_html_to_markdown_keeps_the_page_structure() {
        let fixture = r#"<!doctype html><html><body><h1>Title</h1>
            <p>Some <b>bold</b> text and a <a href="https://example.com">link</a>.</p>
            <pre><code class="language-rust">fn main() {}</code></pre>
            <table><tr><th>Key</th><th>Value</th></tr><tr><td>a</td><td>b</td></tr></table>
            </body></html>"#;

        let actual = html_to_markdown(fixture).unwrap();

        let expected = "# Title\n\n\
            Some **bold** text and a [link](https://example.com).\n\n\
            ```rust\nfn main() {}\n```\n\n\
            | Key | Value |\n| --- | ----- |\n| a   | b     |";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_is_binary_content_type_text_types_are_not_binary() {
        assert!(!is_binary_content_type("text/html"));
        assert!(!is_binary_content_type("text/plain"));
        assert!(!is_binary_content_type("text/css"));
        assert!(!is_binary_content_type("application/json"));
        assert!(!is_binary_content_type("application/xml"));
        assert!(!is_binary_content_type("application/javascript"));
        assert!(!is_binary_content_type("application/yaml"));
        assert!(!is_binary_content_type("image/svg+xml"));
        assert!(!is_binary_content_type("text/csv"));
        assert!(!is_binary_content_type("text/markdown"));
        assert!(!is_binary_content_type("")); // empty = unknown, allow
    }

    #[test]
    fn test_is_binary_content_type_binary_types_detected() {
        assert!(is_binary_content_type("application/gzip"));
        assert!(is_binary_content_type("application/x-gzip"));
        assert!(is_binary_content_type("application/octet-stream"));
        assert!(is_binary_content_type("application/zip"));
        assert!(is_binary_content_type("application/x-tar"));
        assert!(is_binary_content_type("application/pdf"));
        assert!(is_binary_content_type("image/png"));
        assert!(is_binary_content_type("image/jpeg"));
        assert!(is_binary_content_type("audio/mpeg"));
        assert!(is_binary_content_type("video/mp4"));
    }

    #[test]
    fn test_is_binary_content_type_case_insensitive() {
        assert!(!is_binary_content_type("Application/JSON"));
        assert!(!is_binary_content_type("TEXT/HTML; charset=utf-8"));
        assert!(is_binary_content_type("Application/Gzip"));
    }
}

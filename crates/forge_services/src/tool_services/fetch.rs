use anyhow::{Context, anyhow};
use bstr::ByteSlice;
use forge_app::{
    HttpResponse, NetFetchService, ResponseContext, http_client_builder, is_binary_content_type,
};
use forge_config::HttpConfig;
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};

/// Most bytes that are read of a page. A larger page is an error.
const MAX_PAGE_BYTES: usize = 10 * 1024 * 1024;

/// Most bytes that are read of a `robots.txt`. Rules after them are ignored.
const MAX_ROBOTS_BYTES: usize = 500 * 1024;

/// Retrieves content from URLs as markdown or raw text. Enables access to
/// current online information including websites, APIs and documentation. Use
/// for obtaining up-to-date information beyond training data, verifying facts,
/// or retrieving specific online content. Handles HTTP/HTTPS and converts HTML
/// to readable markdown by default. Cannot access private/restricted resources
/// requiring authentication. Respects robots.txt and may be blocked by
/// anti-scraping measures. For large pages, returns only the beginning and
/// stores the complete content in a temporary file for subsequent access.
/// Rejects pages above [`MAX_PAGE_BYTES`].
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

/// Text of a response body that was read up to a limit.
struct LimitedText {
    text: String,
    is_truncated: bool,
}

/// Reads the body of a response as UTF-8 and stops at a limit, so that a server
/// cannot use up the memory. Invalid bytes are replaced.
///
/// # Arguments
/// * `response` - The response to read
/// * `limit` - Most bytes to keep
///
/// # Errors
/// Returns an error if the connection fails before the end or the limit.
async fn read_limited(mut response: Response, limit: usize) -> reqwest::Result<LimitedText> {
    let mut body = Vec::new();
    let mut is_truncated = false;
    while let Some(mut chunk) = response.chunk().await? {
        let free = limit - body.len();
        is_truncated = chunk.len() > free;
        chunk.truncate(free);
        body.extend_from_slice(&chunk);
        if is_truncated {
            break;
        }
    }
    Ok(LimitedText { text: body.to_str_lossy().into_owned(), is_truncated })
}

/// Reads the rules of a `robots.txt` up to [`MAX_ROBOTS_BYTES`]. A file that
/// cannot be read has no rules.
async fn read_robots(response: Response) -> String {
    match read_limited(response, MAX_ROBOTS_BYTES).await {
        // The last line can be cut, and a shorter path would block more pages
        Ok(LimitedText { text, is_truncated: true }) => text
            .rsplit_once('\n')
            .map(|(lines, _)| lines.to_string())
            .unwrap_or_default(),
        Ok(LimitedText { text, is_truncated: false }) => text,
        Err(_) => String::new(),
    }
}

impl ForgeFetch {
    async fn check_robots_txt(&self, url: &Url) -> anyhow::Result<()> {
        let robots_url = format!("{}://{}/robots.txt", url.scheme(), url.authority());
        let robots_response = self.client.get(&robots_url).send().await;

        if let Ok(robots) = robots_response
            && robots.status().is_success()
        {
            let robots_content = read_robots(robots).await;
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

        let page = read_limited(response, MAX_PAGE_BYTES)
            .await
            .map_err(|e| anyhow!("Failed to read response content from {url}: {e}"))?;
        if page.is_truncated {
            return Err(anyhow!(
                "URL {} returns more than {} MiB, which the fetch tool does not read. \
                 Use the shell tool with `curl -fLo <output_file> <url>` to download it.",
                url,
                MAX_PAGE_BYTES / (1024 * 1024)
            ));
        }
        let page_raw = page.text;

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

    #[tokio::test]
    async fn test_fetch_reads_a_page_up_to_the_limit() {
        let body = "x".repeat(MAX_PAGE_BYTES);
        let server = TlsServer::start("text/plain", &body);
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/"), None).await.unwrap().content;

        // Without assert_eq, which would print the whole page
        assert!(actual == body);
    }

    #[tokio::test]
    async fn test_fetch_rejects_a_page_above_the_limit() {
        let server = TlsServer::start("text/plain", &"x".repeat(MAX_PAGE_BYTES + 1));
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/"), None).await;

        assert!(actual.is_err_and(|error| error.to_string().contains("more than 10 MiB")));
    }

    /// Creates a `robots.txt` whose limit is in the middle of the last rule,
    /// right after `Disallow: /`.
    fn long_robots_fixture() -> String {
        let first = "Disallow: /private\n";
        let cut = "\nDisallow: /";
        let filler = "#".repeat(MAX_ROBOTS_BYTES - first.len() - cut.len());
        format!("{first}{filler}{cut}other\n")
    }

    #[tokio::test]
    async fn test_fetch_applies_the_rules_within_the_limit_of_robots_txt() {
        let server = TlsServer::start("text/plain", &long_robots_fixture());
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/private"), None).await;

        assert!(actual.is_err_and(|error| error.to_string().contains("robots.txt")));
    }

    #[tokio::test]
    async fn test_fetch_ignores_a_rule_that_the_limit_of_robots_txt_cuts() {
        let server = TlsServer::start("text/plain", &long_robots_fixture());
        let fixture = fetch_fixture(&[&server]).unwrap();

        let actual = fixture.fetch(server.url("/page"), None).await;

        assert!(actual.is_ok());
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

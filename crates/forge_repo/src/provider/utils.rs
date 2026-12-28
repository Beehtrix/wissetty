use anyhow::Context as _;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Response, StatusCode, Url};

/// Helper function to format HTTP request/response context for logging and
/// error reporting
pub(crate) fn format_http_context<U: AsRef<str>>(
    status: Option<StatusCode>,
    method: &str,
    url: U,
) -> String {
    if let Some(status) = status {
        format!("{} {} {}", status.as_u16(), method, url.as_ref())
    } else {
        format!("{} {}", method, url.as_ref())
    }
}

/// Reads an HTTP error response body and formats a human-readable reason.
///
/// Returns the status code as a `u16` and a formatted string of the form
/// `"<status> Reason: <body>"`, falling back to `"<status> Reason: [Unknown]"`
/// when the body cannot be read or is empty.
pub async fn read_http_error_reason(response: Response) -> (u16, String) {
    let status = response.status();
    let body = response.text().await.ok().filter(|b| !b.is_empty());
    let reason = match body {
        Some(b) => format!("{status} Reason: {b}"),
        None => format!("{status} Reason: [Unknown]"),
    };
    (status.as_u16(), reason)
}

/// Joins a base URL with a path, validating the path for security
///
/// # Errors
///
/// Returns an error if the path contains forbidden patterns or if URL parsing
/// fails
pub fn join_url(base_url: &str, path: &str) -> anyhow::Result<Url> {
    // Validate the path doesn't contain certain patterns
    if path.contains("://") || path.contains("..") {
        anyhow::bail!("Invalid path: Contains forbidden patterns");
    }

    // Remove leading slash to avoid double slashes
    let path = path.trim_start_matches('/');

    let url = Url::parse(base_url)
        .with_context(|| format!("Failed to parse base URL: {base_url}"))?
        .join(path)
        .with_context(|| format!("Failed to append {path} to base URL: {base_url}"))?;
    Ok(url)
}

/// Creates a HeaderMap from a vector of header key-value pairs. When a name
/// occurs more than once, the last value wins.
///
/// # Arguments
///
/// * `headers` - The names and values of the headers
///
/// # Errors
///
/// Returns an error if a name or a value is not valid in an HTTP header. The
/// error names the header but not its value, because the value can be a secret.
pub fn create_headers(headers: Vec<(String, String)>) -> anyhow::Result<HeaderMap> {
    let mut header_map = HeaderMap::new();
    for (key, value) in headers {
        let header_name = HeaderName::from_bytes(key.as_bytes())
            .with_context(|| format!("Invalid header name '{key}'"))?;
        let header_value = HeaderValue::from_str(&value)
            .with_context(|| format!("Invalid value for the header '{key}'"))?;
        header_map.insert(header_name, header_value);
    }
    Ok(header_map)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn fixture(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), value.to_string())]
    }

    #[test]
    fn test_create_headers_last_value_wins() {
        let mut fixture = fixture("x-api-key", "first");
        fixture.push(("X-Api-Key".to_string(), "second".to_string()));

        let actual = create_headers(fixture).unwrap();

        let mut expected = HeaderMap::new();
        expected.insert("x-api-key", HeaderValue::from_static("second"));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_create_headers_rejects_an_invalid_name() {
        let fixture = fixture("X Team", "docs");

        let actual = create_headers(fixture).unwrap_err();

        let expected = "Invalid header name 'X Team': invalid HTTP header name";
        assert_eq!(format!("{actual:#}"), expected);
    }

    #[test]
    fn test_create_headers_rejects_an_invalid_value_without_showing_it() {
        let fixture = fixture("X-Gateway-Token", "secret\nvalue");

        let actual = create_headers(fixture).unwrap_err();

        let expected =
            "Invalid value for the header 'X-Gateway-Token': failed to parse header value";
        assert_eq!(format!("{actual:#}"), expected);
    }
}

use std::fs;
use std::sync::LazyLock;
use std::time::Duration;

use forge_config::{HttpConfig, TlsBackend, TlsVersion};
use reqwest::redirect::Policy;
use reqwest::tls::Version;
use reqwest::{Certificate, Client, ClientBuilder};
use tracing::warn;

/// Mozilla's root certificates that are built into the program.
static BUILT_IN_ROOTS: LazyLock<Vec<Certificate>> = LazyLock::new(|| {
    webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .filter_map(|der| Certificate::from_der(der).ok())
        .collect()
});

/// Starts building an HTTP client with the `[http]` settings of the
/// application.
///
/// The client trusts the built-in root certificates and the certificates from
/// the files in `root_cert_paths`. By default reqwest verifies servers against
/// the certificates of the operating system. Those are missing in minimal
/// containers, and on Android extra certificates are rejected, so every client
/// starts from this list.
///
/// # Arguments
/// * `http` - Network settings, or `None` for the defaults
pub fn http_client_builder(http: Option<&HttpConfig>) -> ClientBuilder {
    let default = HttpConfig::default();
    let http = http.unwrap_or(&default);

    let mut client = Client::builder()
        .tls_certs_only(BUILT_IN_ROOTS.iter().cloned())
        .connect_timeout(Duration::from_secs(http.connect_timeout_secs))
        .read_timeout(Duration::from_secs(http.read_timeout_secs))
        .pool_idle_timeout(Duration::from_secs(http.pool_idle_timeout_secs))
        .pool_max_idle_per_host(http.pool_max_idle_per_host)
        .redirect(Policy::limited(http.max_redirects))
        .hickory_dns(http.hickory)
        .http2_adaptive_window(http.adaptive_window)
        .http2_keep_alive_interval(http.keep_alive_interval_secs.map(Duration::from_secs))
        .http2_keep_alive_timeout(Duration::from_secs(http.keep_alive_timeout_secs))
        .http2_keep_alive_while_idle(http.keep_alive_while_idle);

    for path in http.root_cert_paths.iter().flatten() {
        for certificate in read_certificates(path) {
            client = client.add_root_certificate(certificate);
        }
    }

    if http.accept_invalid_certs {
        client = client.danger_accept_invalid_certs(true);
    }

    if let Some(version) = &http.min_tls_version {
        client = client.min_tls_version(to_reqwest_tls(version));
    }

    if let Some(version) = &http.max_tls_version {
        client = client.max_tls_version(to_reqwest_tls(version));
    }

    match http.tls_backend {
        TlsBackend::Rustls => client.use_rustls_tls(),
        TlsBackend::Default => client,
    }
}

fn to_reqwest_tls(tls: &TlsVersion) -> Version {
    match tls {
        TlsVersion::V1_0 => Version::TLS_1_0,
        TlsVersion::V1_1 => Version::TLS_1_1,
        TlsVersion::V1_2 => Version::TLS_1_2,
        TlsVersion::V1_3 => Version::TLS_1_3,
    }
}

/// Reads all certificates of a PEM file, or the one of a binary DER file.
///
/// Certificates that cannot be used are left out with a warning, because one of
/// them would keep the whole client from being built.
fn read_certificates(path: &str) -> Vec<Certificate> {
    let content = match fs::read(path) {
        Ok(content) => content,
        Err(error) => {
            warn!(path, %error, "Failed to read certificate file");
            return Vec::new();
        }
    };

    // Text without a certificate gives an empty list and not an error.
    let candidates = match Certificate::from_pem_bundle(&content) {
        Ok(certificates) if !certificates.is_empty() => certificates,
        _ => Certificate::from_der(&content).into_iter().collect(),
    };

    let found = candidates.len();
    let usable: Vec<_> = candidates.into_iter().filter(is_usable).collect();
    if usable.is_empty() || usable.len() < found {
        warn!(
            path,
            usable = usable.len(),
            "Certificate file has content that is not a valid PEM or DER certificate"
        );
    }
    usable
}

/// Checks a certificate by building a client with it, because reqwest parses
/// certificates only then.
fn is_usable(certificate: &Certificate) -> bool {
    Client::builder()
        .tls_certs_only([certificate.clone()])
        .build()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use forge_test_kit::TlsServer;
    use pretty_assertions::assert_eq;

    use super::*;

    const BROKEN_PEM: &str = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";

    /// Settings that trust the certificates in a file with this content.
    fn fixture_config(dir: &tempfile::TempDir, content: impl AsRef<[u8]>) -> HttpConfig {
        let path = dir.path().join("company.crt");
        fs::write(&path, content).unwrap();
        HttpConfig {
            root_cert_paths: Some(vec![path.display().to_string()]),
            ..HttpConfig::default()
        }
    }

    /// Whether a client with these settings gets an answer from the server.
    async fn reaches(server: &TlsServer, http: Option<&HttpConfig>) -> bool {
        let client = http_client_builder(http).build().unwrap();
        client.get(server.url("/")).send().await.is_ok()
    }

    #[test]
    fn test_every_built_in_root_is_loaded() {
        let fixture = webpki_root_certs::TLS_SERVER_ROOT_CERTS;

        let actual = BUILT_IN_ROOTS.len();

        let expected = fixture.len();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_client_builds_with_built_in_roots() {
        let fixture = http_client_builder(None);

        let actual = fixture.build();

        assert!(actual.is_ok());
    }

    #[tokio::test]
    async fn test_unknown_authority_is_rejected() {
        let fixture = TlsServer::start("text/plain", "ok");

        let actual = reaches(&fixture, None).await;

        assert!(!actual);
    }

    #[tokio::test]
    async fn test_pem_file_is_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = TlsServer::start("text/plain", "ok");
        let config = fixture_config(&dir, fixture.authority_pem());

        let actual = reaches(&fixture, Some(&config)).await;

        assert!(actual);
    }

    #[tokio::test]
    async fn test_every_certificate_of_a_pem_file_is_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let first = TlsServer::start("text/plain", "ok");
        let second = TlsServer::start("text/plain", "ok");
        let content = format!("{}{}", first.authority_pem(), second.authority_pem());
        let config = fixture_config(&dir, content);

        let actual = (
            reaches(&first, Some(&config)).await,
            reaches(&second, Some(&config)).await,
        );

        let expected = (true, true);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_binary_file_is_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = TlsServer::start("text/plain", "ok");
        let config = fixture_config(&dir, fixture.authority_der());

        let actual = reaches(&fixture, Some(&config)).await;

        assert!(actual);
    }

    #[tokio::test]
    async fn test_broken_certificate_does_not_affect_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = TlsServer::start("text/plain", "ok");
        let content = format!("{BROKEN_PEM}{}", fixture.authority_pem());
        let config = fixture_config(&dir, content);

        let actual = reaches(&fixture, Some(&config)).await;

        assert!(actual);
    }

    #[test]
    fn test_file_without_certificate_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = fixture_config(&dir, "not a certificate");

        let actual = http_client_builder(Some(&fixture)).build();

        assert!(actual.is_ok());
    }

    #[test]
    fn test_missing_file_is_left_out() {
        let fixture = HttpConfig {
            root_cert_paths: Some(vec!["/does/not/exist.pem".to_string()]),
            ..HttpConfig::default()
        };

        let actual = http_client_builder(Some(&fixture)).build();

        assert!(actual.is_ok());
    }

    #[tokio::test]
    async fn test_invalid_certificates_are_accepted_only_on_request() {
        let server = TlsServer::start("text/plain", "ok");
        let fixture = HttpConfig { accept_invalid_certs: true, ..HttpConfig::default() };

        let actual = reaches(&server, Some(&fixture)).await;

        assert!(actual);
    }
}

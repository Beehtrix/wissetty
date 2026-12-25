use std::sync::LazyLock;

use reqwest::{Certificate, Client, ClientBuilder};

/// Mozilla's root certificates that are built into the program.
static BUILT_IN_ROOTS: LazyLock<Vec<Certificate>> = LazyLock::new(|| {
    webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .filter_map(|der| Certificate::from_der(der).ok())
        .collect()
});

/// Starts building an HTTP client that trusts only the built-in root
/// certificates, plus any the caller adds with `add_root_certificate`.
///
/// By default reqwest verifies servers against the certificates of the
/// operating system. Those are missing in minimal containers, and on Android
/// extra certificates are rejected, so every client starts from this list.
pub fn http_client_builder() -> ClientBuilder {
    Client::builder().tls_certs_only(BUILT_IN_ROOTS.iter().cloned())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_every_built_in_root_is_loaded() {
        let fixture = webpki_root_certs::TLS_SERVER_ROOT_CERTS;

        let actual = BUILT_IN_ROOTS.len();

        let expected = fixture.len();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_client_builds_with_built_in_roots() {
        let fixture = http_client_builder();

        let actual = fixture.build();

        assert!(actual.is_ok());
    }
}

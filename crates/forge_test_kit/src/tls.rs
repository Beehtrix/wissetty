use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DnType, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

/// HTTPS server for tests with a certificate of its own certificate authority.
///
/// It listens on a free local port, answers every request with the same
/// response and stops with the test process. A client reaches it only when it
/// trusts the authority, so it stands for a company proxy that replaces
/// certificates.
pub struct TlsServer {
    address: SocketAddr,
    authority: Certificate,
}

impl TlsServer {
    /// Starts a server that answers every request with status 200.
    ///
    /// # Arguments
    /// * `content_type` - Value of the `Content-Type` header
    /// * `body` - Body of every response
    pub fn start(content_type: &str, body: &str) -> Self {
        Self::respond(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ))
    }

    /// Starts a server that redirects every request.
    ///
    /// # Arguments
    /// * `location` - Address every request is redirected to
    pub fn redirect(location: &str) -> Self {
        Self::respond(format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ))
    }

    fn respond(response: String) -> Self {
        let (authority, config) = certificates();
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").expect("A local port should be free");
        let address = listener
            .local_addr()
            .expect("The listener should have an address");

        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let config = config.clone();
                let response = response.clone();
                // A client that rejects the certificate ends the connection
                // with an error, which is expected here.
                thread::spawn(move || answer(stream, config, &response).ok());
            }
        });

        Self { address, authority }
    }

    /// Returns the address of a path on this server.
    ///
    /// # Arguments
    /// * `path` - Path that starts with a slash
    pub fn url(&self, path: &str) -> String {
        format!("https://{}{path}", self.address)
    }

    /// Returns the certificate of the authority as PEM text.
    pub fn authority_pem(&self) -> String {
        self.authority.pem()
    }

    /// Returns the certificate of the authority in the binary DER format.
    pub fn authority_der(&self) -> Vec<u8> {
        self.authority.der().to_vec()
    }
}

/// Creates a certificate authority and a server configuration with a
/// certificate it signed for 127.0.0.1.
fn certificates() -> (Certificate, ServerConfig) {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    params
        .distinguished_name
        .push(DnType::CommonName, "Test authority");
    let key = KeyPair::generate().expect("The key of the authority should be created");
    let authority = params
        .self_signed(&key)
        .expect("The authority should sign itself");
    let issuer = Issuer::new(params, key);

    let server_key = KeyPair::generate().expect("The key of the server should be created");
    let server = CertificateParams::new(vec!["127.0.0.1".to_string()])
        .expect("The address should be valid")
        .signed_by(&server_key, &issuer)
        .expect("The authority should sign the server");

    let chain = vec![CertificateDer::from(server.der().to_vec())];
    let private_key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(server_key.serialize_der()));
    // Deprecated because ring has no post-quantum key exchange, which does not
    // matter in tests. The program uses ring, too.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .expect("The TLS versions should be supported")
        .with_no_client_auth()
        .with_single_cert(chain, private_key)
        .expect("The certificate should match its key");

    (authority, config)
}

/// Reads one request to its end and sends the response.
fn answer(stream: TcpStream, config: Arc<ServerConfig>, response: &str) -> std::io::Result<()> {
    let connection = ServerConnection::new(config).map_err(std::io::Error::other)?;
    let mut reader = BufReader::new(StreamOwned::new(connection, stream));

    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    reader.read_exact(&mut vec![0; length])?;

    let mut stream = reader.into_inner();
    stream.write_all(response.as_bytes())?;
    stream.conn.send_close_notify();
    stream.flush()
}

//! TLS for the operator's `--listen` listener (story 21-4, AD-20: a
//! non-loopback Control API bind requires transport encryption).
//!
//! [`load_server_config`] reads the PEM certificate chain and private key and
//! builds the `rustls` server config BEFORE the host takes its lock (an
//! unreadable file or a bad key is a typed usage refusal naming the path).
//! [`TlsListener`] is an axum [`Listener`](axum::serve::Listener): an accept
//! task hands every TCP connection to its own handshake task (a slow or
//! hostile client never blocks other accepts), and only completed handshakes
//! reach the router. A plain-HTTP request on this listener fails the
//! handshake and is closed — it is never served.
//!
//! The stack is the vendored rustls + ring pair already in the tree through
//! `hyper-rustls` (`tokio-rustls`, `rustls-pki-types` for PEM): no new
//! package, no system TLS (the one-rustls gate stays green).

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;

/// How long one client may take to complete its TLS handshake.
const HANDSHAKE_BOUND: Duration = Duration::from_secs(10);

/// How many completed handshakes may wait for the router's accept.
const ACCEPT_QUEUE: usize = 64;

/// Hot-reloadable TLS certificate resolver (`rustls::server::ResolvesServerCert`,
/// Phase 3B / PR 3.5): wraps the current `CertifiedKey` in an `RwLock` so new
/// TLS handshakes pick up rotated PEM cert/key files on 30s poll or `SIGHUP`
/// while preserving the last good key on parse/permission failure.
#[derive(Debug)]
pub(crate) struct ReloadableCertResolver {
    cert_path: std::path::PathBuf,
    key_path: std::path::PathBuf,
    current: std::sync::RwLock<Arc<rustls::sign::CertifiedKey>>,
}

impl ReloadableCertResolver {
    fn load_certified_key(
        cert_path: &Path,
        key_path: &Path,
    ) -> Result<Arc<rustls::sign::CertifiedKey>, String> {
        // Story 22-5: both files owner-only (the secrets-file rule), for every
        // listener this loader serves — checked before either is read.
        for path in [cert_path, key_path] {
            if path.exists() {
                hekma_engine::check_owner_only_file(path)
                    .map_err(|reason| format!("the TLS file {reason}"))?;
            }
        }
        let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_path)
            .map_err(|err| {
                format!(
                    "could not read the TLS certificate {}: {err}",
                    cert_path.display()
                )
            })?
            .collect::<Result<_, _>>()
            .map_err(|err| {
                format!(
                    "the TLS certificate {} is not valid PEM: {err}",
                    cert_path.display()
                )
            })?;
        if certs.is_empty() {
            return Err(format!(
                "the TLS certificate {} holds no PEM certificate",
                cert_path.display()
            ));
        }
        let key = PrivateKeyDer::from_pem_file(key_path).map_err(|err| {
            format!(
                "could not read a PEM private key from {}: {err}",
                key_path.display()
            )
        })?;
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let signing_key = provider
            .key_provider
            .load_private_key(key.clone_key())
            .map_err(|err| unusable_key_message(key_path, &key, &err))?;
        let certified = rustls::sign::CertifiedKey::new(certs, signing_key);
        certified.keys_match().map_err(|err| {
            format!(
                "the TLS key {} does not fit the certificate {}: {err}",
                key_path.display(),
                cert_path.display()
            )
        })?;
        Ok(Arc::new(certified))
    }

    /// Re-read `cert_path` and `key_path` from disk and swap the active
    /// `CertifiedKey`. On any error the last good key stays active and `Err`
    /// explains why.
    pub(crate) fn reload(&self) -> Result<(), String> {
        let next = Self::load_certified_key(&self.cert_path, &self.key_path)?;
        let mut guard = self.current.write().unwrap_or_else(|p| p.into_inner());
        *guard = next;
        Ok(())
    }
}

impl rustls::server::ResolvesServerCert for ReloadableCertResolver {
    fn resolve(
        &self,
        _client_hello: rustls::server::ClientHello<'_>,
    ) -> Option<Arc<rustls::sign::CertifiedKey>> {
        Some(Arc::clone(
            &self.current.read().unwrap_or_else(|p| p.into_inner()),
        ))
    }
}

/// Build a hot-reloadable TLS server config and return its resolver handle so
/// the host can reload rotated cert/key PEM files live (Phase 3B / PR 3.5).
pub(crate) fn load_reloadable_server_config(
    cert_path: &Path,
    key_path: &Path,
) -> Result<(Arc<rustls::ServerConfig>, Arc<ReloadableCertResolver>), String> {
    let certified = ReloadableCertResolver::load_certified_key(cert_path, key_path)?;
    let resolver = Arc::new(ReloadableCertResolver {
        cert_path: cert_path.to_path_buf(),
        key_path: key_path.to_path_buf(),
        current: std::sync::RwLock::new(certified),
    });
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| format!("could not configure TLS: {err}"))?
        .with_no_client_auth()
        .with_cert_resolver(Arc::clone(&resolver) as Arc<dyn rustls::server::ResolvesServerCert>);
    Ok((Arc::new(config), resolver))
}

/// Build the TLS server config from a PEM certificate chain and a PEM
/// private key. `Err` names the file at fault (the caller maps it to the
/// usage-class `InvalidOptions`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn load_server_config(
    cert_path: &Path,
    key_path: &Path,
) -> Result<Arc<rustls::ServerConfig>, String> {
    load_reloadable_server_config(cert_path, key_path).map(|(cfg, _)| cfg)
}

/// Why a private key that parsed as PEM cannot be used for TLS. An EC key
/// written with explicit curve parameters (LibreSSL's `openssl`, as shipped
/// with macOS, does this by default) gets its own remedy; any other key the
/// TLS stack cannot read names the key forms it does take.
fn unusable_key_message(key_path: &Path, key: &PrivateKeyDer<'_>, err: &rustls::Error) -> String {
    if ec_key_has_explicit_parameters(key) {
        return format!(
            "the TLS key {} is an EC key written with explicit curve parameters, which TLS \
             stacks do not take (LibreSSL's openssl, as shipped with macOS, writes EC keys \
             this way by default). Generate the key with a named curve instead (for example \
             `openssl ecparam -name prime256v1 -genkey -noout -out key.pem`, then a new \
             certificate for it) or with OpenSSL 3",
            key_path.display()
        );
    }
    format!(
        "the TLS key {} is not a private key this build can use ({err}): pass an RSA, \
         ECDSA (P-256 or P-384) or Ed25519 key as PEM, in PKCS#8 (`PRIVATE KEY`), SEC1 \
         (`EC PRIVATE KEY`) or PKCS#1 (`RSA PRIVATE KEY`) form",
        key_path.display()
    )
}

/// One DER element: its tag, its content and what follows it.
fn der_element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let length = rest[..count]
            .iter()
            .fold(0usize, |acc, byte| (acc << 8) | usize::from(*byte));
        (length, &rest[count..])
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// Whether an EC private key (PKCS#8 or SEC1) carries its curve as explicit
/// parameters — a SEQUENCE where a named curve has an OID. Anything that
/// does not parse as one of the two shapes is `false`.
fn ec_key_has_explicit_parameters(key: &PrivateKeyDer<'_>) -> bool {
    const SEQUENCE: u8 = 0x30;
    const OID: u8 = 0x06;
    const EXPLICIT_PARAMETERS_TAG: u8 = 0xa0;
    // id-ecPublicKey, 1.2.840.10045.2.1.
    const ID_EC_PUBLIC_KEY: [u8; 7] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
    let (outer, fields) = match key {
        PrivateKeyDer::Pkcs8(der) => (der.secret_pkcs8_der(), true),
        PrivateKeyDer::Sec1(der) => (der.secret_sec1_der(), false),
        _ => return false,
    };
    let Some((SEQUENCE, body, _)) = der_element(outer) else {
        return false;
    };
    // Both shapes open with the INTEGER version.
    let Some((_, _, after_version)) = der_element(body) else {
        return false;
    };
    if fields {
        // PKCS#8: version, AlgorithmIdentifier { id-ecPublicKey, parameters }.
        let Some((SEQUENCE, algorithm, _)) = der_element(after_version) else {
            return false;
        };
        let Some((OID, oid, parameters)) = der_element(algorithm) else {
            return false;
        };
        oid == ID_EC_PUBLIC_KEY && matches!(der_element(parameters), Some((SEQUENCE, _, _)))
    } else {
        // SEC1: version, privateKey OCTET STRING, [0] parameters.
        let Some((_, _, after_key)) = der_element(after_version) else {
            return false;
        };
        let Some((EXPLICIT_PARAMETERS_TAG, parameters, _)) = der_element(after_key) else {
            return false;
        };
        matches!(der_element(parameters), Some((SEQUENCE, _, _)))
    }
}

/// A TLS listener for axum: completed handshakes only.
pub(crate) struct TlsListener {
    local_addr: SocketAddr,
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
}

impl TlsListener {
    /// Wrap a bound TCP listener. The returned handle is the accept task —
    /// the caller aborts it at shutdown (it holds the socket).
    pub(crate) fn new(
        listener: TcpListener,
        config: Arc<rustls::ServerConfig>,
    ) -> std::io::Result<(Self, JoinHandle<()>)> {
        let local_addr = listener.local_addr()?;
        let acceptor = TlsAcceptor::from(config);
        let (tx, ready) = mpsc::channel(ACCEPT_QUEUE);
        let task = tokio::spawn(async move {
            loop {
                let (stream, peer) = match listener.accept().await {
                    Ok(pair) => pair,
                    Err(_) => {
                        // A transient accept error (fd pressure): back off
                        // briefly, the axum `TcpListener` discipline.
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let acceptor = acceptor.clone();
                let tx = tx.clone();
                tokio::spawn(async move {
                    // A failed or overrunning handshake (a plain-HTTP client,
                    // a wrong certificate, a stalled peer) closes that one
                    // connection; nothing reaches the router.
                    if let Ok(Ok(tls)) =
                        tokio::time::timeout(HANDSHAKE_BOUND, acceptor.accept(stream)).await
                    {
                        let _ = tx.send((tls, peer)).await;
                    }
                });
            }
        });
        Ok((TlsListener { local_addr, ready }, task))
    }
}

impl axum::serve::Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(pair) => pair,
            // The accept task is gone (aborted at shutdown): never resolve —
            // the graceful shutdown ends the serve future instead.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(self.local_addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_malformed_files_are_named_refusals() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.pem");
        let err = load_server_config(&missing, &missing).unwrap_err();
        assert!(err.contains("nope.pem"), "{err}");

        let garbage = dir.path().join("garbage.pem");
        std::fs::write(&garbage, "not pem at all").unwrap();
        let err = load_server_config(&garbage, &garbage).unwrap_err();
        assert!(err.contains("garbage.pem"), "{err}");
    }

    #[test]
    fn a_matching_pair_builds_and_a_mismatched_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let one = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let two = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert = dir.path().join("cert.pem");
        let key = dir.path().join("key.pem");
        let other_key = dir.path().join("other.pem");
        std::fs::write(&cert, one.cert.pem()).unwrap();
        std::fs::write(&key, one.signing_key.serialize_pem()).unwrap();
        std::fs::write(&other_key, two.signing_key.serialize_pem()).unwrap();
        // Story 22-5: TLS files must be owner-only.
        for path in [&cert, &key, &other_key] {
            hekma_engine::restrict_to_owner(path).unwrap();
        }
        assert!(load_server_config(&cert, &key).is_ok());
        let err = load_server_config(&cert, &other_key).unwrap_err();
        // The message is not echoed: it names the key file (a test fixture,
        // but the assertion has no need to print it).
        assert!(err.contains("does not fit"), "a mismatched key is refused");
        // A key file in the cert slot holds no certificate.
        let err = load_server_config(&key, &key).unwrap_err();
        assert!(err.contains("no PEM certificate"), "{err}");
    }

    /// A self-signed pair written into `dir`, owner-only: (cert path, key path).
    fn write_pair(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert = dir.join("cert.pem");
        let key = dir.join("key.pem");
        std::fs::write(&cert, pair.cert.pem()).unwrap();
        std::fs::write(&key, pair.signing_key.serialize_pem()).unwrap();
        // Story 22-5: TLS files must be owner-only.
        hekma_engine::restrict_to_owner(&cert).unwrap();
        hekma_engine::restrict_to_owner(&key).unwrap();
        (cert, key)
    }

    #[test]
    fn a_certificate_block_with_a_corrupt_body_is_refused_as_invalid_pem() {
        let dir = tempfile::tempdir().unwrap();
        let (_cert, key) = write_pair(dir.path());
        let corrupt = dir.path().join("corrupt.pem");
        std::fs::write(
            &corrupt,
            "-----BEGIN CERTIFICATE-----\n!!!! not base64 !!!!\n-----END CERTIFICATE-----\n",
        )
        .unwrap();
        hekma_engine::restrict_to_owner(&corrupt).unwrap();
        // Static assertion messages: a refusal about TLS material is never
        // echoed into the test log.
        let err = load_server_config(&corrupt, &key).unwrap_err();
        assert!(
            err.contains("is not valid PEM"),
            "a corrupt block is not PEM"
        );
        assert!(err.contains("corrupt.pem"), "the refusal names the file");
    }

    #[test]
    fn a_good_certificate_with_a_missing_or_keyless_key_file_names_the_key_path() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, _key) = write_pair(dir.path());
        let missing = dir.path().join("absent-key.pem");
        let err = load_server_config(&cert, &missing).unwrap_err();
        assert!(
            err.contains("could not read a PEM private key from"),
            "a missing key file has no key to read"
        );
        assert!(err.contains("absent-key.pem"), "the refusal names the key");
        // A key slot that holds only a certificate has no key to read either.
        let err = load_server_config(&cert, &cert).unwrap_err();
        assert!(
            err.contains("could not read a PEM private key from"),
            "a certificate in the key slot has no key to read"
        );
    }

    /// The openssl-made fixtures (`tests/fixtures/tls`): the same pair of
    /// files an operator passes, copied owner-only into `dir`.
    fn fixture_pair(dir: &Path, cert: &str, key: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tls");
        let (cert_path, key_path) = (dir.join(cert), dir.join(key));
        std::fs::copy(base.join(cert), &cert_path).unwrap();
        std::fs::copy(base.join(key), &key_path).unwrap();
        hekma_engine::restrict_to_owner(&cert_path).unwrap();
        hekma_engine::restrict_to_owner(&key_path).unwrap();
        (cert_path, key_path)
    }

    #[test]
    fn an_openssl_ec_p256_key_loads_as_pkcs8_and_as_sec1() {
        // `openssl ecparam -name prime256v1 -genkey -noout` writes SEC1
        // (`EC PRIVATE KEY`); `openssl pkcs8 -topk8 -nocrypt` of it writes
        // PKCS#8 (`PRIVATE KEY`). Both fit their certificate.
        for key in ["ec-p256-pkcs8.key", "ec-p256-sec1.key"] {
            let dir = tempfile::tempdir().unwrap();
            let (cert, key_path) = fixture_pair(dir.path(), "ec-p256.crt", key);
            let pem = std::fs::read_to_string(&key_path).unwrap();
            let marker = if key.contains("sec1") {
                "BEGIN EC PRIVATE KEY"
            } else {
                "BEGIN PRIVATE KEY"
            };
            assert!(pem.contains(marker), "the fixture's own form");
            assert!(
                load_server_config(&cert, &key_path).is_ok(),
                "an EC P-256 key in this form loads"
            );
        }
    }

    #[test]
    fn an_ec_p384_pkcs8_key_loads() {
        let dir = tempfile::tempdir().unwrap();
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let (cert_path, key_path) = (dir.path().join("c.pem"), dir.path().join("k.pem"));
        std::fs::write(&cert_path, cert.pem()).unwrap();
        std::fs::write(&key_path, key.serialize_pem()).unwrap();
        hekma_engine::restrict_to_owner(&cert_path).unwrap();
        hekma_engine::restrict_to_owner(&key_path).unwrap();
        assert!(load_server_config(&cert_path, &key_path).is_ok());
    }

    #[test]
    fn an_ec_key_with_explicit_curve_parameters_is_named_not_blamed_on_the_pairing() {
        // What LibreSSL's `openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256
        // -nodes` (macOS /usr/bin/openssl) writes: PKCS#8 whose curve is
        // spelled out, not named. ring cannot take it.
        let dir = tempfile::tempdir().unwrap();
        let (cert, key) = fixture_pair(
            dir.path(),
            "ec-p256-explicit.crt",
            "ec-p256-explicit-pkcs8.key",
        );
        let err = load_server_config(&cert, &key).unwrap_err();
        assert!(
            err.contains("explicit curve parameters") && err.contains("prime256v1"),
            "the refusal names the cause and the remedy"
        );
        assert!(
            err.contains("ec-p256-explicit-pkcs8.key"),
            "the refusal names the key file"
        );
        assert!(
            !err.contains("does not fit"),
            "a key that cannot be read is not blamed on the certificate"
        );
    }

    #[test]
    fn a_key_that_parses_as_pem_but_not_as_a_key_is_not_blamed_on_the_pairing() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, _key) = write_pair(dir.path());
        let junk = dir.path().join("junk.pem");
        std::fs::write(
            &junk,
            "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n",
        )
        .unwrap();
        hekma_engine::restrict_to_owner(&junk).unwrap();
        let err = load_server_config(&cert, &junk).unwrap_err();
        assert!(
            err.contains("is not a private key this build can use")
                && err.contains("PKCS#8")
                && err.contains("SEC1")
                && err.contains("junk.pem"),
            "the refusal names the file and the forms taken"
        );
        assert!(!err.contains("does not fit"));
    }

    #[test]
    fn explicit_parameter_detection_reads_both_encodings_and_nothing_else() {
        use rustls_pki_types::{PrivatePkcs8KeyDer, PrivateSec1KeyDer};
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tls");
        let read = |name: &str| PrivateKeyDer::from_pem_file(base.join(name)).unwrap();
        assert!(ec_key_has_explicit_parameters(&read(
            "ec-p256-explicit-pkcs8.key"
        )));
        assert!(!ec_key_has_explicit_parameters(&read("ec-p256-pkcs8.key")));
        assert!(!ec_key_has_explicit_parameters(&read("ec-p256-sec1.key")));
        // The SEC1 form of the explicit key (`openssl ec` of it).
        let explicit_sec1 = PrivateKeyDer::from_pem_file(base.join("ec-p256-explicit-sec1.key"))
            .expect("the explicit SEC1 fixture");
        assert!(matches!(explicit_sec1, PrivateKeyDer::Sec1(_)));
        assert!(ec_key_has_explicit_parameters(&explicit_sec1));
        // Garbage, truncated and long-form-length inputs are never explicit.
        for bytes in [
            vec![],
            vec![0x30],
            vec![0x30, 0x80],
            vec![0x30, 0x05, 0x02],
            vec![0x30, 0x84, 0xff, 0xff, 0xff, 0xff, 0x00],
            vec![0x30, 0x03, 0x02, 0x01, 0x00],
            vec![0x30, 0x06, 0x02, 0x01, 0x00, 0x30, 0x01, 0x00],
            vec![0x30, 0x07, 0x02, 0x01, 0x00, 0x04, 0x00, 0xa0, 0x00],
        ] {
            assert!(!ec_key_has_explicit_parameters(&PrivateKeyDer::Pkcs8(
                PrivatePkcs8KeyDer::from(bytes.clone())
            )));
            assert!(!ec_key_has_explicit_parameters(&PrivateKeyDer::Sec1(
                PrivateSec1KeyDer::from(bytes)
            )));
        }
        // A named-curve key written by another tool (rcgen) is not explicit.
        let dir = tempfile::tempdir().unwrap();
        let (_cert, other) = write_pair(dir.path());
        let named = PrivateKeyDer::from_pem_file(&other).unwrap();
        assert!(!ec_key_has_explicit_parameters(&named));
    }

    #[tokio::test]
    async fn the_tls_listener_reports_its_bound_address() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, key) = write_pair(dir.path());
        let config = load_server_config(&cert, &key).unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bound = tcp.local_addr().unwrap();
        let (listener, task) = TlsListener::new(tcp, config).unwrap();
        let reported = axum::serve::Listener::local_addr(&listener).unwrap();
        assert_eq!(reported, bound);
        assert!(reported.ip().is_loopback());
        task.abort();
        let _ = task.await;
    }

    #[tokio::test]
    async fn an_accept_after_the_accept_task_is_gone_never_resolves() {
        // At shutdown the accept task is aborted; the router's accept must
        // then park forever (the graceful shutdown ends the serve future),
        // never hand back a connection or spin.
        let dir = tempfile::tempdir().unwrap();
        let (cert, key) = write_pair(dir.path());
        let config = load_server_config(&cert, &key).unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (mut listener, task) = TlsListener::new(tcp, config).unwrap();
        task.abort();
        let _ = task.await;
        let accepted = tokio::time::timeout(
            Duration::from_millis(100),
            axum::serve::Listener::accept(&mut listener),
        )
        .await;
        assert!(
            accepted.is_err(),
            "with no accept task left, accept parks instead of resolving"
        );
    }

    #[test]
    fn reloadable_cert_resolver_reloads_valid_pem_and_keeps_last_good_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let (cert_path, key_path) = write_pair(dir.path());
        let (_cfg, resolver) = load_reloadable_server_config(&cert_path, &key_path).unwrap();
        let first_der = resolver
            .current
            .read()
            .unwrap()
            .cert
            .first()
            .unwrap()
            .as_ref()
            .to_vec();

        // Corrupt the cert file: reload must fail AND retain the previous CertifiedKey.
        std::fs::write(&cert_path, b"not-a-valid-pem").unwrap();
        assert!(resolver.reload().is_err());
        assert_eq!(
            resolver
                .current
                .read()
                .unwrap()
                .cert
                .first()
                .unwrap()
                .as_ref(),
            first_der.as_slice()
        );

        // Write a fresh valid cert/key pair: reload succeeds and swaps the cert.
        let fresh = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        std::fs::write(&cert_path, fresh.cert.pem()).unwrap();
        std::fs::write(&key_path, fresh.signing_key.serialize_pem()).unwrap();
        hekma_engine::restrict_to_owner(&cert_path).unwrap();
        hekma_engine::restrict_to_owner(&key_path).unwrap();
        resolver.reload().unwrap();
        let second_der = resolver
            .current
            .read()
            .unwrap()
            .cert
            .first()
            .unwrap()
            .as_ref()
            .to_vec();
        assert_ne!(first_der, second_der);
    }
}

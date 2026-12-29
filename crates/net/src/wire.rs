//! What a connection is made of: a socket, with TLS over it if the hotel has a certificate.

use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

/// Who the hotel can prove to be, so that its pages can be on `https` and connect with `wss` without a proxy that does
/// it for them.
#[derive(Clone)]
pub struct Certificate(TlsAcceptor);

impl std::fmt::Debug for Certificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Certificate(<redacted>)")
    }
}

/// A certificate is of no use.
#[derive(Debug, thiserror::Error)]
pub enum CertificateError {
    /// One of the files is not written as PEM, or has nothing of its kind in it.
    #[error("it is not written as PEM: {0}")]
    Unread(#[from] rustls::pki_types::pem::Error),
    /// The key does not go with it, or is of a kind nobody knows.
    #[error("{0}")]
    Unfit(#[from] rustls::Error),
}

/// The same library as everything else here that seals or signs.
#[expect(
    deprecated,
    reason = "the other library is in C and is wanted for what no quantum computer can break, which nobody here asks for"
)]
fn provider() -> CryptoProvider {
    ring::default_provider()
}

impl Certificate {
    /// Reads one, with those that vouch for it after it, and its private key. Both are PEM.
    ///
    /// # Errors
    ///
    /// [`CertificateError`] when it cannot be used.
    pub fn read(chain: &[u8], key: &[u8]) -> Result<Self, CertificateError> {
        let chain = CertificateDer::pem_slice_iter(chain).collect::<Result<Vec<_>, _>>()?;
        let key = PrivateKeyDer::from_pem_slice(key)?;
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(chain, key)?;
        Ok(Self(TlsAcceptor::from(Arc::new(config))))
    }
}

/// A connection, with or without TLS.
#[derive(Debug)]
pub(crate) enum Wire {
    Bare(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl Wire {
    /// Takes over a socket, once the client is content with who the hotel is if that has a certificate.
    pub(crate) async fn over(
        socket: TcpStream,
        certificate: Option<&Certificate>,
    ) -> io::Result<Self> {
        match certificate {
            None => Ok(Self::Bare(socket)),
            Some(Certificate(acceptor)) => {
                let stream = acceptor.accept(socket).await?;
                Ok(Self::Tls(Box::new(stream)))
            }
        }
    }
}

impl AsyncRead for Wire {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Bare(stream) => Pin::new(stream).poll_read(cx, buf),
            Self::Tls(stream) => Pin::new(stream).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Wire {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Bare(stream) => Pin::new(stream).poll_write(cx, buf),
            Self::Tls(stream) => Pin::new(stream).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Bare(stream) => Pin::new(stream).poll_flush(cx),
            Self::Tls(stream) => Pin::new(stream).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Bare(stream) => Pin::new(stream).poll_shutdown(cx),
            Self::Tls(stream) => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

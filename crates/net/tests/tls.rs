//! A client that comes in over TLS, which the hotel speaks itself.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use ::ring::rand::SystemRandom;
use ::ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use polaris_net::{Certificate, ConnectionEvent, Origins, ServerConfig, serve};
use polaris_protocol::{Header, Packet, PacketWriter, frame};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsConnector;
use tokio_tungstenite::client_async;
use tokio_tungstenite::tungstenite::Message;

/// Something written in DER, which says what it is and how long.
fn der(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let inside = parts.concat();
    // Only the shortest way to write a length will do.
    let length = match u8::try_from(inside.len()) {
        Ok(length @ ..=127) => vec![length],
        Ok(length) => vec![0x81, length],
        Err(_) => {
            let [high, low] = u16::try_from(inside.len()).unwrap().to_be_bytes();
            vec![0x82, high, low]
        }
    };
    [&[kind], &length[..], &inside].concat()
}

fn pem(kind: &str, der: &[u8]) -> String {
    let text = STANDARD.encode(der);
    format!("-----BEGIN {kind}-----\n{text}\n-----END {kind}-----\n")
}

/// A certificate for `hotel.test` that vouches for itself, and its private key.
fn made() -> (Vec<u8>, Vec<u8>) {
    let random = SystemRandom::new();
    let kind = &ECDSA_P256_SHA256_ASN1_SIGNING;
    let private = EcdsaKeyPair::generate_pkcs8(kind, &random).unwrap();
    let key = EcdsaKeyPair::from_pkcs8(kind, private.as_ref(), &random).unwrap();

    let signed_so = der(0x30, &[&[6, 8, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, 2]]);
    let key_of = [
        &[6, 7, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1],
        &[6, 8, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7][..],
    ];
    let public = [&[0], key.public_key().as_ref()].concat();
    let public = der(0x30, &[&der(0x30, &key_of), &der(3, &[&public])]);
    let name = der(0x30, &[&der(0x82, &[b"hotel.test"])]);
    let name = der(0x30, &[&[6, 3, 0x55, 0x1D, 0x11], &der(4, &[&name])]);
    let says = der(
        0x30,
        &[
            &[0xA0, 3, 2, 1, 2],
            &[2, 1, 1],
            &signed_so,
            &der(0x30, &[]),
            &der(
                0x30,
                &[&der(23, &[b"200101000000Z"]), &der(23, &[b"491231235959Z"])],
            ),
            &der(0x30, &[]),
            &public,
            &der(0xA3, &[&der(0x30, &[&name])]),
        ],
    );
    let signature = key.sign(&random, &says).unwrap();
    let signature = der(3, &[&[0], signature.as_ref()]);
    let whole = der(0x30, &[&says, &signed_so, &signature]);
    (whole, private.as_ref().to_vec())
}

fn certificate() -> (Certificate, TlsConnector) {
    let (made, key) = made();
    let mut roots = RootCertStore::empty();
    roots.add(made.clone().into()).unwrap();
    let client = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let (chain, key) = (pem("CERTIFICATE", &made), pem("PRIVATE KEY", &key));
    let certificate = Certificate::read(chain.as_bytes(), key.as_bytes()).unwrap();
    (certificate, TlsConnector::from(Arc::new(client)))
}

#[expect(deprecated, reason = "it is what the server has")]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_and_a_page_come_in_over_tls_and_nobody_without() {
    let (certificate, connector) = certificate();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, events) = channel::<ConnectionEvent>();
    let config = ServerConfig {
        origins: Origins::parse("*"),
        certificate: Some(certificate),
        ..ServerConfig::default()
    };
    tokio::spawn(serve(listener, config, sender, std::future::pending()));

    let connect = || async {
        let stream = TcpStream::connect(address).await.unwrap();
        let name = ServerName::try_from("hotel.test").unwrap();
        connector.connect(name, stream).await.unwrap()
    };
    let (mut client, _) = client_async("wss://hotel.test/", connect().await)
        .await
        .unwrap();
    let mut said = Vec::new();
    frame::encode_into(&mut said, Header::new(4000), b"hello").unwrap();
    client.send(Message::binary(said)).await.unwrap();
    let next = || events.recv_timeout(Duration::from_secs(5)).unwrap();
    let ConnectionEvent::Opened { outbound, .. } = next() else {
        panic!("it opens first");
    };
    assert!(matches!(next(), ConnectionEvent::Packet { body, .. } if body == b"hello"));
    let mut packet = PacketWriter::new(Header::new(10));
    packet.write_i32(7);
    outbound.send(&Packet::seal(packet).unwrap()).unwrap();
    let heard = client.next().await.unwrap().unwrap().into_data();
    assert_eq!(heard.as_ref(), [0, 0, 0, 6, 0, 10, 0, 0, 0, 7]);

    let mut bare = TcpStream::connect(address).await.unwrap();
    bare.write_all(b"GET /api/health HTTP/1.1\r\nHost: hotel.test\r\n\r\n")
        .await
        .unwrap();
    let mut heard = Vec::new();
    // It may be cut off before it has heard everything.
    drop(bare.read_to_end(&mut heard).await);
    assert!(!heard.starts_with(b"HTTP"));
}

#[test]
fn a_certificate_wants_a_key_of_its_own() {
    let [(one, _), (_, other)] = [made(), made()];
    let (chain, key) = (pem("CERTIFICATE", &one), pem("PRIVATE KEY", &other));
    assert!(Certificate::read(chain.as_bytes(), key.as_bytes()).is_err());
    assert!(Certificate::read(b"", key.as_bytes()).is_err());
    assert!(Certificate::read(chain.as_bytes(), b"no key").is_err());
}

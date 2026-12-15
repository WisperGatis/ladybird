/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Drives the C ABI against a local OpenSSL server with a self-signed certificate, the same way TLSv12.cpp does.

use std::ffi::CString;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::thread;

use libtls_rust::*;
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::hash::MessageDigest;
use openssl::pkey::PKey;
use openssl::rsa::Rsa;
use openssl::ssl::{SslAcceptor, SslFiletype, SslMethod};
use openssl::x509::extension::SubjectAlternativeName;
use openssl::x509::{X509, X509NameBuilder};

struct TestCertificate {
    dir: PathBuf,
    cert_path: PathBuf,
    key_path: PathBuf,
}

static NEXT_DIRECTORY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn make_certificate() -> TestCertificate {
    let index = NEXT_DIRECTORY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("libtls-test-{}-{index}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();

    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", "localhost").unwrap();
    let name = name.build();

    let mut builder = X509::builder().unwrap();
    builder.set_version(2).unwrap();
    let serial = BigNum::from_u32(1).unwrap().to_asn1_integer().unwrap();
    builder.set_serial_number(&serial).unwrap();
    builder.set_subject_name(&name).unwrap();
    builder.set_issuer_name(&name).unwrap();
    builder.set_pubkey(&key).unwrap();
    builder.set_not_before(&Asn1Time::days_from_now(0).unwrap()).unwrap();
    builder.set_not_after(&Asn1Time::days_from_now(1).unwrap()).unwrap();
    let san = SubjectAlternativeName::new()
        .dns("localhost")
        .build(&builder.x509v3_context(None, None))
        .unwrap();
    builder.append_extension(san).unwrap();
    builder.sign(&key, MessageDigest::sha256()).unwrap();
    let cert = builder.build();

    let cert_path = dir.join("cert.pem");
    let key_path = dir.join("key.pem");
    fs::write(&cert_path, cert.to_pem().unwrap()).unwrap();
    fs::write(&key_path, key.private_key_to_pem_pkcs8().unwrap()).unwrap();
    TestCertificate {
        dir,
        cert_path,
        key_path,
    }
}

// Accepts `connections` TLS connections. Each successful one echoes a 4-byte "ping" as "pong", then sends close_notify.
fn spawn_server(certificate: &TestCertificate, connections: usize) -> (u16, thread::JoinHandle<()>) {
    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).unwrap();
    acceptor
        .set_private_key_file(&certificate.key_path, SslFiletype::PEM)
        .unwrap();
    acceptor.set_certificate_chain_file(&certificate.cert_path).unwrap();
    let acceptor = acceptor.build();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        for _ in 0..connections {
            let (stream, _) = listener.accept().unwrap();
            let Ok(mut tls) = acceptor.accept(stream) else {
                continue;
            };
            use std::io::{Read, Write};
            let mut buffer = [0u8; 4];
            if tls.read_exact(&mut buffer).is_ok() && &buffer == b"ping" {
                tls.write_all(b"pong").unwrap();
            }
            let _ = tls.shutdown();
        }
    });
    (port, handle)
}

// Runs the handshake loop as TLSv12::connect_internal does, on a blocking socket.
unsafe fn handshake(conn: *mut LibTlsConnection) -> LibTlsStatus {
    loop {
        let status = unsafe { libtls_connection_handshake(conn) };
        if status != LibTlsStatus::WantRead && status != LibTlsStatus::WantWrite {
            return status;
        }
    }
}

fn host_cstring(host: &str) -> CString {
    CString::new(host).unwrap()
}

#[test]
fn handshake_round_trip_and_close() {
    let certificate = make_certificate();
    let (port, server) = spawn_server(&certificate, 1);

    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let host = host_cstring("localhost");
    let root = host_cstring(certificate.cert_path.to_str().unwrap());
    let conn = unsafe { libtls_connection_create(stream.as_raw_fd(), host.as_ptr(), root.as_ptr()) };
    assert!(unsafe { libtls_connection_setup_error(conn) }.is_null());
    assert!(unsafe { libtls_connection_has_ssl(conn) });

    assert_eq!(unsafe { handshake(conn) }, LibTlsStatus::Ok);

    let mut written = 0usize;
    let status = unsafe { libtls_connection_write(conn, b"ping".as_ptr(), 4, &raw mut written) };
    assert!(status == LibTlsStatus::Ok && written == 4);

    let mut buffer = [0u8; 16];
    let mut read = 0usize;
    let status = unsafe { libtls_connection_read(conn, buffer.as_mut_ptr(), buffer.len(), &raw mut read) };
    assert!(status == LibTlsStatus::Ok);
    assert_eq!(&buffer[..read], b"pong");

    let mut pending = 0usize;
    assert!(unsafe { libtls_connection_pending(conn, &raw mut pending) });
    assert_eq!(pending, 0);

    // The server sends close_notify after the reply, so the next read reports a clean close.
    let status = unsafe { libtls_connection_read(conn, buffer.as_mut_ptr(), buffer.len(), &raw mut read) };
    assert!(status == LibTlsStatus::ZeroReturn);

    unsafe { libtls_connection_shutdown(conn) };
    unsafe { libtls_connection_free_ssl(conn) };
    assert!(!unsafe { libtls_connection_has_ssl(conn) });
    let mut pending = 0usize;
    assert!(!unsafe { libtls_connection_pending(conn, &raw mut pending) });
    unsafe { libtls_connection_destroy(conn) };

    server.join().unwrap();
    drop(stream);
    let _ = fs::remove_dir_all(&certificate.dir);
}

#[test]
fn handshake_fails_for_wrong_host() {
    let certificate = make_certificate();
    let (port, server) = spawn_server(&certificate, 1);

    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let host = host_cstring("example.invalid");
    let root = host_cstring(certificate.cert_path.to_str().unwrap());
    let conn = unsafe { libtls_connection_create(stream.as_raw_fd(), host.as_ptr(), root.as_ptr()) };
    assert!(unsafe { libtls_connection_setup_error(conn) }.is_null());

    assert_eq!(unsafe { handshake(conn) }, LibTlsStatus::FatalSsl);
    let mut length = 0usize;
    let errors = unsafe { libtls_connection_openssl_errors(conn, &raw mut length) };
    assert!(length > 0 && !errors.is_null());

    unsafe { libtls_connection_free_ssl(conn) };
    unsafe { libtls_connection_destroy(conn) };
    drop(stream);
    server.join().unwrap();
    let _ = fs::remove_dir_all(&certificate.dir);
}

#[test]
fn setup_reports_failure_site() {
    // An unreadable root path is ignored, as the C++ code did, so setup itself must still succeed.
    let host = host_cstring("localhost");
    let root = host_cstring("/nonexistent/path/to/roots.pem");
    let conn = unsafe { libtls_connection_create(-1, host.as_ptr(), root.as_ptr()) };
    assert!(unsafe { libtls_connection_setup_error(conn) }.is_null());
    unsafe { libtls_connection_destroy(conn) };
}

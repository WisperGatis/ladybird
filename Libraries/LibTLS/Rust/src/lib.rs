/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// TLS client connection state for Libraries/LibTLS/TLSv12.cpp. The OpenSSL objects (SSL_CTX, SSL, BIO) live here.
// The C++ side keeps the socket, the select()-based waits and the Core::Socket interface. Each function mirrors one
// step of the former C++ implementation, including the error strings and the status mapping.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use std::ffi::{CStr, c_char, c_int};
use std::ptr;

use openssl_sys as ffi;

// OpenSSL functions that openssl-sys does not expose. They are declared inside these helpers rather than at module
// level, so cbindgen does not export their OpenSSL types into the C header.
unsafe fn ssl_set1_host(ssl: *mut ffi::SSL, hostname: *const c_char) -> c_int {
    unsafe extern "C" {
        fn SSL_set1_host(ssl: *mut ffi::SSL, hostname: *const c_char) -> c_int;
    }
    // SAFETY: The caller passes a valid SSL object and a NUL-terminated hostname.
    unsafe { SSL_set1_host(ssl, hostname) }
}

unsafe fn ssl_has_pending(ssl: *const ffi::SSL) -> c_int {
    unsafe extern "C" {
        fn SSL_has_pending(ssl: *const ffi::SSL) -> c_int;
    }
    // SAFETY: The caller passes a valid SSL object.
    unsafe { SSL_has_pending(ssl) }
}

unsafe fn err_error_string_n(error: std::ffi::c_ulong, buffer: *mut c_char, length: usize) {
    unsafe extern "C" {
        fn ERR_error_string_n(error: std::ffi::c_ulong, buffer: *mut c_char, length: usize);
    }
    // SAFETY: The caller passes a buffer valid for `length` bytes.
    unsafe { ERR_error_string_n(error, buffer, length) }
}

unsafe fn ssl_ctx_load_verify_file(ctx: *mut ffi::SSL_CTX, file: *const c_char) -> c_int {
    unsafe extern "C" {
        fn SSL_CTX_load_verify_file(ctx: *mut ffi::SSL_CTX, file: *const c_char) -> c_int;
    }
    // SAFETY: The caller passes a valid context and a NUL-terminated path.
    unsafe { SSL_CTX_load_verify_file(ctx, file) }
}

#[cfg(windows)]
unsafe fn ssl_ctx_load_verify_store(ctx: *mut ffi::SSL_CTX, uri: *const c_char) -> c_int {
    unsafe extern "C" {
        fn SSL_CTX_load_verify_store(ctx: *mut ffi::SSL_CTX, uri: *const c_char) -> c_int;
    }
    // SAFETY: The caller passes a valid context and a NUL-terminated URI.
    unsafe { SSL_CTX_load_verify_store(ctx, uri) }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibTlsStatus {
    // The operation completed. For reads and writes, the byte count was written to the out parameter.
    Ok = 0,
    // OpenSSL needs the socket to become readable before retrying.
    WantRead = 1,
    // OpenSSL needs the socket to become writable before retrying.
    WantWrite = 2,
    // The peer closed the TLS connection cleanly.
    ZeroReturn = 3,
    // A fatal OpenSSL error occurred. The OpenSSL error text is available through the connection.
    FatalSsl = 4,
    // A system call failed. The errno value is available through the connection.
    Syscall = 5,
    // Any other error.
    Other = 6,
}

pub struct LibTlsConnection {
    ctx: *mut ffi::SSL_CTX,
    ssl: *mut ffi::SSL,
    errno: c_int,
    // Failure site of a setup error, as NUL-terminated text. Null when setup succeeded.
    setup_error: *const c_char,
    // Newline-terminated OpenSSL error lines, captured when the error occurred.
    openssl_errors: Vec<u8>,
}

impl Drop for LibTlsConnection {
    fn drop(&mut self) {
        // SAFETY: Both pointers are either null or owned by this connection, and the SSL is freed before its context.
        unsafe {
            if !self.ssl.is_null() {
                ffi::SSL_free(self.ssl);
            }
            if !self.ctx.is_null() {
                ffi::SSL_CTX_free(self.ctx);
            }
        }
    }
}

// Captures the OpenSSL error queue into the connection, one line per error, as ERR_print_errors_cb did before.
unsafe fn capture_openssl_errors(conn: &mut LibTlsConnection) {
    conn.openssl_errors.clear();
    loop {
        // SAFETY: ERR_get_error has no preconditions.
        let code = unsafe { ffi::ERR_get_error() };
        if code == 0 {
            break;
        }
        let mut buffer = [0 as c_char; 256];
        // SAFETY: The buffer is valid for the length passed.
        unsafe { err_error_string_n(code, buffer.as_mut_ptr(), buffer.len()) };
        // SAFETY: ERR_error_string_n writes a NUL-terminated string.
        let line = unsafe { CStr::from_ptr(buffer.as_ptr()) };
        conn.openssl_errors.extend_from_slice(line.to_bytes());
        conn.openssl_errors.push(b'\n');
    }
}

fn last_errno() -> c_int {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

// Maps an SSL_get_error() result to a status, recording errno or the OpenSSL error queue where the C++ code did.
unsafe fn map_ssl_error(conn: &mut LibTlsConnection, ssl_error: c_int) -> LibTlsStatus {
    match ssl_error {
        ffi::SSL_ERROR_ZERO_RETURN => LibTlsStatus::ZeroReturn,
        ffi::SSL_ERROR_WANT_READ => LibTlsStatus::WantRead,
        ffi::SSL_ERROR_WANT_WRITE => LibTlsStatus::WantWrite,
        ffi::SSL_ERROR_SSL => {
            // SAFETY: The connection owns the error queue state for this thread's OpenSSL calls.
            unsafe { capture_openssl_errors(conn) };
            LibTlsStatus::FatalSsl
        }
        ffi::SSL_ERROR_SYSCALL => {
            conn.errno = last_errno();
            LibTlsStatus::Syscall
        }
        _ => LibTlsStatus::Other,
    }
}

// Runs the setup steps of TLSv12::connect_internal. Returns the failure site text for the first step that fails.
unsafe fn setup(
    conn: &mut LibTlsConnection,
    fd: c_int,
    host: *const c_char,
    root_certificates_path: *const c_char,
) -> Result<(), &'static CStr> {
    // SAFETY: TLS_client_method has no preconditions, and each call checks its result before use.
    unsafe {
        conn.ctx = ffi::SSL_CTX_new(ffi::TLS_client_method());
        if conn.ctx.is_null() {
            capture_openssl_errors_for_setup(conn);
            return Err(c"SSL_CTX_new(TLS_client_method()) failed");
        }

        // Configure the client to abort the handshake if certificate verification fails.
        ffi::SSL_CTX_set_verify(conn.ctx, ffi::SSL_VERIFY_PEER, None);

        if !root_certificates_path.is_null() {
            // The C++ code ignored the result of this call, so it is ignored here too.
            ssl_ctx_load_verify_file(conn.ctx, root_certificates_path);
        } else {
            // Use the default trusted certificate store.
            #[cfg(windows)]
            let verify_result = ssl_ctx_load_verify_store(conn.ctx, c"org.openssl.winstore://".as_ptr());
            #[cfg(not(windows))]
            let verify_result = ffi::SSL_CTX_set_default_verify_paths(conn.ctx);
            if verify_result != 1 {
                capture_openssl_errors_for_setup(conn);
                #[cfg(windows)]
                return Err(c"ssl_ctx_load_verify_store(ssl_ctx, \"org.openssl.winstore://\") failed");
                #[cfg(not(windows))]
                return Err(c"SSL_CTX_set_default_verify_paths(ssl_ctx) failed");
            }
        }

        // Require a minimum TLS version of TLSv1.2.
        if ffi::SSL_CTX_set_min_proto_version(conn.ctx, ffi::TLS1_2_VERSION as _) != 1 {
            capture_openssl_errors_for_setup(conn);
            return Err(c"SSL_CTX_set_min_proto_version(ssl_ctx, TLS1_2_VERSION) failed");
        }

        conn.ssl = ffi::SSL_new(conn.ctx);
        if conn.ssl.is_null() {
            capture_openssl_errors_for_setup(conn);
            return Err(c"SSL_new(ssl_ctx) failed");
        }

        // Tell the server which hostname we are attempting to connect to in case the server supports multiple hosts.
        if ffi::SSL_set_tlsext_host_name(conn.ssl, host as *mut c_char) != 1 {
            capture_openssl_errors_for_setup(conn);
            return Err(c"SSL_set_tlsext_host_name(ssl, host.characters()) failed");
        }

        // Ensure we check that the server has supplied a certificate for the hostname that we were expecting.
        if ssl_set1_host(conn.ssl, host) != 1 {
            capture_openssl_errors_for_setup(conn);
            return Err(c"ssl_set1_host(ssl, host.characters()) failed");
        }

        let bio = ffi::BIO_new_socket(fd, 0);
        if bio.is_null() {
            capture_openssl_errors_for_setup(conn);
            return Err(c"BIO_new_socket(socket->fd(), 0) failed");
        }

        // SSL takes ownership of the BIO and will handle freeing it.
        ffi::SSL_set_bio(conn.ssl, bio, bio);
    }
    Ok(())
}

unsafe fn capture_openssl_errors_for_setup(conn: &mut LibTlsConnection) {
    // SAFETY: Called only from setup, where the OpenSSL error queue belongs to this connection's calls.
    unsafe { capture_openssl_errors(conn) };
}

// Creates a connection on a non-blocking socket. Always returns a handle that must be released with
// libtls_connection_destroy. When setup fails, libtls_connection_setup_error returns the failure site.
///
/// # Safety
/// `host` must be a valid NUL-terminated string. `root_certificates_path` must be null or a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_create(
    fd: c_int,
    host: *const c_char,
    root_certificates_path: *const c_char,
) -> *mut LibTlsConnection {
    let mut conn = Box::new(LibTlsConnection {
        ctx: ptr::null_mut(),
        ssl: ptr::null_mut(),
        errno: 0,
        setup_error: ptr::null(),
        openssl_errors: Vec::new(),
    });
    // SAFETY: The caller guarantees the string arguments are valid.
    if let Err(message) = unsafe { setup(&mut conn, fd, host, root_certificates_path) } {
        conn.setup_error = message.as_ptr();
    }
    Box::into_raw(conn)
}

/// # Safety
/// `conn` must come from libtls_connection_create and must not be used after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_destroy(conn: *mut LibTlsConnection) {
    if !conn.is_null() {
        // SAFETY: The caller passes a pointer from libtls_connection_create that has not been destroyed.
        drop(unsafe { Box::from_raw(conn) });
    }
}

/// Returns the failure site of a setup error as a NUL-terminated string, or null when setup succeeded.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_setup_error(conn: *const LibTlsConnection) -> *const c_char {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe { (*conn).setup_error }
}

/// Returns the OpenSSL error lines captured for the last failure. The text is not NUL-terminated.
///
/// # Safety
/// `conn` must be a valid connection pointer, and `length` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_openssl_errors(
    conn: *const LibTlsConnection,
    length: *mut usize,
) -> *const u8 {
    // SAFETY: The caller passes valid pointers.
    unsafe {
        *length = (*conn).openssl_errors.len();
        (*conn).openssl_errors.as_ptr()
    }
}

/// Returns the errno captured for the last system call failure.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_errno(conn: *const LibTlsConnection) -> c_int {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe { (*conn).errno }
}

/// Returns true while an SSL object is attached, false after it was freed.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_has_ssl(conn: *const LibTlsConnection) -> bool {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe { !(*conn).ssl.is_null() }
}

/// Performs one handshake step. Returns Ok when the handshake completed.
///
/// # Safety
/// `conn` must be a valid connection pointer with an attached SSL object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_handshake(conn: *mut LibTlsConnection) -> LibTlsStatus {
    // SAFETY: The caller passes a valid connection pointer with an attached SSL object.
    unsafe {
        let ssl = (*conn).ssl;
        let ret = ffi::SSL_connect(ssl);
        if ret == 1 {
            return LibTlsStatus::Ok;
        }
        let ssl_error = ffi::SSL_get_error(ssl, ret);
        map_ssl_error(&mut *conn, ssl_error)
    }
}

/// Reads up to `length` bytes into `buffer`. On Ok, the byte count is written to `out_read`.
///
/// # Safety
/// `conn` must be a valid connection pointer with an attached SSL object. `buffer` must be valid for `length` bytes,
/// and `out_read` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_read(
    conn: *mut LibTlsConnection,
    buffer: *mut u8,
    length: usize,
    out_read: *mut usize,
) -> LibTlsStatus {
    // SAFETY: The caller guarantees the pointers are valid for the stated lengths.
    unsafe {
        let ssl = (*conn).ssl;
        let length = length.min(c_int::MAX as usize);
        let ret = ffi::SSL_read(ssl, buffer.cast(), length as c_int);
        if ret <= 0 {
            let ssl_error = ffi::SSL_get_error(ssl, ret);
            return map_ssl_error(&mut *conn, ssl_error);
        }
        *out_read = ret as usize;
        LibTlsStatus::Ok
    }
}

/// Writes `length` bytes from `buffer`. On Ok, the byte count is written to `out_written`.
///
/// # Safety
/// `conn` must be a valid connection pointer with an attached SSL object. `buffer` must be valid for `length` bytes,
/// and `out_written` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_write(
    conn: *mut LibTlsConnection,
    buffer: *const u8,
    length: usize,
    out_written: *mut usize,
) -> LibTlsStatus {
    // SAFETY: The caller guarantees the pointers are valid for the stated lengths.
    unsafe {
        let ssl = (*conn).ssl;
        let length = length.min(c_int::MAX as usize);
        let ret = ffi::SSL_write(ssl, buffer.cast(), length as c_int);
        if ret <= 0 {
            let ssl_error = ffi::SSL_get_error(ssl, ret);
            return map_ssl_error(&mut *conn, ssl_error);
        }
        *out_written = ret as usize;
        LibTlsStatus::Ok
    }
}

/// Peeks at one byte to detect fatal errors on the underlying connection. Only FatalSsl and Syscall need action.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_peek(conn: *mut LibTlsConnection) -> LibTlsStatus {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe {
        let ssl = (*conn).ssl;
        if ssl.is_null() {
            return LibTlsStatus::Other;
        }
        let mut buffer = [0u8; 1];
        let ret = ffi::SSL_peek(ssl, buffer.as_mut_ptr().cast(), 1);
        if ret > 0 {
            return LibTlsStatus::Ok;
        }
        let ssl_error = ffi::SSL_get_error(ssl, ret);
        match map_ssl_error(&mut *conn, ssl_error) {
            status @ (LibTlsStatus::FatalSsl | LibTlsStatus::Syscall) => status,
            _ => LibTlsStatus::Other,
        }
    }
}

/// Returns the number of buffered decrypted bytes. Returns false when no SSL object is attached.
///
/// # Safety
/// `conn` must be a valid connection pointer, and `out_pending` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_pending(conn: *const LibTlsConnection, out_pending: *mut usize) -> bool {
    // SAFETY: The caller passes valid pointers.
    unsafe {
        let ssl = (*conn).ssl;
        if ssl.is_null() {
            return false;
        }
        *out_pending = ffi::SSL_pending(ssl) as usize;
        true
    }
}

/// Returns true when decrypted bytes are buffered. Returns false when no SSL object is attached.
///
/// # Safety
/// `conn` must be a valid connection pointer, and `out_has_pending` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_has_pending(
    conn: *const LibTlsConnection,
    out_has_pending: *mut bool,
) -> bool {
    // SAFETY: The caller passes valid pointers.
    unsafe {
        let ssl = (*conn).ssl;
        if ssl.is_null() {
            return false;
        }
        *out_has_pending = ssl_has_pending(ssl) != 0;
        true
    }
}

/// Sends the TLS close_notify alert if an SSL object is attached.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_shutdown(conn: *mut LibTlsConnection) {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe {
        let ssl = (*conn).ssl;
        if !ssl.is_null() {
            ffi::SSL_shutdown(ssl);
        }
    }
}

/// Frees the SSL object and detaches it. Used after a fatal error, where no further I/O or shutdown may happen.
///
/// # Safety
/// `conn` must be a valid connection pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libtls_connection_free_ssl(conn: *mut LibTlsConnection) {
    // SAFETY: The caller passes a valid connection pointer.
    unsafe {
        let ssl = (*conn).ssl;
        if !ssl.is_null() {
            ffi::SSL_free(ssl);
            (*conn).ssl = ptr::null_mut();
        }
    }
}

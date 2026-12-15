/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Pure lookup tables from Libraries/LibRequests, called from the C++ wrappers in ALPNHttpVersion.cpp,
// NetworkError.cpp and RequestTimingInfo.cpp.

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod alpn_http_version;
mod network_error;

// Writes the static bytes for a lookup result through the out-pointers. Returns false when either out-pointer is
// null or the lookup has no entry.
unsafe fn write_static_bytes(bytes: Option<&'static [u8]>, data: *mut *const u8, length: *mut usize) -> bool {
    let Some(bytes) = bytes else {
        return false;
    };
    if data.is_null() || length.is_null() {
        return false;
    }
    unsafe {
        *data = bytes.as_ptr();
        *length = bytes.len();
    }
    true
}

/// Writes the ALPN identifier for an ALPNHttpVersion value. Returns false for an out-of-range value.
///
/// # Safety
/// Both out-pointers must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_requests_alpn_http_version_name(
    version: u32,
    data: *mut *const u8,
    length: *mut usize,
) -> bool {
    unsafe { write_static_bytes(alpn_http_version::name(version), data, length) }
}

/// Returns true when the value is a known ALPNHttpVersion.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_requests_is_valid_alpn_http_version(version: u32) -> bool {
    alpn_http_version::is_valid(version)
}

/// Writes the message for a NetworkError value. Returns false for an out-of-range value.
///
/// # Safety
/// Both out-pointers must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_requests_network_error_message(
    network_error: u32,
    data: *mut *const u8,
    length: *mut usize,
) -> bool {
    unsafe { write_static_bytes(network_error::message(network_error), data, length) }
}

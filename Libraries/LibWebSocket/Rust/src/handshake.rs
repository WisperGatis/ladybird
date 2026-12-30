/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha1::{Digest, Sha1};
use std::ptr;
use std::slice;

// The GUID that RFC 6455 section 4.2.2 appends to Sec-WebSocket-Key before hashing.
const WEBSOCKET_GUID: &[u8] = b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// base64 of a 20-byte SHA-1 digest is always 28 bytes with padding.
pub const LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH: usize = 28;

/// Computes base64(SHA1(key + GUID)), the value of Sec-WebSocket-Accept, into `accept_key_out`.
///
/// Returns false if a pointer is invalid. On success, exactly LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH bytes are written.
///
/// # Safety
/// `key` must point to `key_length` readable bytes, or be null when `key_length` is zero. `accept_key_out` must point to
/// LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_websocket_compute_accept_key(
    key: *const u8,
    key_length: usize,
    accept_key_out: *mut u8,
) -> bool {
    if accept_key_out.is_null() || (key.is_null() && key_length != 0) {
        return false;
    }

    let key: &[u8] = if key_length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(key, key_length) }
    };

    let mut hasher = Sha1::new();
    hasher.update(key);
    hasher.update(WEBSOCKET_GUID);
    let digest = hasher.finalize();

    let encoded = STANDARD.encode(digest);
    debug_assert_eq!(encoded.len(), LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH);
    unsafe { ptr::copy_nonoverlapping(encoded.as_ptr(), accept_key_out, LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH) };
    true
}

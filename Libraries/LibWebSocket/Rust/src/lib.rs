/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// WebSocket protocol helpers for Libraries/LibWebSocket. The C++ connection code calls these through the C ABI.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod frame;
mod handshake;

pub use frame::*;
pub use handshake::*;

#[cfg(test)]
mod tests {
    use super::*;

    // Example from RFC 6455 section 1.3.
    #[test]
    fn rfc_6455_example_accept_key() {
        let key = b"dGhlIHNhbXBsZSBub25jZQ==";
        let mut out = [0u8; LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH];
        assert!(unsafe { ladybird_websocket_compute_accept_key(key.as_ptr(), key.len(), out.as_mut_ptr()) });
        assert_eq!(&out, b"s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn null_key_is_rejected() {
        let mut out = [0u8; LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH];
        assert!(!unsafe { ladybird_websocket_compute_accept_key(std::ptr::null(), 4, out.as_mut_ptr()) });
    }

    #[test]
    fn empty_key_still_hashes_the_guid() {
        let mut out = [0u8; LADYBIRD_WEBSOCKET_ACCEPT_KEY_LENGTH];
        assert!(unsafe { ladybird_websocket_compute_accept_key(std::ptr::null(), 0, out.as_mut_ptr()) });
        assert_eq!(out.len(), 28);
    }
}

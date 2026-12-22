/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// NB: The order must match the NetworkError enum in Libraries/LibRequests/NetworkError.h.
const MESSAGES: [&[u8]; 13] = [
    b"Unable to resolve proxy",
    b"Unable to resolve host",
    b"Unable to connect",
    b"Timeout reached",
    b"Too many redirects",
    b"SSL handshake failed",
    b"SSL verification failed",
    b"The URL is not formatted properly",
    b"Connection was closed before entire response was received",
    b"Response could not be decoded with its Content-Encoding",
    b"RequestServer is currently unavailable",
    b"RequestServer encountered an error reading a cached HTTP response",
    b"An unexpected network error occurred",
];

pub fn message(network_error: u32) -> Option<&'static [u8]> {
    MESSAGES.get(network_error as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_message() {
        for index in 0..13 {
            assert!(message(index).is_some_and(|bytes| !bytes.is_empty()));
        }
        assert_eq!(message(0), Some(b"Unable to resolve proxy".as_slice()));
        assert_eq!(message(12), Some(b"An unexpected network error occurred".as_slice()));
        assert_eq!(message(13), None);
    }
}

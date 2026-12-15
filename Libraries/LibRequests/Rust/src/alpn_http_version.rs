/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// ALPN identifiers from https://www.iana.org/assignments/tls-extensiontype-values/tls-extensiontype-values.xhtml#alpn-protocol-ids
// NB: The order must match the ALPNHttpVersion enum in Libraries/LibRequests/ALPNHttpVersion.h.
const NAMES: [&[u8]; 6] = [b"", b"http/1.0", b"http/1.1", b"h2", b"h2c", b"h3"];

pub fn name(version: u32) -> Option<&'static [u8]> {
    NAMES.get(version as usize).copied()
}

pub fn is_valid(version: u32) -> bool {
    (version as usize) < NAMES.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_enum_order() {
        assert_eq!(name(0), Some(b"".as_slice()));
        assert_eq!(name(1), Some(b"http/1.0".as_slice()));
        assert_eq!(name(2), Some(b"http/1.1".as_slice()));
        assert_eq!(name(3), Some(b"h2".as_slice()));
        assert_eq!(name(4), Some(b"h2c".as_slice()));
        assert_eq!(name(5), Some(b"h3".as_slice()));
        assert_eq!(name(6), None);
    }

    #[test]
    fn validity_covers_every_enum_value() {
        for version in 0..6 {
            assert!(is_valid(version));
        }
        assert!(!is_valid(6));
        assert!(!is_valid(u32::MAX));
    }
}

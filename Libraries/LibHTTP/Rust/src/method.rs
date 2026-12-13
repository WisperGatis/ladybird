/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Fetch method checks (Fetch, 2.2.1), shared with the StringView overloads of HTTP::is_method and friends in
// Libraries/LibHTTP/Method.cpp.

use crate::{bytes_from_raw, is_token_byte};

// NB: The order must match the normalized method table in Libraries/LibHTTP/Method.cpp.
const NORMALIZED_METHODS: [&[u8]; 6] = [b"DELETE", b"GET", b"HEAD", b"OPTIONS", b"POST", b"PUT"];

// https://fetch.spec.whatwg.org/#concept-method
fn is_method(method: &[u8]) -> bool {
    // A method is a byte sequence that matches the method token production.
    !method.is_empty() && method.iter().all(|&byte| is_token_byte(byte))
}

// https://fetch.spec.whatwg.org/#cors-safelisted-method
fn is_cors_safelisted_method(method: &[u8]) -> bool {
    // A CORS-safelisted method is a method that is `GET`, `HEAD`, or `POST`.
    matches!(method, b"GET" | b"HEAD" | b"POST")
}

// https://fetch.spec.whatwg.org/#forbidden-method
fn is_forbidden_method(method: &[u8]) -> bool {
    // A forbidden method is a method that is a byte-case-insensitive match for `CONNECT`, `TRACE`, or `TRACK`.
    [b"CONNECT".as_slice(), b"TRACE", b"TRACK"]
        .iter()
        .any(|forbidden| method.eq_ignore_ascii_case(forbidden))
}

// https://fetch.spec.whatwg.org/#concept-method-normalize
fn normalized_method_index(method: &[u8]) -> Option<usize> {
    // To normalize a method, if it is a byte-case-insensitive match for `DELETE`, `GET`, `HEAD`, `OPTIONS`, `POST`,
    // or `PUT`, byte-uppercase it.
    NORMALIZED_METHODS
        .iter()
        .position(|normalized| method.eq_ignore_ascii_case(normalized))
}

/// Returns true when the bytes are a method.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_http_is_method(data: *const u8, length: usize) -> bool {
    unsafe { bytes_from_raw(data, length) }.is_some_and(is_method)
}

/// Returns true when the bytes are a CORS-safelisted method.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_http_is_cors_safelisted_method(data: *const u8, length: usize) -> bool {
    unsafe { bytes_from_raw(data, length) }.is_some_and(is_cors_safelisted_method)
}

/// Returns true when the bytes are a forbidden method.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_http_is_forbidden_method(data: *const u8, length: usize) -> bool {
    unsafe { bytes_from_raw(data, length) }.is_some_and(is_forbidden_method)
}

/// Returns the index of the method in the normalized method table, or -1 when the method is not normalized.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_http_normalized_method_index(data: *const u8, length: usize) -> i32 {
    unsafe { bytes_from_raw(data, length) }
        .and_then(normalized_method_index)
        .map_or(-1, |index| index as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_are_tokens() {
        assert!(is_method(b"GET"));
        assert!(is_method(b"PATCH"));
        assert!(is_method(b"M-SEARCH"));
        assert!(!is_method(b""));
        assert!(!is_method(b"GET "));
        assert!(!is_method(b"GE:T"));
    }

    #[test]
    fn cors_safelisted_methods_are_case_sensitive() {
        assert!(is_cors_safelisted_method(b"GET"));
        assert!(is_cors_safelisted_method(b"HEAD"));
        assert!(is_cors_safelisted_method(b"POST"));
        assert!(!is_cors_safelisted_method(b"get"));
        assert!(!is_cors_safelisted_method(b"PUT"));
    }

    #[test]
    fn forbidden_methods_are_case_insensitive() {
        assert!(is_forbidden_method(b"CONNECT"));
        assert!(is_forbidden_method(b"trace"));
        assert!(is_forbidden_method(b"TrAcK"));
        assert!(!is_forbidden_method(b"GET"));
        assert!(!is_forbidden_method(b"TRACES"));
    }

    #[test]
    fn normalized_methods() {
        assert_eq!(normalized_method_index(b"delete"), Some(0));
        assert_eq!(normalized_method_index(b"Get"), Some(1));
        assert_eq!(normalized_method_index(b"PUT"), Some(5));
        assert_eq!(normalized_method_index(b"patch"), None);
        assert_eq!(normalized_method_index(b""), None);
    }
}

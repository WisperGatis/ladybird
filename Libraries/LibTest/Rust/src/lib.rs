/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Test-case name matching and result names behind Libraries/LibTest/TestSuite.cpp. The C++ side keeps the test
// registry, the timing, and the calls into the test functions.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

// Same discriminants as Test::TestResult in Libraries/LibTest/TestResult.h.
const RESULT_NOT_RUN: u8 = 0;
const RESULT_PASSED: u8 = 1;
const RESULT_FAILED: u8 = 2;
const RESULT_REJECTED: u8 = 3;
const RESULT_OVERRUN: u8 = 4;

/// Returns the name printed for a Test::TestResult value. The pointer is static and NUL-terminated.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_test_result_name(result: u8) -> *const std::ffi::c_char {
    match result {
        RESULT_NOT_RUN => c"Not run".as_ptr(),
        RESULT_PASSED => c"Completed".as_ptr(),
        RESULT_FAILED => c"Failed".as_ptr(),
        RESULT_REJECTED => c"Rejected".as_ptr(),
        RESULT_OVERRUN => c"Ran out of randomness".as_ptr(),
        _ => c"Unknown TestResult".as_ptr(),
    }
}

/// Returns true when `name` matches the glob `mask`. `*` matches any run of characters, `?` matches one character,
/// and `\` escapes the next character. Matching is ASCII case-insensitive when `case_insensitive` is set.
///
/// This is the same matcher as AK's StringUtils::matches, without the match-span output that TestSuite does not use.
///
/// # Safety
/// `name` must point to `name_len` readable bytes, and `mask` to `mask_len` readable bytes. Both may be null only
/// when their length is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_test_glob_matches(
    name: *const u8,
    name_len: usize,
    mask: *const u8,
    mask_len: usize,
    case_insensitive: bool,
) -> bool {
    let name = unsafe { bytes_from_raw(name, name_len) };
    let mask = unsafe { bytes_from_raw(mask, mask_len) };
    glob_matches(name, mask, case_insensitive)
}

unsafe fn bytes_from_raw<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees `ptr` points to `len` readable bytes.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    }
}

fn glob_matches(string: &[u8], mask: &[u8], case_insensitive: bool) -> bool {
    if mask == b"*" {
        return true;
    }

    let mut string_index = 0;
    let mut mask_index = 0;

    while string_index < string.len() && mask_index < mask.len() {
        match mask[mask_index] {
            b'*' => {
                if mask_index == mask.len() - 1 {
                    return true;
                }
                while string_index < string.len()
                    && !glob_matches(&string[string_index..], &mask[mask_index + 1..], case_insensitive)
                {
                    string_index += 1;
                }
                // The rest of the mask is matched from here, so this position is not consumed.
                mask_index += 1;
                continue;
            }
            b'?' => {}
            byte => {
                // A backslash that is last in the mask is an exact match. Otherwise it escapes the next byte.
                let expected = if byte == b'\\' && mask_index + 1 < mask.len() {
                    mask_index += 1;
                    mask[mask_index]
                } else {
                    byte
                };
                let actual = string[string_index];
                let differs = if case_insensitive {
                    !expected.eq_ignore_ascii_case(&actual)
                } else {
                    expected != actual
                };
                if differs {
                    return false;
                }
            }
        }
        string_index += 1;
        mask_index += 1;
    }

    if string_index == string.len() {
        // A trailing '*' may match nothing.
        while mask_index < mask.len() && mask[mask_index] == b'*' {
            mask_index += 1;
        }
    }

    string_index == string.len() && mask_index == mask.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str, mask: &str) -> bool {
        glob_matches(name.as_bytes(), mask.as_bytes(), true)
    }

    fn m_cs(name: &str, mask: &str) -> bool {
        glob_matches(name.as_bytes(), mask.as_bytes(), false)
    }

    #[test]
    fn result_names() {
        let name = |r| {
            unsafe { std::ffi::CStr::from_ptr(ladybird_test_result_name(r)) }
                .to_str()
                .unwrap()
        };
        assert_eq!(name(RESULT_NOT_RUN), "Not run");
        assert_eq!(name(RESULT_PASSED), "Completed");
        assert_eq!(name(RESULT_FAILED), "Failed");
        assert_eq!(name(RESULT_REJECTED), "Rejected");
        assert_eq!(name(RESULT_OVERRUN), "Ran out of randomness");
        assert_eq!(name(99), "Unknown TestResult");
    }

    #[test]
    fn star_and_question() {
        assert!(m("anything", "*"));
        assert!(m("", "*"));
        assert!(m("abc", "a?c"));
        assert!(!m("ac", "a?c"));
        assert!(m("abc", "a*"));
        assert!(m("abc", "*c"));
        assert!(m("abXYc", "ab*c"));
        assert!(m("abc", "a*c*"));
        assert!(m("ab", "ab*"));
        assert!(!m("abd", "ab*c"));
    }

    #[test]
    fn exact_and_empty() {
        assert!(m("", ""));
        assert!(!m("a", ""));
        assert!(!m("", "a"));
        assert!(m("Test", "test"));
        assert!(!m_cs("Test", "test"));
        assert!(m_cs("Test", "Test"));
    }

    #[test]
    fn escapes() {
        assert!(m("a*b", "a\\*b"));
        assert!(!m("aXb", "a\\*b"));
        assert!(m("a?", "a\\?"));
        assert!(!m("ab", "a\\?"));
        // A trailing backslash matches a literal backslash.
        assert!(m("a\\", "a\\"));
    }

    #[test]
    fn backtracking() {
        assert!(m("aaab", "*a*b"));
        assert!(m("mississippi", "*issi*ppi"));
        assert!(!m("mississippi", "*issi*pppi"));
    }

    #[test]
    fn raw_entry_point_handles_empty_buffers() {
        let name = b"LibTest";
        let mask = b"lib*";
        // SAFETY: Both buffers are valid for their lengths.
        assert!(unsafe { ladybird_test_glob_matches(name.as_ptr(), name.len(), mask.as_ptr(), mask.len(), true) });
        // SAFETY: A zero length never dereferences the pointer.
        assert!(unsafe { ladybird_test_glob_matches(std::ptr::null(), 0, std::ptr::null(), 0, true) });
    }
}

/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Process-wide state and startup helpers behind Libraries/LibMain/Main.cpp. The C++ main() stays a thin wrapper because
// ladybird_main() is still a C++ function. Every exported function here uses plain C types.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};

// Exit code used when a tool reports an error. Main::return_code_for_errors() defaults to 1.
static RETURN_CODE_FOR_ERRORS: AtomicI32 = AtomicI32::new(1);

// Which step of the open file limit change failed. Used to pick the syscall name in the C++ warning.
pub const LIBMAIN_RLIMIT_OK: c_int = 0;
pub const LIBMAIN_RLIMIT_GETRLIMIT_FAILED: c_int = 1;
pub const LIBMAIN_RLIMIT_SETRLIMIT_FAILED: c_int = 2;

#[unsafe(no_mangle)]
pub extern "C" fn libmain_return_code_for_errors() -> c_int {
    RETURN_CODE_FOR_ERRORS.load(Ordering::SeqCst)
}

#[unsafe(no_mangle)]
pub extern "C" fn libmain_set_return_code_for_errors(code: c_int) {
    RETURN_CODE_FOR_ERRORS.store(code, Ordering::SeqCst);
}

// Loads the local time zone database. Same effect as the C tzset().
#[unsafe(no_mangle)]
pub extern "C" fn libmain_set_time_zone() {
    #[cfg(unix)]
    unsafe extern "C" {
        fn tzset();
    }
    #[cfg(windows)]
    unsafe extern "C" {
        #[link_name = "_tzset"]
        fn tzset();
    }
    // SAFETY: tzset() takes no arguments and only reads the TZ environment variable.
    unsafe { tzset() };
}

// Raises the soft open file limit to `limit`, capped at the hard limit. Returns LIBMAIN_RLIMIT_OK on success. On failure
// returns the step that failed and stores its errno in `out_errno`, which may be null. Only Unix has RLIMIT_NOFILE, so
// other platforms report success without doing anything.
/// # Safety
///
/// `out_errno` must be null or point to a writable `c_int`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libmain_raise_open_file_limit(limit: u64, out_errno: *mut c_int) -> c_int {
    #[cfg(unix)]
    {
        let mut rlim = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: rlim is a valid, writable rlimit struct.
        if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut rlim) } != 0 {
            unsafe { write_errno(out_errno) };
            return LIBMAIN_RLIMIT_GETRLIMIT_FAILED;
        }

        rlim.rlim_cur = (limit as libc::rlim_t).min(rlim.rlim_max);
        // SAFETY: rlim is a valid rlimit struct with a soft limit no higher than the hard limit.
        if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const rlim) } != 0 {
            unsafe { write_errno(out_errno) };
            return LIBMAIN_RLIMIT_SETRLIMIT_FAILED;
        }

        LIBMAIN_RLIMIT_OK
    }
    #[cfg(not(unix))]
    {
        let _ = (limit, out_errno);
        LIBMAIN_RLIMIT_OK
    }
}

#[cfg(unix)]
unsafe fn write_errno(out_errno: *mut c_int) {
    if !out_errno.is_null() {
        // SAFETY: the caller guarantees out_errno is null or writable.
        unsafe { *out_errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_code_for_errors_defaults_to_one_and_round_trips() {
        assert_eq!(libmain_return_code_for_errors(), 1);
        libmain_set_return_code_for_errors(7);
        assert_eq!(libmain_return_code_for_errors(), 7);
        libmain_set_return_code_for_errors(1);
    }

    #[cfg(unix)]
    #[test]
    fn raising_open_file_limit_to_current_soft_limit_is_a_no_op() {
        // Re-applying the current soft limit leaves the process unchanged, unlike a lower value, which would
        // permanently cap the test process's descriptors.
        let mut current = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut current) }, 0);

        let mut errno: c_int = 0;
        let result = unsafe { libmain_raise_open_file_limit(current.rlim_cur, &raw mut errno) };
        assert_eq!(result, LIBMAIN_RLIMIT_OK);
    }
}

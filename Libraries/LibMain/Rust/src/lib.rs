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

// The process entry point. Every executable that links LibMain gets this main() and calls ladybird_main_entry(), which
// the executable's ladybird_main() bridge defines in C++ (see LibMain/Entry.h). Not built for tests, where the test
// harness supplies main().
#[cfg(not(test))]
unsafe extern "C" {
    fn ladybird_main_entry(
        argc: c_int,
        argv: *mut *mut std::ffi::c_char,
        rlimit_step: c_int,
        rlimit_errno: c_int,
    ) -> c_int;
}

/// # Safety
///
/// The C runtime calls this with the process arguments, so `argv` must point to `argc` valid strings followed by a
/// null pointer.
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: c_int, argv: *mut *mut std::ffi::c_char) -> c_int {
    libmain_set_time_zone();

    // Raise the open file limit well above the platform default. Each decoded image is backed by its own shared-memory
    // file descriptor, so a document with thousands of images (or many open tabs) otherwise exhausts the descriptor
    // table. The result is handed to the C++ bridge, which reports a failure as a warning.
    let mut errno: c_int = 0;
    // SAFETY: errno is a valid, writable c_int.
    let step = unsafe { libmain_raise_open_file_limit(65536, &raw mut errno) };

    // SAFETY: the C++ bridge is linked into every executable that links LibMain, and it takes the arguments unchanged.
    unsafe { ladybird_main_entry(argc, argv, step, errno) }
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

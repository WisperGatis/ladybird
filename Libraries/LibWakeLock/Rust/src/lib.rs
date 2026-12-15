/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Display sleep inhibition behind Libraries/LibWakeLock/DisplaySleepInhibitor.h. On macOS the inhibitor holds an IOKit
// power assertion. Elsewhere it does nothing, so the C++ wrapper can always be used.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod display_sleep_inhibitor;

pub use display_sleep_inhibitor::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn rejects_a_reason_with_a_null_pointer() {
        let inhibitor = unsafe { ladybird_display_sleep_inhibitor_create(ptr::null(), 4) };
        assert!(inhibitor.is_null());
    }

    #[test]
    fn destroying_null_does_nothing() {
        unsafe { ladybird_display_sleep_inhibitor_destroy(ptr::null_mut()) };
    }

    #[test]
    fn create_and_destroy_round_trip() {
        let reason = b"Ladybird test";
        let inhibitor = unsafe { ladybird_display_sleep_inhibitor_create(reason.as_ptr(), reason.len()) };
        // Creating an assertion can fail on a machine without a display session, so only the non-macOS result is
        // fixed: there, the inhibitor always exists.
        #[cfg(not(target_os = "macos"))]
        assert!(!inhibitor.is_null());
        unsafe { ladybird_display_sleep_inhibitor_destroy(inhibitor) };
    }
}

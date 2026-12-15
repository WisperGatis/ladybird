/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use std::ffi::c_void;
use std::ptr;
use std::slice;

/// cbindgen:ignore
#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::c_void;
    use std::ptr;

    type CFAllocatorRef = *const c_void;
    type CFStringRef = *const c_void;
    type IOPMAssertionID = u32;
    type IOReturn = i32;

    const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const IO_RETURN_SUCCESS: IOReturn = 0;
    const IOPM_ASSERTION_LEVEL_ON: u32 = 255;

    #[link(name = "CoreFoundation", kind = "framework")]
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithBytes(
            allocator: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external_representation: u8,
        ) -> CFStringRef;
        fn CFRelease(cf: *const c_void);
        fn IOPMAssertionCreateWithName(
            assertion_type: CFStringRef,
            level: u32,
            name: CFStringRef,
            assertion_id: *mut IOPMAssertionID,
        ) -> IOReturn;
        fn IOPMAssertionRelease(assertion_id: IOPMAssertionID) -> IOReturn;
    }

    // Holds the power assertion until it is dropped.
    pub struct DisplaySleepInhibitor {
        assertion_id: IOPMAssertionID,
    }

    impl Drop for DisplaySleepInhibitor {
        fn drop(&mut self) {
            unsafe { IOPMAssertionRelease(self.assertion_id) };
        }
    }

    // Creates a CFString from UTF-8 bytes. The caller owns the result and must CFRelease it.
    unsafe fn create_cf_string(bytes: &[u8]) -> Option<CFStringRef> {
        let length = isize::try_from(bytes.len()).ok()?;
        let string =
            unsafe { CFStringCreateWithBytes(ptr::null(), bytes.as_ptr(), length, CF_STRING_ENCODING_UTF8, 0) };
        (!string.is_null()).then_some(string)
    }

    pub fn inhibit(reason: &[u8]) -> Option<DisplaySleepInhibitor> {
        // kIOPMAssertPreventUserIdleDisplaySleep is defined as CFSTR("PreventUserIdleDisplaySleep").
        let assertion_type_bytes = b"PreventUserIdleDisplaySleep";

        unsafe {
            let reason_string = create_cf_string(reason)?;
            let assertion_type = create_cf_string(assertion_type_bytes);
            let Some(assertion_type) = assertion_type else {
                CFRelease(reason_string);
                return None;
            };

            let mut assertion_id: IOPMAssertionID = 0;
            let result = IOPMAssertionCreateWithName(
                assertion_type,
                IOPM_ASSERTION_LEVEL_ON,
                reason_string,
                &raw mut assertion_id,
            );
            CFRelease(reason_string);
            CFRelease(assertion_type);

            (result == IO_RETURN_SUCCESS).then_some(DisplaySleepInhibitor { assertion_id })
        }
    }
}

/// cbindgen:ignore
#[cfg(not(target_os = "macos"))]
mod platform {
    // Nothing to inhibit here, so the inhibitor is an empty marker.
    pub struct DisplaySleepInhibitor;

    // The macOS version can fail, so this one keeps the same signature.
    #[allow(clippy::unnecessary_wraps)]
    pub fn inhibit(_reason: &[u8]) -> Option<DisplaySleepInhibitor> {
        Some(DisplaySleepInhibitor)
    }
}

/// Inhibits display sleep until the returned handle is destroyed.
///
/// Returns null if the inhibitor cannot be created.
///
/// # Safety
/// `reason` must point to `length` readable bytes of UTF-8 text. `length` may be zero, in which case `reason` is not
/// read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_display_sleep_inhibitor_create(reason: *const u8, length: usize) -> *mut c_void {
    let bytes: &[u8] = if length == 0 {
        &[]
    } else if reason.is_null() {
        return ptr::null_mut();
    } else {
        unsafe { slice::from_raw_parts(reason, length) }
    };

    match platform::inhibit(bytes) {
        Some(inhibitor) => Box::into_raw(Box::new(inhibitor)).cast(),
        None => ptr::null_mut(),
    }
}

/// Lets display sleep proceed again and frees the handle.
///
/// # Safety
/// `inhibitor` must be null or a handle returned by ladybird_display_sleep_inhibitor_create that has not been destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_display_sleep_inhibitor_destroy(inhibitor: *mut c_void) {
    if inhibitor.is_null() {
        return;
    }
    unsafe { drop(Box::from_raw(inhibitor.cast::<platform::DisplaySleepInhibitor>())) };
}

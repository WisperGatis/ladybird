/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Sandbox profile construction behind Libraries/LibSandbox/Sandbox.cpp. The C++ code keeps the calls that touch the
// operating system (stat, realpath, sandbox_init_with_parameters). Everything that only builds text lives here.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod lexical;
mod seatbelt;
mod seatbelt_templates;

use seatbelt::{Access, PathRule, Profile};
use std::ptr;
use std::slice;

// A string view, as a pointer and a length. The bytes are not NUL terminated, and may be null when the length is 0.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SandboxStr {
    pub ptr: *const u8,
    pub len: usize,
}

// A buffer that Rust allocated and hands to C++. Release it with sandbox_bytes_free.
#[repr(C)]
pub struct SandboxBytes {
    pub ptr: *mut u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SandboxSeatbeltPath {
    pub path: SandboxStr,
    // Values match Sandbox::SeatbeltPath::Access: 0 is ReadOnly, 1 is ReadAndExecute, 2 is ReadWrite.
    pub access: u8,
    pub is_directory: bool,
}

#[repr(C)]
pub struct SandboxSeatbeltProfile {
    pub paths: *const SandboxSeatbeltPath,
    pub paths_len: usize,
    pub network_allowed: bool,
    pub executable_paths: *const SandboxStr,
    pub executable_paths_len: usize,
    pub iokit_user_client_classes: *const SandboxStr,
    pub iokit_user_client_classes_len: usize,
    pub mach_server_name: SandboxStr,
    pub system_services: u8,
}

/// # Safety
/// `string.ptr` must point to `string.len` readable bytes, or be null when `string.len` is 0.
unsafe fn bytes_from_raw<'a>(string: SandboxStr) -> &'a [u8] {
    if string.len == 0 {
        return &[];
    }
    unsafe { slice::from_raw_parts(string.ptr, string.len) }
}

/// # Safety
/// `items` must point to `len` readable elements, or be null when `len` is 0.
unsafe fn slice_from_raw<'a, T>(items: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        return &[];
    }
    unsafe { slice::from_raw_parts(items, len) }
}

fn into_sandbox_bytes(bytes: Vec<u8>) -> SandboxBytes {
    let boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let ptr = Box::into_raw(boxed).cast::<u8>();
    SandboxBytes { ptr, len }
}

/// # Safety
/// `profile` must point to a valid SandboxSeatbeltProfile whose pointers are valid for their lengths. `out` must be valid for
/// writes. Release the result with sandbox_bytes_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sandbox_build_seatbelt_profile(
    profile: *const SandboxSeatbeltProfile,
    out: *mut SandboxBytes,
) {
    let profile = unsafe { &*profile };

    let raw_paths = unsafe { slice_from_raw(profile.paths, profile.paths_len) };
    let paths: Vec<PathRule> = raw_paths
        .iter()
        .map(|path| PathRule {
            path: unsafe { bytes_from_raw(path.path) },
            access: match path.access {
                1 => Access::ReadAndExecute,
                2 => Access::ReadWrite,
                _ => Access::ReadOnly,
            },
            is_directory: path.is_directory,
        })
        .collect();

    let raw_executables = unsafe { slice_from_raw(profile.executable_paths, profile.executable_paths_len) };
    let executable_paths: Vec<&[u8]> = raw_executables
        .iter()
        .map(|path| unsafe { bytes_from_raw(*path) })
        .collect();

    let raw_classes =
        unsafe { slice_from_raw(profile.iokit_user_client_classes, profile.iokit_user_client_classes_len) };
    let iokit_user_client_classes: Vec<&[u8]> = raw_classes
        .iter()
        .map(|class| unsafe { bytes_from_raw(*class) })
        .collect();

    let seatbelt_profile = Profile {
        paths: &paths,
        network_allowed: profile.network_allowed,
        executable_paths: &executable_paths,
        iokit_user_client_classes: &iokit_user_client_classes,
        mach_server_name: unsafe { bytes_from_raw(profile.mach_server_name) },
        system_services: profile.system_services,
    };

    let text = seatbelt::build_profile(&seatbelt_profile);
    unsafe { ptr::write(out, into_sandbox_bytes(text)) };
}

/// # Safety
/// `executable_path` must be a valid string view, and `out` must be valid for writes. Returns false and leaves `out`
/// alone when the executable is not inside an application bundle. Release a result with sandbox_bytes_free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sandbox_application_bundle_for_executable(
    executable_path: SandboxStr,
    out: *mut SandboxBytes,
) -> bool {
    let path = unsafe { bytes_from_raw(executable_path) };
    match seatbelt::application_bundle_for_executable(path) {
        Some(bundle) => {
            unsafe { ptr::write(out, into_sandbox_bytes(bundle)) };
            true
        }
        None => false,
    }
}

/// # Safety
/// `bytes` must come from sandbox_build_seatbelt_profile or sandbox_application_bundle_for_executable, and must not have
/// been freed already.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sandbox_bytes_free(bytes: SandboxBytes) {
    let slice = ptr::slice_from_raw_parts_mut(bytes.ptr, bytes.len);
    drop(unsafe { Box::from_raw(slice) });
}

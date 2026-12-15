/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Line diff behind Libraries/LibDiff. The C++ headers keep the Diff:: types and call the functions below: one to
// compute hunks, handle accessors to copy them into Diff::Hunk values, and two formatters for the unified output.
// Every string crossing the boundary is a byte range that the caller owns.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod generator;
mod unified;

use generator::{Hunk, HunkLocation, Operation, Range};
use std::ptr;
use std::slice;

/// Owns the hunks computed by `ladybird_diff_generate`. Release it with `ladybird_diff_hunks_destroy`.
pub struct LadybirdDiffHunks {
    hunks: Vec<Hunk>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LadybirdDiffLocation {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
}

// A line as the C++ side sees it: the operation symbol ('+', '-' or ' ') and its bytes.
// The data pointer stays valid until the owning hunks are destroyed, or until the input buffer is freed.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LadybirdDiffLineView {
    pub operation: u8,
    pub data: *const u8,
    pub len: usize,
}

// Bytes owned by Rust. Release them with ladybird_diff_buffer_free. A null data pointer means failure.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LadybirdDiffBuffer {
    pub data: *mut u8,
    pub len: usize,
}

// Views the bytes passed across the boundary. An empty range may have a null pointer.
unsafe fn bytes_from_raw<'a>(data: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        return Some(&[]);
    }
    if data.is_null() {
        return None;
    }
    Some(unsafe { slice::from_raw_parts(data, len) })
}

fn buffer_from_bytes(bytes: Vec<u8>) -> LadybirdDiffBuffer {
    let boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let data = Box::into_raw(boxed).cast::<u8>();
    LadybirdDiffBuffer { data, len }
}

fn location_to_ffi(location: HunkLocation) -> LadybirdDiffLocation {
    LadybirdDiffLocation {
        old_start: location.old_range.start_line,
        old_count: location.old_range.number_of_lines,
        new_start: location.new_range.start_line,
        new_count: location.new_range.number_of_lines,
    }
}

/// Computes the hunks that turn the old text into the new text, with `context` unchanged lines around each change.
/// Returns null when memory for the result cannot be allocated.
///
/// # Safety
/// Each text must point to `len` readable bytes, or `len` must be zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_generate(
    old_data: *const u8,
    old_len: usize,
    new_data: *const u8,
    new_len: usize,
    context: usize,
) -> *mut LadybirdDiffHunks {
    let old_text = unsafe { bytes_from_raw(old_data, old_len) };
    let new_text = unsafe { bytes_from_raw(new_data, new_len) };
    let (Some(old_text), Some(new_text)) = (old_text, new_text) else {
        return ptr::null_mut();
    };

    match generator::from_text(old_text, new_text, context) {
        Ok(hunks) => Box::into_raw(Box::new(LadybirdDiffHunks { hunks })),
        Err(_) => ptr::null_mut(),
    }
}

/// # Safety
/// `hunks` must be null or a pointer returned by `ladybird_diff_generate` that has not been destroyed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_hunks_destroy(hunks: *mut LadybirdDiffHunks) {
    if !hunks.is_null() {
        drop(unsafe { Box::from_raw(hunks) });
    }
}

/// # Safety
/// `hunks` must point to a live object returned by `ladybird_diff_generate`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_hunks_count(hunks: *const LadybirdDiffHunks) -> usize {
    unsafe { (&*hunks).hunks.len() }
}

/// Returns the location of hunk `index`, or all zeros when `index` is out of range.
///
/// # Safety
/// `hunks` must point to a live object returned by `ladybird_diff_generate`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_hunks_location(
    hunks: *const LadybirdDiffHunks,
    index: usize,
) -> LadybirdDiffLocation {
    unsafe { (&*hunks).hunks.get(index) }
        .map(|hunk| location_to_ffi(hunk.location))
        .unwrap_or_default()
}

/// Returns the number of lines in hunk `index`, or zero when `index` is out of range.
///
/// # Safety
/// `hunks` must point to a live object returned by `ladybird_diff_generate`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_hunks_line_count(hunks: *const LadybirdDiffHunks, index: usize) -> usize {
    unsafe { (&*hunks).hunks.get(index) }.map_or(0, |hunk| hunk.lines.len())
}

/// Returns line `line` of hunk `hunk`. The data stays valid until the hunks are destroyed. Out-of-range indices give an
/// empty view with operation ' '.
///
/// # Safety
/// `hunks` must point to a live object returned by `ladybird_diff_generate`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_hunks_line(
    hunks: *const LadybirdDiffHunks,
    hunk: usize,
    line: usize,
) -> LadybirdDiffLineView {
    let found = unsafe { (&*hunks).hunks.get(hunk) }.and_then(|hunk| hunk.lines.get(line));
    match found {
        Some(line) => LadybirdDiffLineView {
            operation: line.operation as u8,
            data: line.content.as_ptr(),
            len: line.content.len(),
        },
        None => LadybirdDiffLineView {
            operation: Operation::Context as u8,
            data: ptr::null(),
            len: 0,
        },
    }
}

/// Formats the "--- old" and "+++ new" header lines of a unified diff.
///
/// # Safety
/// Each path must point to `len` readable bytes, or `len` must be zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_format_header(
    old_path: *const u8,
    old_len: usize,
    new_path: *const u8,
    new_len: usize,
) -> LadybirdDiffBuffer {
    let old_path = unsafe { bytes_from_raw(old_path, old_len) };
    let new_path = unsafe { bytes_from_raw(new_path, new_len) };
    let (Some(old_path), Some(new_path)) = (old_path, new_path) else {
        return LadybirdDiffBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
    };
    buffer_from_bytes(unified::format_header(old_path, new_path))
}

/// Formats one hunk of a unified diff. Returns a null buffer if a line has an unknown operation symbol.
///
/// # Safety
/// `lines` must point to `line_count` readable views, and each view's data must be readable for its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_format_hunk(
    location: LadybirdDiffLocation,
    lines: *const LadybirdDiffLineView,
    line_count: usize,
    color: bool,
) -> LadybirdDiffBuffer {
    let null_buffer = LadybirdDiffBuffer {
        data: ptr::null_mut(),
        len: 0,
    };
    let views: &[LadybirdDiffLineView] = match (line_count, lines.is_null()) {
        (0, _) => &[],
        (_, true) => return null_buffer,
        (_, false) => unsafe { slice::from_raw_parts(lines, line_count) },
    };

    let mut converted = Vec::with_capacity(views.len());
    for view in views {
        let Some(operation) = Operation::from_symbol(view.operation) else {
            return null_buffer;
        };
        let Some(content) = (unsafe { bytes_from_raw(view.data, view.len) }) else {
            return null_buffer;
        };
        converted.push((operation, content));
    }

    let location = HunkLocation {
        old_range: Range {
            start_line: location.old_start,
            number_of_lines: location.old_count,
        },
        new_range: Range {
            start_line: location.new_start,
            number_of_lines: location.new_count,
        },
    };
    buffer_from_bytes(unified::format_hunk(location, &converted, color))
}

/// # Safety
/// `buffer` must come from one of the ladybird_diff_format_* functions and must not have been freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_diff_buffer_free(buffer: LadybirdDiffBuffer) {
    if buffer.data.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(ptr::slice_from_raw_parts_mut(buffer.data, buffer.len)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_and_read_back_through_the_handles() {
        let old = b"a\nb\nc\n";
        let new = b"a\nX\nc\n";
        unsafe {
            let hunks = ladybird_diff_generate(old.as_ptr(), old.len(), new.as_ptr(), new.len(), 0);
            assert!(!hunks.is_null());
            assert_eq!(ladybird_diff_hunks_count(hunks), 1);
            let location = ladybird_diff_hunks_location(hunks, 0);
            assert_eq!((location.old_start, location.old_count), (2, 1));
            assert_eq!((location.new_start, location.new_count), (2, 1));
            assert_eq!(ladybird_diff_hunks_line_count(hunks, 0), 2);
            let removal = ladybird_diff_hunks_line(hunks, 0, 0);
            assert_eq!(removal.operation, b'-');
            assert_eq!(slice::from_raw_parts(removal.data, removal.len), b"b");
            ladybird_diff_hunks_destroy(hunks);
        }
    }

    #[test]
    fn formatting_round_trips_through_buffers() {
        unsafe {
            let header = ladybird_diff_format_header(b"x".as_ptr(), 1, b"y".as_ptr(), 1);
            assert_eq!(slice::from_raw_parts(header.data, header.len), b"--- x\n+++ y\n");
            ladybird_diff_buffer_free(header);

            let content = b"gone";
            let view = LadybirdDiffLineView {
                operation: b'-',
                data: content.as_ptr(),
                len: content.len(),
            };
            let location = LadybirdDiffLocation {
                old_start: 3,
                old_count: 1,
                new_start: 3,
                new_count: 0,
            };
            let views = [view];
            let hunk = ladybird_diff_format_hunk(location, views.as_ptr(), 1, false);
            assert_eq!(slice::from_raw_parts(hunk.data, hunk.len), b"@@ -3 +3,0 @@\n-gone\n");
            ladybird_diff_buffer_free(hunk);

            let bad = LadybirdDiffLineView {
                operation: b'?',
                data: content.as_ptr(),
                len: content.len(),
            };
            let bad_views = [bad];
            let rejected = ladybird_diff_format_hunk(location, bad_views.as_ptr(), 1, false);
            assert!(rejected.data.is_null());
        }
    }
}

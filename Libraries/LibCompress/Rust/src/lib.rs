/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// DEFLATE, zlib and gzip streaming behind Libraries/LibCompress/GenericZlib.cpp. The C++ classes keep their input and
// output buffering and their Stream interface. This crate only runs the codec for one call at a time and reports how
// much input it consumed and how much output it wrote, so the C++ side can keep its own cursors.
//
// The flate2 crate uses the zlib-rs backend, a port of zlib, so the compressed bytes match what the C zlib library
// produced before this crate existed.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use flate2::Compression;
use flate2::Decompress;
use flate2::FlushCompress;
use flate2::FlushDecompress;
use flate2::Status;
use std::slice;

// Matches the wrapper format names in GenericZlib.cpp.
pub const LC_FORMAT_RAW: u8 = 0;
pub const LC_FORMAT_ZLIB: u8 = 1;
pub const LC_FORMAT_GZIP: u8 = 2;

// Status codes returned by the call functions. Negative values are errors.
pub const LC_STATUS_OK: i32 = 0;
pub const LC_STATUS_STREAM_END: i32 = 1;
// No progress was possible. The C++ side treats this as a normal result, as zlib's Z_BUF_ERROR.
pub const LC_STATUS_BUF_ERROR: i32 = 2;
pub const LC_STATUS_DATA_ERROR: i32 = -1;
pub const LC_STATUS_NEEDS_DICTIONARY: i32 = -2;
pub const LC_STATUS_STREAM_ERROR: i32 = -3;

// Compression levels, matching the C++ GenericZlibCompressionLevel enum order.
pub const LC_LEVEL_FASTEST: u8 = 0;
pub const LC_LEVEL_DEFAULT: u8 = 1;
pub const LC_LEVEL_BEST: u8 = 2;

pub struct LibCompressInflater {
    decompress: Decompress,
    format: u8,
}

pub struct LibCompressDeflater {
    compress: flate2::Compress,
}

fn input_slice<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: The caller promises that `ptr` is valid for `len` bytes.
        unsafe { slice::from_raw_parts(ptr, len) }
    }
}

fn output_slice<'a>(ptr: *mut u8, len: usize) -> &'a mut [u8] {
    if len == 0 {
        &mut []
    } else {
        // SAFETY: The caller promises that `ptr` is valid for writes of `len` bytes.
        unsafe { slice::from_raw_parts_mut(ptr, len) }
    }
}

fn new_decompress(format: u8) -> Decompress {
    match format {
        LC_FORMAT_ZLIB => Decompress::new(true),
        LC_FORMAT_GZIP => Decompress::new_gzip(15),
        _ => Decompress::new(false),
    }
}

fn compression_for_level(level: u8) -> Compression {
    match level {
        LC_LEVEL_FASTEST => Compression::fast(),
        LC_LEVEL_BEST => Compression::best(),
        _ => Compression::default(),
    }
}

/// Creates an inflater for the given format. Returns null only if the allocation fails.
#[unsafe(no_mangle)]
pub extern "C" fn libcompress_inflate_new(format: u8) -> *mut LibCompressInflater {
    Box::into_raw(Box::new(LibCompressInflater {
        decompress: new_decompress(format),
        format,
    }))
}

/// Runs one inflate step. Reads at most `input_len` bytes from `input` and writes at most `output_len` bytes to
/// `output`. `consumed` and `produced` receive the counts actually used.
///
/// # Safety
/// `inflater` must come from `libcompress_inflate_new` and not be freed. `input` must be valid for `input_len` reads,
/// and `output` for `output_len` writes. `consumed` and `produced` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libcompress_inflate(
    inflater: *mut LibCompressInflater,
    input: *const u8,
    input_len: usize,
    output: *mut u8,
    output_len: usize,
    consumed: *mut usize,
    produced: *mut usize,
) -> i32 {
    // SAFETY: The caller passes a live inflater from libcompress_inflate_new.
    let inflater = unsafe { &mut *inflater };
    let input = input_slice(input, input_len);
    let output = output_slice(output, output_len);

    let before_in = inflater.decompress.total_in();
    let before_out = inflater.decompress.total_out();
    let result = inflater.decompress.decompress(input, output, FlushDecompress::None);
    let used_in = (inflater.decompress.total_in() - before_in) as usize;
    let used_out = (inflater.decompress.total_out() - before_out) as usize;

    // SAFETY: The caller promises both pointers are valid.
    unsafe {
        *consumed = used_in;
        *produced = used_out;
    }

    match result {
        Ok(Status::Ok) => LC_STATUS_OK,
        Ok(Status::StreamEnd) => LC_STATUS_STREAM_END,
        Ok(Status::BufError) => LC_STATUS_BUF_ERROR,
        Err(error) if error.needs_dictionary().is_some() => LC_STATUS_NEEDS_DICTIONARY,
        Err(_) => LC_STATUS_DATA_ERROR,
    }
}

/// Starts a new member of the stream, as inflateReset does after a Z_STREAM_END.
///
/// # Safety
/// `inflater` must come from `libcompress_inflate_new` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libcompress_inflate_reset(inflater: *mut LibCompressInflater) {
    // SAFETY: The caller passes a live inflater from libcompress_inflate_new.
    let inflater = unsafe { &mut *inflater };
    inflater.decompress = new_decompress(inflater.format);
}

/// Frees an inflater. Passing null does nothing.
///
/// # Safety
/// `inflater` must be null or come from `libcompress_inflate_new`, and must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libcompress_inflate_free(inflater: *mut LibCompressInflater) {
    if !inflater.is_null() {
        // SAFETY: The pointer came from Box::into_raw in libcompress_inflate_new.
        drop(unsafe { Box::from_raw(inflater) });
    }
}

/// Creates a deflater for the given format and level (LC_LEVEL_*). Returns null only if the allocation fails.
#[unsafe(no_mangle)]
pub extern "C" fn libcompress_deflate_new(format: u8, level: u8) -> *mut LibCompressDeflater {
    let compression = compression_for_level(level);
    let compress = match format {
        LC_FORMAT_ZLIB => flate2::Compress::new(compression, true),
        LC_FORMAT_GZIP => flate2::Compress::new_gzip(compression, 15),
        _ => flate2::Compress::new(compression, false),
    };
    Box::into_raw(Box::new(LibCompressDeflater { compress }))
}

/// Runs one deflate step. With `finish` false this is a Z_NO_FLUSH step, and with `finish` true it is Z_FINISH.
///
/// # Safety
/// `deflater` must come from `libcompress_deflate_new` and not be freed. `input` must be valid for `input_len` reads,
/// and `output` for `output_len` writes. `consumed` and `produced` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libcompress_deflate(
    deflater: *mut LibCompressDeflater,
    input: *const u8,
    input_len: usize,
    output: *mut u8,
    output_len: usize,
    finish: bool,
    consumed: *mut usize,
    produced: *mut usize,
) -> i32 {
    // SAFETY: The caller passes a live deflater from libcompress_deflate_new.
    let deflater = unsafe { &mut *deflater };
    let input = input_slice(input, input_len);
    let output = output_slice(output, output_len);

    let before_in = deflater.compress.total_in();
    let before_out = deflater.compress.total_out();
    let flush = if finish {
        FlushCompress::Finish
    } else {
        FlushCompress::None
    };
    let result = deflater.compress.compress(input, output, flush);
    let used_in = (deflater.compress.total_in() - before_in) as usize;
    let used_out = (deflater.compress.total_out() - before_out) as usize;

    // SAFETY: The caller promises both pointers are valid.
    unsafe {
        *consumed = used_in;
        *produced = used_out;
    }

    match result {
        Ok(Status::Ok) => LC_STATUS_OK,
        Ok(Status::StreamEnd) => LC_STATUS_STREAM_END,
        Ok(Status::BufError) => LC_STATUS_BUF_ERROR,
        Err(_) => LC_STATUS_STREAM_ERROR,
    }
}

/// Frees a deflater. Passing null does nothing.
///
/// # Safety
/// `deflater` must be null or come from `libcompress_deflate_new`, and must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libcompress_deflate_free(deflater: *mut LibCompressDeflater) {
    if !deflater.is_null() {
        // SAFETY: The pointer came from Box::into_raw in libcompress_deflate_new.
        drop(unsafe { Box::from_raw(deflater) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    // "This is a simple text file :)" as a zlib stream, the same bytes TestZlib.cpp uses.
    const ZLIB_SAMPLE: [u8; 40] = [
        0x78, 0x01, 0x01, 0x1D, 0x00, 0xE2, 0xFF, 0x54, 0x68, 0x69, 0x73, 0x20, 0x69, 0x73, 0x20, 0x61, 0x20, 0x73,
        0x69, 0x6D, 0x70, 0x6C, 0x65, 0x20, 0x74, 0x65, 0x78, 0x74, 0x20, 0x66, 0x69, 0x6C, 0x65, 0x20, 0x3A, 0x29,
        0x99, 0x5E, 0x09, 0xE8,
    ];

    // Runs the inflater over the whole input in one call, with an output buffer big enough for the result.
    fn inflate_all(format: u8, input: &[u8]) -> (i32, Vec<u8>) {
        let inflater = libcompress_inflate_new(format);
        let mut output = vec![0u8; 1 << 20];
        let mut consumed = 0usize;
        let mut produced = 0usize;
        // SAFETY: All pointers are valid for the given lengths and the inflater is live.
        let status = unsafe {
            libcompress_inflate(
                inflater,
                input.as_ptr(),
                input.len(),
                output.as_mut_ptr(),
                output.len(),
                &raw mut consumed,
                &raw mut produced,
            )
        };
        // SAFETY: The inflater came from libcompress_inflate_new.
        unsafe { libcompress_inflate_free(inflater) };
        output.truncate(produced);
        (status, output)
    }

    // Compresses in one Z_FINISH call with a large output buffer.
    fn deflate_all(format: u8, level: u8, input: &[u8]) -> Vec<u8> {
        let deflater = libcompress_deflate_new(format, level);
        let mut output = vec![0u8; input.len() * 2 + 1024];
        let mut consumed = 0usize;
        let mut produced = 0usize;
        // SAFETY: All pointers are valid for the given lengths and the deflater is live.
        let status = unsafe {
            libcompress_deflate(
                deflater,
                input.as_ptr(),
                input.len(),
                output.as_mut_ptr(),
                output.len(),
                true,
                &raw mut consumed,
                &raw mut produced,
            )
        };
        // SAFETY: The deflater came from libcompress_deflate_new.
        unsafe { libcompress_deflate_free(deflater) };
        assert_eq!(status, LC_STATUS_STREAM_END);
        assert_eq!(consumed, input.len());
        output.truncate(produced);
        output
    }

    #[test]
    fn inflates_zlib_sample() {
        let (status, output) = inflate_all(LC_FORMAT_ZLIB, &ZLIB_SAMPLE);
        assert_eq!(status, LC_STATUS_STREAM_END);
        assert_eq!(output, b"This is a simple text file :)");
    }

    #[test]
    fn reports_data_error_on_garbage() {
        let (status, _) = inflate_all(LC_FORMAT_ZLIB, &[0x00, 0x01, 0x02, 0x03]);
        assert_eq!(status, LC_STATUS_DATA_ERROR);
    }

    #[test]
    fn deflate_matches_zlib_bytes() {
        // Expected bytes were produced by Python's zlib module (zlib.compress(b"hello hello hello", 6)).
        let expected = [
            0x78, 0x9C, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x57, 0xC8, 0x40, 0x90, 0x00, 0x3A, 0x2E, 0x06, 0x7D,
        ];
        let compressed = deflate_all(LC_FORMAT_ZLIB, LC_LEVEL_DEFAULT, b"hello hello hello");
        assert_eq!(compressed, expected);
    }

    #[test]
    fn round_trips_every_format() {
        let input: Vec<u8> = (0..20_000u32).map(|i| ((i * 7) % 251) as u8).collect();
        for format in [LC_FORMAT_RAW, LC_FORMAT_ZLIB, LC_FORMAT_GZIP] {
            for level in [LC_LEVEL_FASTEST, LC_LEVEL_DEFAULT, LC_LEVEL_BEST] {
                let compressed = deflate_all(format, level, &input);
                let (status, output) = inflate_all(format, &compressed);
                assert_eq!(status, LC_STATUS_STREAM_END);
                assert_eq!(output, input);
            }
        }
    }

    #[test]
    fn gzip_header_is_recognized() {
        let compressed = deflate_all(LC_FORMAT_GZIP, LC_LEVEL_DEFAULT, b"abc");
        assert_eq!(&compressed[..2], &[0x1F, 0x8B]);
        let (status, output) = inflate_all(LC_FORMAT_GZIP, &compressed);
        assert_eq!(status, LC_STATUS_STREAM_END);
        assert_eq!(output, b"abc");
    }

    #[test]
    fn null_free_is_a_no_op() {
        // SAFETY: Null is explicitly accepted by both free functions.
        unsafe {
            libcompress_inflate_free(ptr::null_mut());
            libcompress_deflate_free(ptr::null_mut());
        }
    }
}

/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use crate::rust_panic::abort_on_panic;
use encoding_rs::CoderResult;
use encoding_rs::DecoderResult;
use encoding_rs::EncoderResult;
use encoding_rs::Encoding;
use std::ffi::c_void;

type FfiBytesFn = unsafe extern "C" fn(ctx: *mut c_void, data: *const u8, len: usize);
type FfiUtf16Fn = unsafe extern "C" fn(ctx: *mut c_void, data: *const u16, len: usize);
type FfiCodePointFn = unsafe extern "C" fn(ctx: *mut c_void, code_point: u32);

// Decoder ids are indices into DECODER_LABELS. The C++ shim creates one object per id, so keep both in sync.
const LATIN1_DECODER_ID: usize = 0;
const UTF8_DECODER_ID: usize = 1;
const UTF16BE_DECODER_ID: usize = 2;
const UTF16LE_DECODER_ID: usize = 3;

// Id 0 is ISO-8859-1, which is a plain byte to code point mapping. It must not use the WHATWG label, which is windows-1252.
const DECODER_LABELS: &[&str] = &[
    "ISO-8859-1",
    "UTF-8",
    "UTF-16BE",
    "UTF-16LE",
    "Big5",
    "EUC-JP",
    "EUC-KR",
    "gb18030",
    "IBM866",
    "ISO-2022-JP",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-10",
    "ISO-8859-13",
    "ISO-8859-14",
    "ISO-8859-15",
    "ISO-8859-16",
    "KOI8-R",
    "KOI8-U",
    "macintosh",
    "replacement",
    "Shift_JIS",
    "windows-874",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "x-mac-cyrillic",
    "x-user-defined",
];

// Exact names accepted by decoder_for_exact_name, compared ASCII case-insensitively, mapped to an index in DECODER_LABELS.
const DECODER_ALIASES: &[(&str, usize)] = &[
    ("iso-8859-1", 0),
    ("utf-8", 1),
    ("utf-16be", 2),
    ("utf-16le", 3),
    ("big5", 4),
    ("euc-jp", 5),
    ("euc-kr", 6),
    ("gbk", 7),
    ("gb18030", 7),
    ("ibm866", 8),
    ("iso-2022-jp", 9),
    ("iso-8859-2", 10),
    ("iso-8859-3", 11),
    ("iso-8859-4", 12),
    ("iso-8859-5", 13),
    ("iso-8859-6", 14),
    ("iso-8859-7", 15),
    ("iso-8859-8", 16),
    ("iso-8859-8-i", 16),
    ("iso-8859-10", 17),
    ("iso-8859-13", 18),
    ("iso-8859-14", 19),
    ("iso-8859-15", 20),
    ("iso-8859-16", 21),
    ("koi8-r", 22),
    ("koi8-u", 23),
    ("macintosh", 24),
    ("replacement", 25),
    ("shift_jis", 26),
    ("windows-874", 27),
    ("windows-1250", 28),
    ("windows-1251", 29),
    ("windows-1252", 30),
    ("windows-1253", 31),
    ("windows-1254", 32),
    ("windows-1255", 33),
    ("windows-1256", 34),
    ("windows-1257", 35),
    ("windows-1258", 36),
    ("x-mac-cyrillic", 37),
    ("x-user-defined", 38),
];

// Encoder ids are indices into ENCODER_LABELS. The C++ shim creates one object per id, so keep both in sync.
const ENCODER_LABELS: &[&str] = &[
    "UTF-8",
    "Big5",
    "EUC-JP",
    "ISO-2022-JP",
    "Shift_JIS",
    "EUC-KR",
    "gb18030",
    "GBK",
    "IBM866",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-10",
    "ISO-8859-13",
    "ISO-8859-14",
    "ISO-8859-15",
    "ISO-8859-16",
    "KOI8-R",
    "KOI8-U",
    "macintosh",
    "windows-874",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "x-mac-cyrillic",
];

const ENCODER_ALIASES: &[(&str, usize)] = &[
    ("utf-8", 0),
    ("big5", 1),
    ("euc-jp", 2),
    ("iso-2022-jp", 3),
    ("shift_jis", 4),
    ("euc-kr", 5),
    ("gb18030", 6),
    ("gbk", 7),
    ("ibm866", 8),
    ("iso-8859-2", 9),
    ("iso-8859-3", 10),
    ("iso-8859-4", 11),
    ("iso-8859-5", 12),
    ("iso-8859-6", 13),
    ("iso-8859-7", 14),
    ("iso-8859-8", 15),
    ("iso-8859-8-i", 15),
    ("iso-8859-10", 16),
    ("iso-8859-13", 17),
    ("iso-8859-14", 18),
    ("iso-8859-15", 19),
    ("iso-8859-16", 20),
    ("koi8-r", 21),
    ("koi8-u", 22),
    ("macintosh", 23),
    ("windows-874", 24),
    ("windows-1250", 25),
    ("windows-1251", 26),
    ("windows-1252", 27),
    ("windows-1253", 28),
    ("windows-1254", 29),
    ("windows-1255", 30),
    ("windows-1256", 31),
    ("windows-1257", 32),
    ("windows-1258", 33),
    ("x-mac-cyrillic", 34),
];

pub struct TextCodecRustStreamingDecoder {
    decoder: encoding_rs::Decoder,
}

unsafe fn bytes_from_raw<'a>(bytes: *const u8, len: usize) -> Option<&'a [u8]> {
    unsafe {
        if len == 0 {
            return Some(&[]);
        }
        if bytes.is_null() {
            eprintln!("bytes_from_raw: null pointer with non-zero length {len}");
            return None;
        }
        Some(std::slice::from_raw_parts(bytes, len))
    }
}

unsafe fn set_static_string(out: *mut *const u8, out_len: *mut usize, value: &'static str) -> bool {
    unsafe {
        if out.is_null() || out_len.is_null() {
            eprintln!("set_static_string: null output pointer");
            return false;
        }
        *out = value.as_ptr();
        *out_len = value.len();
        true
    }
}

fn lookup_alias<T: Copy>(aliases: &[(&str, T)], name: &[u8]) -> Option<T> {
    aliases
        .iter()
        .find(|(alias, _)| alias.as_bytes().eq_ignore_ascii_case(name))
        .map(|(_, index)| *index)
}

fn decode_to_string(decoder_id: usize, input: &[u8], remove_bom: bool, fatal: bool) -> Option<String> {
    if decoder_id == LATIN1_DECODER_ID {
        return Some(input.iter().map(|&byte| char::from(byte)).collect());
    }

    let encoding = Encoding::for_label(DECODER_LABELS.get(decoder_id)?.as_bytes())?;
    let (output, had_errors) = if remove_bom {
        encoding.decode_with_bom_removal(input)
    } else {
        encoding.decode_without_bom_handling(input)
    };
    if fatal && had_errors {
        return None;
    }
    Some(output.into_owned())
}

// https://encoding.spec.whatwg.org/#bom-sniff
// Returns the decoder id for the BOM at the start of input, and how many bytes the BOM takes.
fn bom_sniff(input: &[u8]) -> Option<(usize, usize)> {
    match input {
        [0xEF, 0xBB, 0xBF, ..] => Some((UTF8_DECODER_ID, 3)),
        [0xFE, 0xFF, ..] => Some((UTF16BE_DECODER_ID, 2)),
        [0xFF, 0xFE, ..] => Some((UTF16LE_DECODER_ID, 2)),
        _ => None,
    }
}

/// # Safety
/// - `label`/`label_len` must be a valid byte slice.
/// - `out_name` and `out_name_len` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_get_standardized_encoding(
    label: *const u8,
    label_len: usize,
    out_name: *mut *const u8,
    out_name_len: *mut usize,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(label) = bytes_from_raw(label, label_len) else {
                return false;
            };
            let Some(encoding) = Encoding::for_label(label) else {
                return false;
            };
            set_static_string(out_name, out_name_len, encoding.name())
        })
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn textcodec_rust_decoder_count() -> usize {
    DECODER_LABELS.len()
}

/// # Safety
/// - `name`/`name_len` must be a valid byte slice.
/// - `out_id` must be a valid writable pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_decoder_id_for_exact_name(name: *const u8, name_len: usize, out_id: *mut usize) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(name) = bytes_from_raw(name, name_len) else {
                return false;
            };
            let Some(id) = lookup_alias(DECODER_ALIASES, name) else {
                return false;
            };
            if out_id.is_null() {
                return false;
            }
            *out_id = id;
            true
        })
    }
}

/// Whether a non-streaming decoder with this id drops a leading BOM when it processes input into code points.
#[unsafe(no_mangle)]
pub extern "C" fn textcodec_rust_decoder_removes_bom_when_processing(decoder_id: usize) -> bool {
    matches!(decoder_id, UTF16BE_DECODER_ID | UTF16LE_DECODER_ID)
}

/// Whether a non-streaming decoder with this id drops a leading BOM when it measures input.
#[unsafe(no_mangle)]
pub extern "C" fn textcodec_rust_decoder_removes_bom_when_measuring(decoder_id: usize) -> bool {
    matches!(decoder_id, UTF8_DECODER_ID | UTF16BE_DECODER_ID | UTF16LE_DECODER_ID)
}

/// # Safety
/// - `input`/`input_len` must be a valid byte slice.
/// - `out_decoder_id` and `out_skip` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_bom_sniff(
    input: *const u8,
    input_len: usize,
    out_decoder_id: *mut usize,
    out_skip: *mut usize,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            if out_decoder_id.is_null() || out_skip.is_null() {
                return false;
            }
            let Some((decoder_id, skip)) = bom_sniff(input) else {
                return false;
            };
            *out_decoder_id = decoder_id;
            *out_skip = skip;
            true
        })
    }
}

/// # Safety
/// - `label`/`label_len` must be a valid byte slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_output_encoding_is_utf8(label: *const u8, label_len: usize) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(label) = bytes_from_raw(label, label_len) else {
                return false;
            };
            label.eq_ignore_ascii_case(b"replacement")
                || label.eq_ignore_ascii_case(b"utf-16le")
                || label.eq_ignore_ascii_case(b"utf-16be")
        })
    }
}

/// # Safety
/// - `input`/`input_len` must be a valid byte slice.
/// - `on_bytes` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_decode_to_utf8(
    decoder_id: usize,
    input: *const u8,
    input_len: usize,
    remove_bom: bool,
    fatal: bool,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let Some(output) = decode_to_string(decoder_id, input, remove_bom, fatal) else {
                return false;
            };
            on_bytes(ctx, output.as_ptr(), output.len());
            true
        })
    }
}

/// # Safety
/// - `label`/`label_len` must be a valid byte slice.
/// - The returned pointer must be freed with `textcodec_rust_streaming_decoder_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_streaming_decoder_new(
    encoding_label: *const u8,
    encoding_label_len: usize,
    remove_bom: bool,
) -> *mut TextCodecRustStreamingDecoder {
    unsafe {
        abort_on_panic(|| {
            let Some(label) = bytes_from_raw(encoding_label, encoding_label_len) else {
                return std::ptr::null_mut();
            };
            let Some(encoding) = Encoding::for_label(label) else {
                return std::ptr::null_mut();
            };
            let decoder = if remove_bom {
                encoding.new_decoder_with_bom_removal()
            } else {
                encoding.new_decoder_without_bom_handling()
            };
            Box::into_raw(Box::new(TextCodecRustStreamingDecoder { decoder }))
        })
    }
}

/// # Safety
/// - `decoder` must be null or a pointer returned by `textcodec_rust_streaming_decoder_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_streaming_decoder_free(decoder: *mut TextCodecRustStreamingDecoder) {
    unsafe {
        abort_on_panic(|| {
            if !decoder.is_null() {
                drop(Box::from_raw(decoder));
            }
        });
    }
}

/// # Safety
/// - `decoder` must be a valid pointer returned by `textcodec_rust_streaming_decoder_new`.
/// - `input`/`input_len` must be a valid byte slice.
/// - `on_bytes` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_streaming_decoder_decode_to_utf8(
    decoder: *mut TextCodecRustStreamingDecoder,
    input: *const u8,
    input_len: usize,
    last: bool,
    fatal: bool,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            if decoder.is_null() {
                eprintln!("textcodec_rust_streaming_decoder_decode_to_utf8: null decoder pointer");
                return false;
            }
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let decoder = &mut *decoder;
            let mut output = String::with_capacity(if fatal {
                let Some(output_capacity) = decoder.decoder.max_utf8_buffer_length_without_replacement(input.len())
                else {
                    return false;
                };
                output_capacity
            } else {
                let Some(output_capacity) = decoder.decoder.max_utf8_buffer_length(input.len()) else {
                    return false;
                };
                output_capacity
            });

            if fatal {
                let (result, _) = decoder
                    .decoder
                    .decode_to_string_without_replacement(input, &mut output, last);
                if !output.is_empty() {
                    on_bytes(ctx, output.as_ptr(), output.len());
                }
                return matches!(result, DecoderResult::InputEmpty);
            }

            let (result, _, _) = decoder.decoder.decode_to_string(input, &mut output, last);
            if !output.is_empty() {
                on_bytes(ctx, output.as_ptr(), output.len());
            }

            matches!(result, CoderResult::InputEmpty)
        })
    }
}

/// # Safety
/// - `decoder` must be a valid pointer returned by `textcodec_rust_streaming_decoder_new`.
/// - `input`/`input_len` must be a valid byte slice.
/// - `on_utf16` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_streaming_decoder_decode_to_utf16(
    decoder: *mut TextCodecRustStreamingDecoder,
    input: *const u8,
    input_len: usize,
    last: bool,
    fatal: bool,
    ctx: *mut c_void,
    on_utf16: FfiUtf16Fn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            if decoder.is_null() {
                eprintln!("textcodec_rust_streaming_decoder_decode_to_utf16: null decoder pointer");
                return false;
            }
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let decoder = &mut *decoder;
            let Some(output_capacity) = decoder.decoder.max_utf16_buffer_length(input.len()) else {
                return false;
            };
            let mut output = vec![0u16; output_capacity];

            if fatal {
                let (result, _, written) =
                    decoder
                        .decoder
                        .decode_to_utf16_without_replacement(input, &mut output, last);
                if written > 0 {
                    on_utf16(ctx, output.as_ptr(), written);
                }
                return matches!(result, DecoderResult::InputEmpty);
            }

            let (result, _, written, _) = decoder.decoder.decode_to_utf16(input, &mut output, last);
            if written > 0 {
                on_utf16(ctx, output.as_ptr(), written);
            }

            matches!(result, CoderResult::InputEmpty)
        })
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn textcodec_rust_encoder_count() -> usize {
    ENCODER_LABELS.len()
}

/// # Safety
/// - `name`/`name_len` must be a valid byte slice.
/// - `out_id` must be a valid writable pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_encoder_id_for_exact_name(name: *const u8, name_len: usize, out_id: *mut usize) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(name) = bytes_from_raw(name, name_len) else {
                return false;
            };
            let Some(id) = lookup_alias(ENCODER_ALIASES, name) else {
                return false;
            };
            if out_id.is_null() {
                return false;
            }
            *out_id = id;
            true
        })
    }
}

/// # Safety
/// - `input`/`input_len` must be a valid UTF-8 byte slice.
/// - `on_bytes` and `on_error` must not retain data beyond their callback duration.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_encode_from_utf8(
    encoder_id: usize,
    input: *const u8,
    input_len: usize,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
    on_error: FfiCodePointFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let Ok(input) = std::str::from_utf8(input) else {
                return false;
            };
            let Some(label) = ENCODER_LABELS.get(encoder_id) else {
                return false;
            };
            let Some(encoding) = Encoding::for_label(label.as_bytes()) else {
                return false;
            };

            let mut encoder = encoding.new_encoder();
            let mut total_read = 0usize;
            let Some(output_capacity) = encoder.max_buffer_length_from_utf8_without_replacement(input.len()) else {
                return false;
            };
            let mut output = Vec::with_capacity(output_capacity);

            loop {
                let (result, read) =
                    encoder.encode_from_utf8_to_vec_without_replacement(&input[total_read..], &mut output, true);
                total_read += read;

                if !output.is_empty() {
                    on_bytes(ctx, output.as_ptr(), output.len());
                    output.clear();
                }

                match result {
                    EncoderResult::InputEmpty => return true,
                    EncoderResult::OutputFull => return false,
                    EncoderResult::Unmappable(unmappable) => {
                        on_error(ctx, unmappable as u32);
                    }
                }
            }
        })
    }
}

/// # Safety
/// - `input`/`input_len` must be a valid UTF-8 byte slice.
/// - `on_bytes` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_isomorphic_decode(
    input: *const u8,
    input_len: usize,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let output: String = input.iter().map(|&byte| char::from(byte)).collect();
            on_bytes(ctx, output.as_ptr(), output.len());
            true
        })
    }
}

/// # Safety
/// - `input`/`input_len` must be a valid byte slice.
/// - `on_utf16` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_isomorphic_decode_to_utf16(
    input: *const u8,
    input_len: usize,
    ctx: *mut c_void,
    on_utf16: FfiUtf16Fn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let output: Vec<u16> = input.iter().map(|&byte| u16::from(byte)).collect();
            on_utf16(ctx, output.as_ptr(), output.len());
            true
        })
    }
}

/// # Safety
/// - `input`/`input_len` must be a valid UTF-8 byte slice.
/// - `on_bytes` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_isomorphic_encode(
    input: *const u8,
    input_len: usize,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            let Some(input) = bytes_from_raw(input, input_len) else {
                return false;
            };
            let output: Vec<u8> = String::from_utf8_lossy(input)
                .chars()
                .map(|character| {
                    let code_point = u32::from(character);
                    if code_point > 0xFF {
                        eprintln!("FIXME: Trying to isomorphic encode a string with code points > U+00FF.");
                    }
                    code_point as u8
                })
                .collect();
            on_bytes(ctx, output.as_ptr(), output.len());
            true
        })
    }
}

/// # Safety
/// - `code_points`/`count` must be a valid slice of Unicode code points.
/// - `on_bytes` must not retain `data` beyond the duration of the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textcodec_rust_isomorphic_encode_code_points(
    code_points: *const u32,
    count: usize,
    ctx: *mut c_void,
    on_bytes: FfiBytesFn,
) -> bool {
    unsafe {
        abort_on_panic(|| {
            if count == 0 {
                on_bytes(ctx, std::ptr::null(), 0);
                return true;
            }
            if code_points.is_null() {
                return false;
            }
            let code_points = std::slice::from_raw_parts(code_points, count);
            let output: Vec<u8> = code_points
                .iter()
                .map(|&code_point| {
                    if code_point > 0xFF {
                        eprintln!("FIXME: Trying to isomorphic encode a string with code points > U+00FF.");
                    }
                    code_point as u8
                })
                .collect();
            on_bytes(ctx, output.as_ptr(), output.len());
            true
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> usize {
        lookup_alias(DECODER_ALIASES, name.as_bytes()).expect("decoder alias")
    }

    #[test]
    fn aliases_point_at_valid_labels() {
        for (alias, id) in DECODER_ALIASES {
            assert!(*id < DECODER_LABELS.len(), "{alias}");
        }
        for (label_index, label) in DECODER_LABELS.iter().enumerate().skip(1) {
            assert!(Encoding::for_label(label.as_bytes()).is_some(), "{label}");
            assert!(DECODER_ALIASES.iter().any(|(_, id)| *id == label_index), "{label}");
        }
        for (alias, id) in ENCODER_ALIASES {
            assert!(*id < ENCODER_LABELS.len(), "{alias}");
            assert!(Encoding::for_label(ENCODER_LABELS[*id].as_bytes()).is_some(), "{alias}");
        }
    }

    #[test]
    fn latin1_is_not_windows_1252() {
        let output = decode_to_string(id("iso-8859-1"), &[0x80], false, false).unwrap();
        assert_eq!(output, "\u{80}");
        let output = decode_to_string(id("windows-1252"), &[0x80], false, false).unwrap();
        assert_eq!(output, "\u{20AC}");
    }

    #[test]
    fn utf8_bom_is_removed_only_when_requested() {
        let input = b"\xEF\xBB\xBFabc";
        assert_eq!(decode_to_string(UTF8_DECODER_ID, input, true, false).unwrap(), "abc");
        assert_eq!(decode_to_string(UTF8_DECODER_ID, input, false, false).unwrap(), "\u{FEFF}abc");
    }

    #[test]
    fn fatal_rejects_invalid_utf8() {
        assert!(decode_to_string(UTF8_DECODER_ID, b"\xFF", false, true).is_none());
        assert_eq!(decode_to_string(UTF8_DECODER_ID, b"\xFF", false, false).unwrap(), "\u{FFFD}");
    }

    #[test]
    fn bom_sniff_detects_unicode_boms() {
        assert_eq!(bom_sniff(b"\xEF\xBB\xBFx"), Some((UTF8_DECODER_ID, 3)));
        assert_eq!(bom_sniff(b"\xFE\xFFx"), Some((UTF16BE_DECODER_ID, 2)));
        assert_eq!(bom_sniff(b"\xFF\xFEx"), Some((UTF16LE_DECODER_ID, 2)));
        assert_eq!(bom_sniff(b"\xEF\xBB"), None);
        assert_eq!(bom_sniff(b"abc"), None);
    }

    #[test]
    fn encode_gbk_round_trip() {
        let id = lookup_alias(ENCODER_ALIASES, b"GBK").unwrap();
        let encoding = Encoding::for_label(ENCODER_LABELS[id].as_bytes()).unwrap();
        let (bytes, _, had_errors) = encoding.encode("\u{4F60}\u{597D}");
        assert!(!had_errors);
        assert_eq!(bytes.as_ref(), b"\xC4\xE3\xBA\xC3");
    }
}

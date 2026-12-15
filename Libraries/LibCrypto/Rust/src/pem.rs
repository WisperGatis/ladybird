/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// PEM framing (RFC 7468) and base64 for LibCrypto/ASN1/PEM.cpp. The decoder mirrors the line-based state machine of
// the C++ it replaces, including which malformed inputs are errors and which are silently dropped.

use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use std::ptr;
use std::slice;

// Matches Crypto::PEMType in PEM.h. The values are part of the C ABI.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PemType {
    #[default]
    Unknown = 0,
    Certificate = 1,
    PrivateKey = 2,
    PublicKey = 3,
    RsaPrivateKey = 4,
    RsaPublicKey = 5,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PemStatus {
    Ok = 0,
    // The END line names a different type than the BEGIN line.
    TypeMismatch = 1,
    // A line inside a block is not valid base64.
    InvalidBase64 = 2,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PemBlock {
    kind: PemType,
    data: Vec<u8>,
}

// Decodes with the standard alphabet. Padding may be omitted and unused trailing bits are accepted, as with the
// simdutf "loose" handling that AK::decode_base64 uses by default. Whitespace is not skipped.
const DECODER: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

const ENCODER: GeneralPurpose = GeneralPurpose::new(&STANDARD, GeneralPurposeConfig::new());

// Byte-level equivalent of the GenericLexer operations the C++ used.
struct Lexer<'a> {
    input: &'a [u8],
    index: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self { input, index: 0 }
    }

    fn is_eof(&self) -> bool {
        self.index >= self.input.len()
    }

    fn rest(&self) -> &'a [u8] {
        &self.input[self.index..]
    }

    // Consumes `prefix` only if the input starts with it here.
    fn consume_specific(&mut self, prefix: &[u8]) -> bool {
        if self.rest().starts_with(prefix) {
            self.index += prefix.len();
            true
        } else {
            false
        }
    }

    // Returns the input up to the first occurrence of `stop`, or to the end. The stop sequence is not consumed.
    fn consume_until(&mut self, stop: &[u8]) -> &'a [u8] {
        let rest = self.rest();
        let length = rest
            .windows(stop.len())
            .position(|window| window == stop)
            .unwrap_or(rest.len());
        let result = &rest[..length];
        self.index += length;
        result
    }

    // Returns the line without its terminator, then consumes a CR, an LF, or both, as the C++ did.
    fn consume_line(&mut self) -> &'a [u8] {
        let rest = self.rest();
        let length = rest
            .iter()
            .position(|&byte| byte == b'\r' || byte == b'\n')
            .unwrap_or(rest.len());
        let line = &rest[..length];
        self.index += length;
        self.consume_specific(b"\r");
        self.consume_specific(b"\n");
        line
    }
}

fn pem_header_to_type(header: &[u8]) -> PemType {
    match header {
        b"CERTIFICATE" => PemType::Certificate,
        b"PRIVATE KEY" => PemType::PrivateKey,
        b"RSA PRIVATE KEY" => PemType::RsaPrivateKey,
        b"PUBLIC KEY" => PemType::PublicKey,
        b"RSA PUBLIC KEY" => PemType::RsaPublicKey,
        _ => PemType::Unknown,
    }
}

fn trim_right(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(0, |index| index + 1);
    &line[..end]
}

// With `decode_all`, returns every complete block and drops an unterminated trailing block. Otherwise returns exactly
// one block: the first one, whose type stays Unknown if no END line was reached.
fn parse_blocks(data: &[u8], decode_all: bool) -> Result<Vec<PemBlock>, PemStatus> {
    let mut lexer = Lexer::new(data);
    let mut blocks = Vec::new();
    let mut current = PemBlock::default();
    let mut header_type: &[u8] = &[];
    let mut in_block = false;

    while !lexer.is_eof() {
        if !in_block {
            if lexer.consume_specific(b"-----BEGIN ") {
                in_block = true;
                header_type = lexer.consume_until(b"-----");
            }
            lexer.consume_line();
            continue;
        }

        if lexer.consume_specific(b"-----END ") {
            if lexer.consume_until(b"-----") != header_type {
                return Err(PemStatus::TypeMismatch);
            }
            lexer.consume_line();
            current.kind = pem_header_to_type(header_type);
            if decode_all {
                blocks.push(std::mem::take(&mut current));
                header_type = &[];
                in_block = false;
                continue;
            }
            // Single-block mode: the rest of the input is ignored.
            return Ok(vec![current]);
        }

        let line = trim_right(lexer.consume_line());
        let decoded = DECODER.decode(line).map_err(|_| PemStatus::InvalidBase64)?;
        current.data.extend_from_slice(&decoded);
    }

    if decode_all { Ok(blocks) } else { Ok(vec![current]) }
}

fn encode_block(data: &[u8], kind: PemType) -> Option<Vec<u8>> {
    let (block_start, block_end) = match kind {
        PemType::Unknown => return None,
        PemType::Certificate => ("-----BEGIN CERTIFICATE-----\n", "-----END CERTIFICATE-----\n"),
        PemType::PrivateKey => ("-----BEGIN PRIVATE KEY-----\n", "-----END PRIVATE KEY-----\n"),
        PemType::RsaPrivateKey => ("-----BEGIN RSA PRIVATE KEY-----\n", "-----END RSA PRIVATE KEY-----\n"),
        PemType::PublicKey => ("-----BEGIN PUBLIC KEY-----\n", "-----END PUBLIC KEY-----\n"),
        PemType::RsaPublicKey => ("-----BEGIN RSA PUBLIC KEY-----\n", "-----END RSA PUBLIC KEY-----\n"),
    };

    let encoded = ENCODER.encode(data);
    let mut output = Vec::with_capacity(block_start.len() + encoded.len() + encoded.len() / 64 + block_end.len());
    output.extend_from_slice(block_start.as_bytes());
    for line in encoded.as_bytes().chunks(64) {
        output.extend_from_slice(line);
        output.push(b'\n');
    }
    output.extend_from_slice(block_end.as_bytes());
    Some(output)
}

pub struct PemBundle {
    blocks: Vec<PemBlock>,
}

pub struct PemBuffer {
    bytes: Vec<u8>,
}

unsafe fn input_bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 || data.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(data, length) }
    }
}

/// Decodes PEM text. With `decode_all`, returns every complete block. Otherwise returns only the first block, as
/// decode_pem does. Returns null and sets `status` on failure. The caller frees the result with
/// `ladybird_pem_bundle_free`.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes. `status` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_decode(
    data: *const u8,
    length: usize,
    decode_all: bool,
    status: *mut PemStatus,
) -> *mut PemBundle {
    let input = unsafe { input_bytes(data, length) };
    match parse_blocks(input, decode_all) {
        Ok(blocks) => {
            unsafe { ptr::write(status, PemStatus::Ok) };
            Box::into_raw(Box::new(PemBundle { blocks }))
        }
        Err(error) => {
            unsafe { ptr::write(status, error) };
            ptr::null_mut()
        }
    }
}

/// # Safety
/// `bundle` must come from `ladybird_pem_decode` and not have been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_bundle_count(bundle: *const PemBundle) -> usize {
    unsafe { &*bundle }.blocks.len()
}

/// # Safety
/// `bundle` must come from `ladybird_pem_decode` and not have been freed. `index` must be less than the count.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_bundle_type(bundle: *const PemBundle, index: usize) -> PemType {
    unsafe { &*bundle }.blocks[index].kind
}

/// Returns the decoded bytes of one block. The pointer is valid until the bundle is freed.
///
/// # Safety
/// `bundle` must come from `ladybird_pem_decode` and not have been freed. `index` must be less than the count.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_bundle_data(bundle: *const PemBundle, index: usize) -> *const u8 {
    unsafe { &*bundle }.blocks[index].data.as_ptr()
}

/// # Safety
/// `bundle` must come from `ladybird_pem_decode` and not have been freed. `index` must be less than the count.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_bundle_size(bundle: *const PemBundle, index: usize) -> usize {
    unsafe { &*bundle }.blocks[index].data.len()
}

/// # Safety
/// `bundle` must be null or come from `ladybird_pem_decode` and not have been freed already.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_bundle_free(bundle: *mut PemBundle) {
    if !bundle.is_null() {
        drop(unsafe { Box::from_raw(bundle) });
    }
}

/// Encodes `data` as a PEM block of the given type, wrapped at 64 characters. Returns null for PemType::Unknown. The
/// caller frees the result with `ladybird_pem_buffer_free`.
///
/// # Safety
/// `data` must be valid for reads of `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_encode(data: *const u8, length: usize, kind: PemType) -> *mut PemBuffer {
    let input = unsafe { input_bytes(data, length) };
    match encode_block(input, kind) {
        Some(bytes) => Box::into_raw(Box::new(PemBuffer { bytes })),
        None => ptr::null_mut(),
    }
}

/// # Safety
/// `buffer` must come from `ladybird_pem_encode` and not have been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_buffer_data(buffer: *const PemBuffer) -> *const u8 {
    unsafe { &*buffer }.bytes.as_ptr()
}

/// # Safety
/// `buffer` must come from `ladybird_pem_encode` and not have been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_buffer_size(buffer: *const PemBuffer) -> usize {
    unsafe { &*buffer }.bytes.len()
}

/// # Safety
/// `buffer` must be null or come from `ladybird_pem_encode` and not have been freed already.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_pem_buffer_free(buffer: *mut PemBuffer) {
    if !buffer.is_null() {
        drop(unsafe { Box::from_raw(buffer) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CERTIFICATE: &[u8] = b"-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";

    #[test]
    fn decode_single_block() {
        let blocks = parse_blocks(CERTIFICATE, false).unwrap();
        assert_eq!(
            blocks,
            vec![PemBlock {
                kind: PemType::Certificate,
                data: vec![1, 2, 3]
            }]
        );
    }

    #[test]
    fn decode_all_skips_junk_between_blocks() {
        let input = b"junk\n-----BEGIN PUBLIC KEY-----\nBAU=\n-----END PUBLIC KEY-----\nmore junk\n\
                      -----BEGIN RSA PRIVATE KEY-----\nBgc=\n-----END RSA PRIVATE KEY-----\n";
        let blocks = parse_blocks(input, true).unwrap();
        assert_eq!(
            blocks,
            vec![
                PemBlock {
                    kind: PemType::PublicKey,
                    data: vec![4, 5]
                },
                PemBlock {
                    kind: PemType::RsaPrivateKey,
                    data: vec![6, 7]
                },
            ]
        );
    }

    #[test]
    fn unknown_header_keeps_data() {
        let blocks = parse_blocks(b"-----BEGIN FOO-----\nAQ==\n-----END FOO-----\n", true).unwrap();
        assert_eq!(
            blocks,
            vec![PemBlock {
                kind: PemType::Unknown,
                data: vec![1]
            }]
        );
    }

    #[test]
    fn mismatched_end_is_an_error() {
        let input = b"-----BEGIN CERTIFICATE-----\nAQID\n-----END PRIVATE KEY-----\n";
        assert_eq!(parse_blocks(input, true), Err(PemStatus::TypeMismatch));
        assert_eq!(parse_blocks(input, false), Err(PemStatus::TypeMismatch));
    }

    #[test]
    fn invalid_base64_is_an_error() {
        let input = b"-----BEGIN CERTIFICATE-----\nA!ID\n-----END CERTIFICATE-----\n";
        assert_eq!(parse_blocks(input, true), Err(PemStatus::InvalidBase64));
    }

    #[test]
    fn leading_whitespace_is_not_skipped() {
        let input = b"-----BEGIN CERTIFICATE-----\n AQID\n-----END CERTIFICATE-----\n";
        assert_eq!(parse_blocks(input, true), Err(PemStatus::InvalidBase64));
    }

    #[test]
    fn unterminated_block_is_dropped_in_decode_all() {
        let input = b"-----BEGIN CERTIFICATE-----\nAQID\n";
        assert_eq!(parse_blocks(input, true), Ok(vec![]));
    }

    #[test]
    fn unterminated_block_is_partial_in_single_mode() {
        let input = b"-----BEGIN CERTIFICATE-----\nAQID\n";
        assert_eq!(
            parse_blocks(input, false),
            Ok(vec![PemBlock {
                kind: PemType::Unknown,
                data: vec![1, 2, 3]
            }])
        );
    }

    #[test]
    fn no_block_gives_empty_single_result() {
        assert_eq!(parse_blocks(b"nothing here", false), Ok(vec![PemBlock::default()]));
    }

    #[test]
    fn crlf_line_endings() {
        let input = b"-----BEGIN CERTIFICATE-----\r\nAQID\r\n-----END CERTIFICATE-----\r\n";
        assert_eq!(
            parse_blocks(input, false),
            Ok(vec![PemBlock {
                kind: PemType::Certificate,
                data: vec![1, 2, 3]
            }])
        );
    }

    #[test]
    fn encode_wraps_at_64_characters() {
        let data = vec![0xab; 100];
        let encoded = encode_block(&data, PemType::PrivateKey).unwrap();
        let text = String::from_utf8(encoded).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.first(), Some(&"-----BEGIN PRIVATE KEY-----"));
        assert_eq!(lines.last(), Some(&"-----END PRIVATE KEY-----"));
        // 100 bytes encode to 136 base64 characters: 64, 64 and 8.
        assert_eq!(lines[1].len(), 64);
        assert_eq!(lines[2].len(), 64);
        assert_eq!(lines[3].len(), 8);
    }

    #[test]
    fn encode_then_decode_round_trip() {
        for length in [0usize, 1, 2, 3, 47, 48, 49, 200] {
            let data: Vec<u8> = (0..length).map(|index| index as u8).collect();
            let encoded = encode_block(&data, PemType::RsaPublicKey).unwrap();
            let blocks = parse_blocks(&encoded, true).unwrap();
            assert_eq!(
                blocks,
                vec![PemBlock {
                    kind: PemType::RsaPublicKey,
                    data
                }]
            );
        }
    }

    #[test]
    fn encode_unknown_type_is_rejected() {
        assert_eq!(encode_block(b"x", PemType::Unknown), None);
    }
}

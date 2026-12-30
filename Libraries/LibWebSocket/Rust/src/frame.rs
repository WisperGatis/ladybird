/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use std::ptr;
use std::slice;

// Largest possible header: 2 bytes, then an 8-byte extended length, then a 4-byte masking key.
const MAX_FRAME_HEADER_LENGTH: usize = 14;

/// Writes one client frame (RFC 6455 section 5.2) into `out`: the header, then the payload, XOR-masked with
/// `masking_key` when it is non-null. The caller supplies the masking key and must choose a fresh random one for every
/// frame (section 5.3).
///
/// Returns the number of bytes written, or 0 if a pointer is invalid or `out_capacity` is too small. The output is
/// `payload_length + 2` to `payload_length + 14` bytes, depending on the length encoding and whether it is masked.
///
/// # Safety
/// `payload` must point to `payload_length` readable bytes, or be null when `payload_length` is zero. `masking_key` must
/// be null or point to 4 readable bytes. `out` must point to `out_capacity` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_websocket_encode_frame(
    opcode: u8,
    is_final: bool,
    payload: *const u8,
    payload_length: usize,
    masking_key: *const u8,
    out: *mut u8,
    out_capacity: usize,
) -> usize {
    if out.is_null() || (payload.is_null() && payload_length != 0) {
        return 0;
    }

    let payload: &[u8] = if payload_length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(payload, payload_length) }
    };
    let masking_key: Option<[u8; 4]> = if masking_key.is_null() {
        None
    } else {
        Some(unsafe { ptr::read_unaligned(masking_key.cast::<[u8; 4]>()) })
    };

    let mask_bit = if masking_key.is_some() { 0x80 } else { 0x00 };
    let mut header = [0u8; MAX_FRAME_HEADER_LENGTH];
    header[0] = (if is_final { 0x80 } else { 0x00 }) | (opcode & 0x0f);
    // The payload length field is 7 bits, or 16 bits after code 126, or 64 bits after code 127 (section 5.2).
    let header_length = if payload.len() > usize::from(u16::MAX) {
        header[1] = mask_bit | 127;
        header[2..10].copy_from_slice(&(payload.len() as u64).to_be_bytes());
        10
    } else if payload.len() >= 126 {
        header[1] = mask_bit | 126;
        header[2..4].copy_from_slice(&(payload.len() as u16).to_be_bytes());
        4
    } else {
        header[1] = mask_bit | (payload.len() as u8);
        2
    };
    let mut total_length = header_length + payload.len();
    if masking_key.is_some() {
        total_length += 4;
    }
    if total_length > out_capacity {
        return 0;
    }

    let out = unsafe { slice::from_raw_parts_mut(out, total_length) };
    out[..header_length].copy_from_slice(&header[..header_length]);
    let mut offset = header_length;

    match masking_key {
        Some(key) => {
            out[offset..offset + 4].copy_from_slice(&key);
            offset += 4;
            for (index, byte) in payload.iter().enumerate() {
                out[offset + index] = byte ^ key[index % 4];
            }
        }
        None => out[offset..].copy_from_slice(payload),
    }

    total_length
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(opcode: u8, is_final: bool, payload: &[u8], key: Option<[u8; 4]>) -> Vec<u8> {
        let key_ptr = key.as_ref().map_or(std::ptr::null(), |k| k.as_ptr());
        let mut out = vec![0u8; payload.len() + MAX_FRAME_HEADER_LENGTH];
        let written = unsafe {
            ladybird_websocket_encode_frame(
                opcode,
                is_final,
                payload.as_ptr(),
                payload.len(),
                key_ptr,
                out.as_mut_ptr(),
                out.len(),
            )
        };
        out.truncate(written);
        out
    }

    // RFC 6455 section 5.7: a single-frame unmasked text message "Hello".
    #[test]
    fn unmasked_hello() {
        assert_eq!(
            encode(0x1, true, b"Hello", None),
            [0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f]
        );
    }

    // RFC 6455 section 5.7: a masked text message "Hello" with masking key 0x37fa213d.
    #[test]
    fn masked_hello() {
        assert_eq!(
            encode(0x1, true, b"Hello", Some([0x37, 0xfa, 0x21, 0x3d])),
            [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
        );
    }

    #[test]
    fn non_final_fragment_sets_no_fin_bit() {
        assert_eq!(encode(0x2, false, b"ab", None)[0], 0x02);
    }

    #[test]
    fn control_frame_opcode_is_kept() {
        assert_eq!(encode(0xA, true, b"", Some([1, 2, 3, 4])), [0x8A, 0x80, 1, 2, 3, 4]);
    }

    #[test]
    fn length_125_uses_the_short_form() {
        let out = encode(0x2, true, &[7u8; 125], None);
        assert_eq!(out[1], 125);
        assert_eq!(out.len(), 2 + 125);
    }

    #[test]
    fn length_126_uses_the_16_bit_form() {
        let out = encode(0x2, true, &[7u8; 126], None);
        assert_eq!(&out[..4], &[0x82, 126, 0, 126]);
        assert_eq!(out.len(), 4 + 126);
    }

    #[test]
    fn length_65536_uses_the_64_bit_form() {
        let payload = vec![0u8; 65536];
        let out = encode(0x2, true, &payload, Some([0, 0, 0, 0]));
        assert_eq!(&out[..10], &[0x82, 0x80 | 127, 0, 0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(out.len(), 14 + 65536);
    }

    #[test]
    fn masked_payload_round_trips() {
        let key = [0x12, 0x34, 0x56, 0x78];
        let payload: Vec<u8> = (0..=255).collect();
        let out = encode(0x2, true, &payload, Some(key));
        let body = &out[out.len() - payload.len()..];
        let unmasked: Vec<u8> = body.iter().enumerate().map(|(i, b)| b ^ key[i % 4]).collect();
        assert_eq!(unmasked, payload);
    }

    #[test]
    fn too_small_output_is_rejected() {
        let mut out = [0u8; 3];
        let written = unsafe {
            ladybird_websocket_encode_frame(
                0x1,
                true,
                b"Hello".as_ptr(),
                5,
                std::ptr::null(),
                out.as_mut_ptr(),
                out.len(),
            )
        };
        assert_eq!(written, 0);
    }

    #[test]
    fn null_payload_with_length_is_rejected() {
        let mut out = [0u8; 16];
        let written = unsafe {
            ladybird_websocket_encode_frame(
                0x1,
                true,
                std::ptr::null(),
                4,
                std::ptr::null(),
                out.as_mut_ptr(),
                out.len(),
            )
        };
        assert_eq!(written, 0);
    }
}

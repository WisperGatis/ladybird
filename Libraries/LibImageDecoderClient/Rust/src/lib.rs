/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Reply checks for ImageDecoderClient::Client::did_decode_image (Libraries/LibImageDecoderClient/Client.cpp). The C++
// class keeps the IPC connection, the promises and the bitmaps, and asks this crate whether the counts in a reply fit
// together before it touches any bitmap.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod reply;

pub use reply::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_decode_needs_one_duration_per_bitmap() {
        assert!(ladybird_image_decoder_reply_is_well_formed(0, 3, 3));
        assert!(!ladybird_image_decoder_reply_is_well_formed(0, 3, 2));
        assert!(!ladybird_image_decoder_reply_is_well_formed(0, 3, 4));
    }

    #[test]
    fn streaming_decode_needs_a_duration_for_every_bitmap() {
        assert!(ladybird_image_decoder_reply_is_well_formed(7, 2, 5));
        assert!(ladybird_image_decoder_reply_is_well_formed(7, 2, 2));
        assert!(!ladybird_image_decoder_reply_is_well_formed(7, 2, 1));
    }

    #[test]
    fn empty_reply_is_rejected() {
        assert!(!ladybird_image_decoder_reply_is_well_formed(0, 0, 0));
        assert!(!ladybird_image_decoder_reply_is_well_formed(9, 0, 4));
    }
}

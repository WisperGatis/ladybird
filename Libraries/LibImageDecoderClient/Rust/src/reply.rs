/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// A reply must carry at least one bitmap. A session_id of zero is a complete decode, which sends one duration per
// bitmap. A non-zero session_id is a streaming animated decode, which sends the durations of every frame but only the
// first batch of bitmaps, so it may carry more durations than bitmaps.

/// # Returns
/// `true` when the reply can be used. The caller still checks each bitmap for null.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_image_decoder_reply_is_well_formed(
    session_id: i64,
    bitmap_count: usize,
    duration_count: usize,
) -> bool {
    if bitmap_count == 0 {
        return false;
    }
    if session_id != 0 {
        duration_count >= bitmap_count
    } else {
        duration_count == bitmap_count
    }
}

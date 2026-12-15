/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Assertions.h>
#include <AK/StdLibExtras.h>
#include <LibCompositing/RustFFI.h>
#include <LibCompositing/Scrolling/SmoothScrollAnimation.h>

namespace Compositing {

// The timing curves live in the Rust crate (Rust/src/smooth_scroll.rs). This keeps the animation's interface and
// its stored duration, and converts the duration to AK::Duration once.

SmoothScrollAnimation::SmoothScrollAnimation(Gfx::FloatPoint start_offset, Gfx::FloatPoint destination_offset, double pixels_per_css_pixel, ScrollAnimationKind kind)
    : m_start_offset(start_offset)
    , m_destination_offset(destination_offset)
    , m_kind(kind)
{
    VERIFY(pixels_per_css_pixel > 0);
    auto duration_in_seconds = RustFFI::ladybird_smooth_scroll_duration_seconds(
        start_offset.x(), start_offset.y(), destination_offset.x(), destination_offset.y(), pixels_per_css_pixel, to_underlying(kind));
    m_duration = AK::Duration::from_seconds_f64(duration_in_seconds);
}

SmoothScrollAnimation::Sample SmoothScrollAnimation::sample(AK::Duration elapsed) const
{
    float x = 0;
    float y = 0;
    bool complete = RustFFI::ladybird_smooth_scroll_sample(
        m_start_offset.x(), m_start_offset.y(), m_destination_offset.x(), m_destination_offset.y(),
        m_duration.to_seconds_f64(), elapsed.to_seconds_f64(), to_underlying(m_kind), &x, &y);
    return { { x, y }, complete };
}

}

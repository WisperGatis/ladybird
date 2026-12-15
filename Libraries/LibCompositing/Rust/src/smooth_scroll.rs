/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The timing curves of smooth and momentum scrolls: how long an animation from one offset to
//! another takes, and where it is at a given elapsed time. The C++ SmoothScrollAnimation keeps
//! its interface and forwards the math here.

pub const MOMENTUM_DISTANCE_SHARE_PER_FRAME: f64 = 0.92;
pub const MOMENTUM_FRAME_DURATION_IN_SECONDS: f64 = 0.016;
pub const MAXIMUM_MOMENTUM_DURATION_IN_SECONDS: f64 = 5.0;

const SCROLL_SPEED_IN_PIXELS_PER_SECOND: f64 = 1000.0;
const MAXIMUM_SCROLL_DURATION_IN_SECONDS: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollAnimationKind {
    SmoothScroll = 0,
    Momentum = 1,
}

impl ScrollAnimationKind {
    /// Any value other than the momentum kind is a smooth scroll, matching how the C++ enum is
    /// consumed: only `Momentum` selects the momentum curve.
    pub fn from_u8(value: u8) -> Self {
        if value == Self::Momentum as u8 {
            Self::Momentum
        } else {
            Self::SmoothScroll
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct ScrollOffset {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct ScrollSample {
    pub offset: ScrollOffset,
    pub complete: bool,
}

/// The duration of an animation from `start` to `destination`, in seconds. Offsets are in device
/// pixels and are converted to CSS pixels with `pixels_per_css_pixel`, which must be positive.
pub fn duration_in_seconds(
    start: ScrollOffset,
    destination: ScrollOffset,
    pixels_per_css_pixel: f64,
    kind: ScrollAnimationKind,
) -> f64 {
    assert!(pixels_per_css_pixel > 0.0);
    let horizontal_distance = f64::from(destination.x - start.x) / pixels_per_css_pixel;
    let vertical_distance = f64::from(destination.y - start.y) / pixels_per_css_pixel;
    let distance = (horizontal_distance * horizontal_distance + vertical_distance * vertical_distance).sqrt();

    match kind {
        ScrollAnimationKind::Momentum => momentum_frames_for_distance(distance) * MOMENTUM_FRAME_DURATION_IN_SECONDS,
        ScrollAnimationKind::SmoothScroll => {
            (distance / SCROLL_SPEED_IN_PIXELS_PER_SECOND).min(MAXIMUM_SCROLL_DURATION_IN_SECONDS)
        }
    }
}

/// Where the animation is `elapsed_seconds` after it started. A zero or negative `duration_seconds`
/// and any elapsed time at or past the duration complete at the destination.
pub fn sample(
    start: ScrollOffset,
    destination: ScrollOffset,
    duration_seconds: f64,
    elapsed_seconds: f64,
    kind: ScrollAnimationKind,
) -> ScrollSample {
    if duration_seconds <= 0.0 || elapsed_seconds >= duration_seconds {
        return ScrollSample {
            offset: destination,
            complete: true,
        };
    }

    let progress = (elapsed_seconds / duration_seconds).clamp(0.0, 1.0);
    let eased_progress = match kind {
        ScrollAnimationKind::Momentum => {
            let frames = duration_seconds / MOMENTUM_FRAME_DURATION_IN_SECONDS;
            let frames_elapsed = progress * frames;
            (1.0 - MOMENTUM_DISTANCE_SHARE_PER_FRAME.powf(frames_elapsed))
                / (1.0 - MOMENTUM_DISTANCE_SHARE_PER_FRAME.powf(frames))
        }
        // https://drafts.csswg.org/cssom-view/#smooth-scroll
        // A smooth scroll follows a user-agent-defined timing function.
        ScrollAnimationKind::SmoothScroll => ease_in_out(progress),
    };

    ScrollSample {
        offset: ScrollOffset {
            x: (f64::from(start.x) + f64::from(destination.x - start.x) * eased_progress) as f32,
            y: (f64::from(start.y) + f64::from(destination.y - start.y) * eased_progress) as f32,
        },
        complete: false,
    }
}

fn momentum_frames_for_distance(distance: f64) -> f64 {
    let frames = (-(1.0 - distance * (1.0 - 1.0 / MOMENTUM_DISTANCE_SHARE_PER_FRAME)).ln()
        / MOMENTUM_DISTANCE_SHARE_PER_FRAME.ln())
    .ceil();
    frames.min(MAXIMUM_MOMENTUM_DURATION_IN_SECONDS / MOMENTUM_FRAME_DURATION_IN_SECONDS)
}

/// The ease-in-out curve WebKit uses for programmatic smooth scrolling, cubic-bezier(0.42, 0, 0.58, 1).
// https://drafts.csswg.org/css-easing/#cubic-bezier-algo
fn ease_in_out(progress: f64) -> f64 {
    const X1: f64 = 0.42;
    const Y1: f64 = 0.0;
    const X2: f64 = 0.58;
    const Y2: f64 = 1.0;

    let bezier =
        |t: f64, p1: f64, p2: f64| 3.0 * (1.0 - t) * (1.0 - t) * t * p1 + 3.0 * (1.0 - t) * t * t * p2 + t * t * t;
    let bezier_derivative = |t: f64, p1: f64, p2: f64| {
        3.0 * (1.0 - t) * (1.0 - t) * p1 + 6.0 * (1.0 - t) * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
    };

    // Find the curve parameter whose horizontal position is the progress: a few Newton steps usually land on it, and
    // bisection finishes the job when the slope gets too flat for them.
    let mut t = progress;
    for _ in 0..8 {
        let x = bezier(t, X1, X2) - progress;
        if x.abs() < 1e-7 {
            return bezier(t, Y1, Y2);
        }
        let slope = bezier_derivative(t, X1, X2);
        if slope.abs() < 1e-6 {
            break;
        }
        t -= x / slope;
    }
    let mut low = 0.0;
    let mut high = 1.0;
    while high - low > 1e-7 {
        t = (low + high) / 2.0;
        if bezier(t, X1, X2) < progress {
            low = t;
        } else {
            high = t;
        }
    }
    bezier(t, Y1, Y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: ScrollOffset = ScrollOffset { x: 0.0, y: 0.0 };

    #[test]
    fn smooth_duration_is_capped() {
        let far = ScrollOffset { x: 0.0, y: 100_000.0 };
        assert_eq!(
            duration_in_seconds(ORIGIN, far, 1.0, ScrollAnimationKind::SmoothScroll),
            0.2
        );
    }

    #[test]
    fn smooth_duration_scales_with_distance() {
        let near = ScrollOffset { x: 0.0, y: 50.0 };
        let duration = duration_in_seconds(ORIGIN, near, 1.0, ScrollAnimationKind::SmoothScroll);
        assert!((duration - 0.05).abs() < 1e-12);
    }

    #[test]
    fn device_pixels_are_converted_to_css_pixels() {
        let destination = ScrollOffset { x: 0.0, y: 200.0 };
        let at_one = duration_in_seconds(ORIGIN, destination, 1.0, ScrollAnimationKind::SmoothScroll);
        let at_two = duration_in_seconds(ORIGIN, destination, 2.0, ScrollAnimationKind::SmoothScroll);
        assert!(at_two < at_one);
    }

    #[test]
    fn zero_duration_completes_immediately() {
        let destination = ScrollOffset { x: 3.0, y: 4.0 };
        let result = sample(ORIGIN, destination, 0.0, 0.0, ScrollAnimationKind::SmoothScroll);
        assert_eq!(
            result,
            ScrollSample {
                offset: destination,
                complete: true
            }
        );
    }

    #[test]
    fn smooth_scroll_hits_endpoints_and_midpoint() {
        let destination = ScrollOffset { x: 0.0, y: 100.0 };
        let duration = 0.2;
        let start_sample = sample(ORIGIN, destination, duration, 0.0, ScrollAnimationKind::SmoothScroll);
        assert_eq!(start_sample.offset, ORIGIN);
        assert!(!start_sample.complete);
        let middle = sample(ORIGIN, destination, duration, 0.1, ScrollAnimationKind::SmoothScroll);
        assert!((middle.offset.y - 50.0).abs() < 1e-3);
        let end = sample(
            ORIGIN,
            destination,
            duration,
            duration,
            ScrollAnimationKind::SmoothScroll,
        );
        assert_eq!(
            end,
            ScrollSample {
                offset: destination,
                complete: true
            }
        );
    }

    #[test]
    fn momentum_duration_is_capped_at_the_maximum() {
        let far = ScrollOffset { x: 0.0, y: 1.0e13 };
        let duration = duration_in_seconds(ORIGIN, far, 1.0, ScrollAnimationKind::Momentum);
        assert!((duration - MAXIMUM_MOMENTUM_DURATION_IN_SECONDS).abs() < 1e-9);
    }

    #[test]
    fn momentum_moves_a_fixed_share_per_frame() {
        let destination = ScrollOffset { x: 0.0, y: 500.0 };
        let duration = duration_in_seconds(ORIGIN, destination, 1.0, ScrollAnimationKind::Momentum);
        let half = sample(
            ORIGIN,
            destination,
            duration,
            duration / 2.0,
            ScrollAnimationKind::Momentum,
        );
        assert!(half.offset.y > 0.0 && half.offset.y < 500.0);
        assert!(!half.complete);
    }

    #[test]
    fn unknown_kind_is_a_smooth_scroll() {
        assert_eq!(ScrollAnimationKind::from_u8(0), ScrollAnimationKind::SmoothScroll);
        assert_eq!(ScrollAnimationKind::from_u8(1), ScrollAnimationKind::Momentum);
        assert_eq!(ScrollAnimationKind::from_u8(7), ScrollAnimationKind::SmoothScroll);
    }
}

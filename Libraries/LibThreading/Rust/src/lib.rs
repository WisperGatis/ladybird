/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Thread state transitions behind Libraries/LibThreading/Thread.cpp. The C++ side still owns the pthread, the action
// function and the atomic state word. It asks this crate which state comes next, then performs a compare-exchange and
// retries if another thread changed the state first.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod thread_state;

use thread_state::ThreadState;

/// Returns true if the state is anything other than Startable. An unknown value returns false.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_threading_state_is_started(state: u8) -> bool {
    ThreadState::from_raw(state).is_some_and(ThreadState::is_started)
}

/// Returns true if the thread must still be joined, meaning it is Running or Exited and not detached.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_threading_state_needs_to_be_joined(state: u8) -> bool {
    ThreadState::from_raw(state).is_some_and(ThreadState::needs_to_be_joined)
}

/// Returns true once the thread has finished, whether it was joined, exited undetached or exited detached.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_threading_state_has_exited(state: u8) -> bool {
    ThreadState::from_raw(state).is_some_and(ThreadState::has_exited)
}

/// Computes the state after `detach()`, which is only allowed from Running. Writes the new state to `next` and returns
/// true, or returns false if the transition is not allowed.
///
/// # Safety
/// `next` must be null or valid for a one-byte write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_threading_state_after_detach(state: u8, next: *mut u8) -> bool {
    unsafe { write_next(ThreadState::from_raw(state).and_then(ThreadState::after_detach), next) }
}

/// Computes the state after the thread's action function returns. Running becomes Exited and Detached becomes
/// DetachedExited. Writes the new state to `next` and returns true, or returns false if the transition is not allowed.
///
/// # Safety
/// `next` must be null or valid for a one-byte write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_threading_state_after_exit(state: u8, next: *mut u8) -> bool {
    unsafe { write_next(ThreadState::from_raw(state).and_then(ThreadState::after_exit), next) }
}

/// # Safety
/// `next` must be null or valid for a one-byte write.
unsafe fn write_next(state: Option<ThreadState>, next: *mut u8) -> bool {
    match state {
        Some(state) if !next.is_null() => {
            unsafe { next.write(state as u8) };
            true
        }
        _ => false,
    }
}

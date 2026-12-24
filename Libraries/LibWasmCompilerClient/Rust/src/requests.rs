/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

enum Pending {
    Waiting,
    // The pointer is owned by C++ until a waiter takes it or the requests object is dropped.
    Completed(*mut c_void),
}

struct State {
    closed: bool,
    pending: HashMap<u64, Pending>,
}

pub struct WasmCompilerRequests {
    state: Mutex<State>,
    condition: Condvar,
    delete_result: unsafe extern "C" fn(*mut c_void),
}

// SAFETY: The stored pointers are never dereferenced here. They are only moved between threads under the state mutex,
// and each one is freed exactly once: by the waiter that takes it, or by delete_result when the object is dropped.
unsafe impl Send for WasmCompilerRequests {}
unsafe impl Sync for WasmCompilerRequests {}

impl WasmCompilerRequests {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Drop for WasmCompilerRequests {
    fn drop(&mut self) {
        let delete_result = self.delete_result;
        let state = self.state.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner());
        for pending in state.pending.values() {
            match *pending {
                // SAFETY: A completed result is never taken by anyone else once the object is being dropped.
                Pending::Completed(result) if !result.is_null() => unsafe { delete_result(result) },
                _ => {}
            }
        }
    }
}

/// Creates the request table. `delete_result` frees any result that is still stored when the table is destroyed.
#[unsafe(no_mangle)]
pub extern "C" fn ladybird_wasm_compiler_requests_create(
    delete_result: unsafe extern "C" fn(*mut c_void),
) -> *mut WasmCompilerRequests {
    Box::into_raw(Box::new(WasmCompilerRequests {
        state: Mutex::new(State { closed: false, pending: HashMap::new() }),
        condition: Condvar::new(),
        delete_result,
    }))
}

/// # Safety
/// `requests` must be null or a pointer returned by `ladybird_wasm_compiler_requests_create` that has not been destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_wasm_compiler_requests_destroy(requests: *mut WasmCompilerRequests) {
    if !requests.is_null() {
        // SAFETY: The caller passes a pointer from create, and it is destroyed only once.
        drop(unsafe { Box::from_raw(requests) });
    }
}

/// Registers `request_id` as pending. Returns false if the id is already in use or the table is closed.
///
/// # Safety
/// `requests` must be a live pointer returned by `ladybird_wasm_compiler_requests_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_wasm_compiler_requests_register(
    requests: *const WasmCompilerRequests,
    request_id: u64,
) -> bool {
    let Some(requests) = (unsafe { requests.as_ref() }) else {
        return false;
    };
    let mut state = requests.lock();
    if state.closed || state.pending.contains_key(&request_id) {
        return false;
    }
    state.pending.insert(request_id, Pending::Waiting);
    true
}

/// Stores `result` for a waiting request and wakes its waiter. Returns false, leaving ownership of `result` with the
/// caller, if no request with this id is waiting.
///
/// # Safety
/// `requests` must be a live pointer returned by `ladybird_wasm_compiler_requests_create`. If the call returns true,
/// `result` is owned by the table until a waiter takes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_wasm_compiler_requests_complete(
    requests: *const WasmCompilerRequests,
    request_id: u64,
    result: *mut c_void,
) -> bool {
    let Some(requests) = (unsafe { requests.as_ref() }) else {
        return false;
    };
    let mut state = requests.lock();
    if !matches!(state.pending.get(&request_id), Some(Pending::Waiting)) {
        return false;
    }
    state.pending.insert(request_id, Pending::Completed(result));
    requests.condition.notify_all();
    true
}

/// Marks the table closed and releases every waiting request with an empty result (null). Later registrations fail.
///
/// # Safety
/// `requests` must be a live pointer returned by `ladybird_wasm_compiler_requests_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_wasm_compiler_requests_close(requests: *const WasmCompilerRequests) {
    let Some(requests) = (unsafe { requests.as_ref() }) else {
        return;
    };
    let mut state = requests.lock();
    state.closed = true;
    for pending in state.pending.values_mut() {
        if matches!(pending, Pending::Waiting) {
            *pending = Pending::Completed(ptr::null_mut());
        }
    }
    requests.condition.notify_all();
}

/// Waits up to `timeout_ms` for the result of `request_id`. The request is removed either way. Returns the stored
/// result, which the caller must free, or null on timeout, close or an unknown id.
///
/// # Safety
/// `requests` must be a live pointer returned by `ladybird_wasm_compiler_requests_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ladybird_wasm_compiler_requests_wait(
    requests: *const WasmCompilerRequests,
    request_id: u64,
    timeout_ms: u64,
) -> *mut c_void {
    let Some(requests) = (unsafe { requests.as_ref() }) else {
        return ptr::null_mut();
    };
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut state = requests.lock();
    loop {
        match state.pending.get(&request_id) {
            None => return ptr::null_mut(),
            Some(Pending::Completed(result)) => {
                let result = *result;
                state.pending.remove(&request_id);
                return result;
            }
            Some(Pending::Waiting) => {}
        }

        let now = Instant::now();
        if now >= deadline {
            state.pending.remove(&request_id);
            return ptr::null_mut();
        }
        let (guard, _) = requests
            .condition
            .wait_timeout(state, deadline - now)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state = guard;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    static DELETED: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn ignore_delete(_: *mut c_void) {}

    unsafe extern "C" fn count_delete(_: *mut c_void) {
        DELETED.fetch_add(1, Ordering::SeqCst);
    }

    fn fake_result(value: usize) -> *mut c_void {
        value as *mut c_void
    }

    #[test]
    fn round_trip_returns_the_completed_result() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 1));
            assert!(ladybird_wasm_compiler_requests_complete(requests, 1, fake_result(7)));
            assert_eq!(ladybird_wasm_compiler_requests_wait(requests, 1, 1000), fake_result(7));
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn register_rejects_a_duplicate_id() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 1));
            assert!(!ladybird_wasm_compiler_requests_register(requests, 1));
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn complete_without_a_waiting_request_leaves_ownership_with_the_caller() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        unsafe {
            assert!(!ladybird_wasm_compiler_requests_complete(requests, 9, fake_result(1)));
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn timeout_removes_the_request_so_a_late_result_is_refused() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 2));
            assert!(ladybird_wasm_compiler_requests_wait(requests, 2, 0).is_null());
            assert!(!ladybird_wasm_compiler_requests_complete(requests, 2, fake_result(3)));
            assert!(ladybird_wasm_compiler_requests_wait(requests, 2, 0).is_null());
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn close_releases_waiters_and_refuses_new_requests() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        let address = requests as usize;
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 3));
            let waiter = thread::spawn(move || {
                let requests = address as *const WasmCompilerRequests;
                ladybird_wasm_compiler_requests_wait(requests, 3, 5000) as usize
            });
            ladybird_wasm_compiler_requests_close(requests);
            assert_eq!(waiter.join().unwrap(), 0);
            assert!(!ladybird_wasm_compiler_requests_register(requests, 4));
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn completion_on_another_thread_wakes_the_waiter() {
        let requests = ladybird_wasm_compiler_requests_create(ignore_delete);
        let address = requests as usize;
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 5));
            let completer = thread::spawn(move || {
                let requests = address as *const WasmCompilerRequests;
                assert!(ladybird_wasm_compiler_requests_complete(requests, 5, fake_result(5)));
            });
            assert_eq!(ladybird_wasm_compiler_requests_wait(requests, 5, 5000), fake_result(5));
            completer.join().unwrap();
            ladybird_wasm_compiler_requests_destroy(requests);
        }
    }

    #[test]
    fn dropping_the_table_frees_results_nobody_took() {
        let requests = ladybird_wasm_compiler_requests_create(count_delete);
        let before = DELETED.load(Ordering::SeqCst);
        unsafe {
            assert!(ladybird_wasm_compiler_requests_register(requests, 6));
            assert!(ladybird_wasm_compiler_requests_complete(requests, 6, fake_result(9)));
            ladybird_wasm_compiler_requests_destroy(requests);
        }
        assert_eq!(DELETED.load(Ordering::SeqCst), before + 1);
    }
}

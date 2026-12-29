/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Request bookkeeping for Libraries/LibWasmCompilerClient/Client.cpp. The IPC transport and the result buffers stay in
// C++; this crate only tracks which requests are pending and hands each result to exactly one waiter.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod requests;

pub use requests::*;

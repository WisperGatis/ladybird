/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Span normalization for Syntax::Document::set_spans (Libraries/LibSyntax/Document.cpp). The C++ class keeps its
// public API and sorts the spans itself before calling into this crate, so the merge order is unchanged.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

mod spans;

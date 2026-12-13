/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Declarations for the subset of SQLite's C API used by LibDatabase. The library itself is linked by
//! the C++ build, after this crate, so these symbols resolve at final link time.

use std::ffi::{c_char, c_int, c_void};
use std::ptr;

pub enum Connection {}
pub enum Statement {}

pub const SQLITE_OK: c_int = 0;
pub const SQLITE_MISUSE: c_int = 21;
pub const SQLITE_RANGE: c_int = 25;

pub const SQLITE_NULL: c_int = 5;

pub const SQLITE_UTF8: u8 = 1;

// SQLITE_STMTSTATUS_REPREPARE: incremented each time SQLite recompiles a statement after a schema change.
pub const SQLITE_STMTSTATUS_REPREPARE: c_int = 5;

// SQLITE_TRANSIENT: tells SQLite to copy bound data before the call returns.
pub const TRANSIENT: *const c_void = ptr::without_provenance(usize::MAX);

#[link(name = "sqlite3")]
unsafe extern "C" {
    pub fn sqlite3_open(filename: *const c_char, connection: *mut *mut Connection) -> c_int;
    pub fn sqlite3_close(connection: *mut Connection) -> c_int;
    pub fn sqlite3_exec(
        connection: *mut Connection,
        sql: *const c_char,
        callback: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        argument: *mut c_void,
        error: *mut *mut c_char,
    ) -> c_int;
    pub fn sqlite3_errmsg(connection: *mut Connection) -> *const c_char;
    pub fn sqlite3_errstr(code: c_int) -> *const c_char;
    pub fn sqlite3_interrupt(connection: *mut Connection);
    pub fn sqlite3_busy_timeout(connection: *mut Connection, milliseconds: c_int) -> c_int;

    pub fn sqlite3_prepare_v2(
        connection: *mut Connection,
        sql: *const c_char,
        length: c_int,
        statement: *mut *mut Statement,
        tail: *mut *const c_char,
    ) -> c_int;
    pub fn sqlite3_finalize(statement: *mut Statement) -> c_int;
    pub fn sqlite3_step(statement: *mut Statement) -> c_int;
    pub fn sqlite3_reset(statement: *mut Statement) -> c_int;
    pub fn sqlite3_stmt_status(statement: *mut Statement, operation: c_int, reset: c_int) -> c_int;

    pub fn sqlite3_bind_parameter_count(statement: *mut Statement) -> c_int;
    pub fn sqlite3_bind_parameter_index(statement: *mut Statement, name: *const c_char) -> c_int;
    pub fn sqlite3_bind_parameter_name(statement: *mut Statement, index: c_int) -> *const c_char;
    pub fn sqlite3_bind_null(statement: *mut Statement, index: c_int) -> c_int;
    pub fn sqlite3_bind_int64(statement: *mut Statement, index: c_int, value: i64) -> c_int;
    pub fn sqlite3_bind_double(statement: *mut Statement, index: c_int, value: f64) -> c_int;
    pub fn sqlite3_bind_text64(
        statement: *mut Statement,
        index: c_int,
        text: *const c_char,
        length: u64,
        destructor: *const c_void,
        encoding: u8,
    ) -> c_int;
    pub fn sqlite3_bind_blob64(
        statement: *mut Statement,
        index: c_int,
        blob: *const c_void,
        length: u64,
        destructor: *const c_void,
    ) -> c_int;
    pub fn sqlite3_clear_bindings(statement: *mut Statement) -> c_int;

    pub fn sqlite3_column_count(statement: *mut Statement) -> c_int;
    pub fn sqlite3_column_name(statement: *mut Statement, column: c_int) -> *const c_char;
    pub fn sqlite3_column_type(statement: *mut Statement, column: c_int) -> c_int;
    pub fn sqlite3_column_int64(statement: *mut Statement, column: c_int) -> i64;
    pub fn sqlite3_column_double(statement: *mut Statement, column: c_int) -> f64;
    pub fn sqlite3_column_text(statement: *mut Statement, column: c_int) -> *const u8;
    pub fn sqlite3_column_blob(statement: *mut Statement, column: c_int) -> *const c_void;
    pub fn sqlite3_column_bytes(statement: *mut Statement, column: c_int) -> c_int;
}

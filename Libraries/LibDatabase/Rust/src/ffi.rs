/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI consumed by Libraries/LibDatabase/Database.cpp. Every function is panic-free: invalid
//! handles and statement ids produce SQLite error codes instead of unwinding across the boundary.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use crate::database::{RustDatabase, code_of};
use crate::sqlite::{self, Statement};

// SAFETY: Callers pass a pointer and length describing a live byte range, or a null pointer with length 0.
unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(data, length) }
}

// Returns the statement handle for `id`, or null when the database or the statement id is invalid.
unsafe fn statement_handle(database: *mut RustDatabase, id: usize) -> *mut Statement {
    match unsafe { database.as_ref() }.map(|database| database.statement(id)) {
        Some(Ok(handle)) => handle,
        _ => ptr::null_mut(),
    }
}

/// Opens (or creates) the SQLite database at the NUL-terminated `path`. On success, writes the new handle to `out`.
///
/// # Safety
/// `path` must be a valid NUL-terminated string, and `out` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_open(path: *const c_char, out: *mut *mut RustDatabase) -> c_int {
    if path.is_null() || out.is_null() {
        return sqlite::SQLITE_MISUSE;
    }
    let path = unsafe { CStr::from_ptr(path) };
    match RustDatabase::open(path) {
        Ok(database) => {
            unsafe { *out = Box::into_raw(Box::new(database)) };
            sqlite::SQLITE_OK
        }
        Err(code) => code,
    }
}

/// Closes the database and finalizes its statements.
///
/// # Safety
/// `database` must be null or a handle returned by `libdatabase_open` that has not been closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_close(database: *mut RustDatabase) {
    if !database.is_null() {
        drop(unsafe { Box::from_raw(database) });
    }
}

/// Returns SQLite's most recent error message for the connection. The pointer is valid until the next SQLite call.
///
/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_errmsg(database: *mut RustDatabase) -> *const c_char {
    match unsafe { database.as_ref() } {
        Some(database) => unsafe { sqlite::sqlite3_errmsg(database.connection()) },
        None => c"unknown database error".as_ptr(),
    }
}

/// Returns the static description of an SQLite result code.
///
/// # Safety
/// The returned pointer refers to static storage and must not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_errstr(code: c_int) -> *const c_char {
    unsafe { sqlite::sqlite3_errstr(code) }
}

/// Runs `length` bytes of SQL that may contain several statements.
///
/// # Safety
/// `database` must be a live handle, and `sql` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_exec(database: *mut RustDatabase, sql: *const u8, length: usize) -> c_int {
    let Some(database) = (unsafe { database.as_ref() }) else {
        return sqlite::SQLITE_MISUSE;
    };
    match database.exec(unsafe { bytes(sql, length) }) {
        Ok(()) => sqlite::SQLITE_OK,
        Err(code) => code,
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_busy_timeout(database: *mut RustDatabase, milliseconds: c_int) -> c_int {
    match unsafe { database.as_ref() } {
        Some(database) => unsafe { sqlite::sqlite3_busy_timeout(database.connection(), milliseconds) },
        None => sqlite::SQLITE_MISUSE,
    }
}

/// Interrupts a running statement. SQLite permits calling this from another thread.
///
/// # Safety
/// `database` must be a live handle that stays alive until this call returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_interrupt(database: *mut RustDatabase) {
    if let Some(database) = unsafe { database.as_ref() } {
        unsafe { sqlite::sqlite3_interrupt(database.connection()) };
    }
}

/// Compiles `length` bytes of SQL and writes the new statement id to `out_id`.
///
/// # Safety
/// `database` must be a live handle, `sql` must be valid for `length` bytes, and `out_id` must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_prepare(
    database: *mut RustDatabase,
    sql: *const u8,
    length: usize,
    out_id: *mut usize,
) -> c_int {
    let Some(database) = (unsafe { database.as_mut() }) else {
        return sqlite::SQLITE_MISUSE;
    };
    if out_id.is_null() {
        return sqlite::SQLITE_MISUSE;
    }
    match database.prepare(unsafe { bytes(sql, length) }) {
        Ok(id) => {
            unsafe { *out_id = id };
            sqlite::SQLITE_OK
        }
        Err(code) => code,
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_parameter_count(database: *mut RustDatabase, id: usize) -> c_int {
    match unsafe { database.as_ref() } {
        Some(database) => code_of(database.parameter_count(id)),
        None => 0,
    }
}

/// Returns the 1-based index of the named placeholder (without the leading colon), or 0 when it does not exist.
///
/// # Safety
/// `database` must be a live handle, and `name` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_parameter_index(
    database: *mut RustDatabase,
    id: usize,
    name: *const u8,
    length: usize,
) -> c_int {
    match unsafe { database.as_ref() } {
        Some(database) => code_of(database.parameter_index(id, unsafe { bytes(name, length) })),
        None => 0,
    }
}

/// Returns the 1-based index of the first unbound placeholder, or 0 when every placeholder is bound.
///
/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_first_unbound_parameter(database: *mut RustDatabase, id: usize) -> c_int {
    match unsafe { database.as_ref() } {
        Some(database) => code_of(database.first_unbound_parameter(id)),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// Returns the placeholder text at a 1-based index, such as ":name", for diagnostics.
///
/// # Safety
/// `database` must be a live handle. The returned pointer is valid until the next SQLite call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_parameter_name(
    database: *mut RustDatabase,
    id: usize,
    index: c_int,
) -> *const c_char {
    match unsafe { database.as_ref() }.map(|database| database.parameter_name(id, index)) {
        Some(Ok(name)) => name,
        _ => ptr::null(),
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_bind_null(database: *mut RustDatabase, id: usize, index: c_int) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(database.bind_null(id, index).map(|()| sqlite::SQLITE_OK)),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_bind_i64(
    database: *mut RustDatabase,
    id: usize,
    index: c_int,
    value: i64,
) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(database.bind_i64(id, index, value).map(|()| sqlite::SQLITE_OK)),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_bind_f64(
    database: *mut RustDatabase,
    id: usize,
    index: c_int,
    value: f64,
) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(database.bind_f64(id, index, value).map(|()| sqlite::SQLITE_OK)),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// Binds UTF-8 text. SQLite copies the bytes.
///
/// # Safety
/// `database` must be a live handle, and `text` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_bind_text(
    database: *mut RustDatabase,
    id: usize,
    index: c_int,
    text: *const u8,
    length: usize,
) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(
            database
                .bind_text(id, index, unsafe { bytes(text, length) })
                .map(|()| sqlite::SQLITE_OK),
        ),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// Binds a BLOB. SQLite copies the bytes.
///
/// # Safety
/// `database` must be a live handle, and `blob` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_bind_blob(
    database: *mut RustDatabase,
    id: usize,
    index: c_int,
    blob: *const u8,
    length: usize,
) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(
            database
                .bind_blob(id, index, unsafe { bytes(blob, length) })
                .map(|()| sqlite::SQLITE_OK),
        ),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_clear_bindings(database: *mut RustDatabase, id: usize) -> c_int {
    match unsafe { database.as_mut() } {
        Some(database) => code_of(database.clear_bindings(id)),
        None => sqlite::SQLITE_MISUSE,
    }
}

/// Advances the statement one step. Returns `sqlite::ROW`, `sqlite::DONE`, or an error code.
///
/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_step(database: *mut RustDatabase, id: usize) -> c_int {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return sqlite::SQLITE_MISUSE;
    }
    unsafe { sqlite::sqlite3_step(handle) }
}

/// Resets the statement so it can run again. Returns the error code of the most recent step, if any.
///
/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_reset(database: *mut RustDatabase, id: usize) -> c_int {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return sqlite::SQLITE_MISUSE;
    }
    unsafe { sqlite::sqlite3_reset(handle) }
}

/// Returns how many times SQLite has recompiled the statement, so callers can detect stale caches.
///
/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_reprepare_count(database: *mut RustDatabase, id: usize) -> c_int {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return -1;
    }
    unsafe { sqlite::sqlite3_stmt_status(handle, sqlite::SQLITE_STMTSTATUS_REPREPARE, 0) }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_count(database: *mut RustDatabase, id: usize) -> c_int {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return 0;
    }
    unsafe { sqlite::sqlite3_column_count(handle) }
}

/// Returns the column name, or null if the column has none.
///
/// # Safety
/// `database` must be a live handle. The returned pointer is valid until the next SQLite call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_name(
    database: *mut RustDatabase,
    id: usize,
    column: c_int,
) -> *const c_char {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return ptr::null();
    }
    unsafe { sqlite::sqlite3_column_name(handle, column) }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_type(database: *mut RustDatabase, id: usize, column: c_int) -> c_int {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return sqlite::SQLITE_NULL;
    }
    unsafe { sqlite::sqlite3_column_type(handle, column) }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_i64(database: *mut RustDatabase, id: usize, column: c_int) -> i64 {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return 0;
    }
    unsafe { sqlite::sqlite3_column_int64(handle, column) }
}

/// # Safety
/// `database` must be a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_f64(database: *mut RustDatabase, id: usize, column: c_int) -> f64 {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() {
        return 0.0;
    }
    unsafe { sqlite::sqlite3_column_double(handle, column) }
}

/// Returns the TEXT value and writes its byte length to `out_length`. Call this before reading the length.
///
/// # Safety
/// `database` must be a live handle, and `out_length` must be valid for writes. The pointer is valid until the next SQLite call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_text(
    database: *mut RustDatabase,
    id: usize,
    column: c_int,
    out_length: *mut usize,
) -> *const u8 {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() || out_length.is_null() {
        return ptr::null();
    }
    let text = unsafe { sqlite::sqlite3_column_text(handle, column) };
    // sqlite3_column_bytes() must follow the accessor, or it can report a converted length.
    let length = unsafe { sqlite::sqlite3_column_bytes(handle, column) };
    unsafe { *out_length = usize::try_from(length).unwrap_or(0) };
    text
}

/// Returns the BLOB value and writes its byte length to `out_length`. Call this before reading the length.
///
/// # Safety
/// `database` must be a live handle, and `out_length` must be valid for writes. The pointer is valid until the next SQLite call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libdatabase_column_blob(
    database: *mut RustDatabase,
    id: usize,
    column: c_int,
    out_length: *mut usize,
) -> *const c_void {
    let handle = unsafe { statement_handle(database, id) };
    if handle.is_null() || out_length.is_null() {
        return ptr::null();
    }
    let blob = unsafe { sqlite::sqlite3_column_blob(handle, column) };
    let length = unsafe { sqlite::sqlite3_column_bytes(handle, column) };
    unsafe { *out_length = usize::try_from(length).unwrap_or(0) };
    blob
}

/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Owns one SQLite connection and every prepared statement created on it. Statements are addressed by
//! index, and the bound-parameter bookkeeping that the C++ side used to keep lives here.

use std::ffi::{CStr, CString, c_char, c_int};
use std::ptr;

use crate::sqlite::{self, Connection, Statement};

pub struct RustDatabase {
    connection: *mut Connection,
    statements: Vec<PreparedStatement>,
}

struct PreparedStatement {
    handle: *mut Statement,
    bound: Vec<bool>,
}

// Used in place of a null pointer for empty payloads, because SQLite binds a null pointer as NULL.
static EMPTY_PAYLOAD: [u8; 1] = [0];

impl RustDatabase {
    pub fn open(path: &CStr) -> Result<Self, c_int> {
        let mut connection = ptr::null_mut();
        let code = unsafe { sqlite::sqlite3_open(path.as_ptr(), &raw mut connection) };
        if code != sqlite::SQLITE_OK {
            if !connection.is_null() {
                unsafe { sqlite::sqlite3_close(connection) };
            }
            return Err(code);
        }
        Ok(Self {
            connection,
            statements: Vec::new(),
        })
    }

    pub fn connection(&self) -> *mut Connection {
        self.connection
    }

    pub fn exec(&self, sql: &[u8]) -> Result<(), c_int> {
        // sqlite3_exec() requires a NUL-terminated string. An embedded NUL is a caller error.
        let sql = CString::new(sql).map_err(|_| sqlite::SQLITE_MISUSE)?;
        let code =
            unsafe { sqlite::sqlite3_exec(self.connection, sql.as_ptr(), None, ptr::null_mut(), ptr::null_mut()) };
        if code == sqlite::SQLITE_OK { Ok(()) } else { Err(code) }
    }

    pub fn prepare(&mut self, sql: &[u8]) -> Result<usize, c_int> {
        let length = c_int::try_from(sql.len()).map_err(|_| sqlite::SQLITE_RANGE)?;
        let mut handle = ptr::null_mut();
        let code = unsafe {
            sqlite::sqlite3_prepare_v2(
                self.connection,
                sql.as_ptr().cast::<c_char>(),
                length,
                &raw mut handle,
                ptr::null_mut(),
            )
        };
        if code != sqlite::SQLITE_OK {
            return Err(code);
        }
        // Empty or comment-only SQL compiles to no statement. Callers always expect one, so report it.
        if handle.is_null() {
            return Err(sqlite::SQLITE_MISUSE);
        }

        let count = unsafe { sqlite::sqlite3_bind_parameter_count(handle) };
        let parameter_count = usize::try_from(count).unwrap_or(0);
        self.statements.push(PreparedStatement {
            handle,
            bound: vec![false; parameter_count],
        });
        Ok(self.statements.len() - 1)
    }

    pub fn statement(&self, id: usize) -> Result<*mut Statement, c_int> {
        self.statements
            .get(id)
            .map(|statement| statement.handle)
            .ok_or(sqlite::SQLITE_MISUSE)
    }

    pub fn parameter_count(&self, id: usize) -> Result<c_int, c_int> {
        let handle = self.statement(id)?;
        Ok(unsafe { sqlite::sqlite3_bind_parameter_count(handle) })
    }

    // Returns the 1-based index of the placeholder, or 0 when no placeholder has that name.
    pub fn parameter_index(&self, id: usize, name: &[u8]) -> Result<c_int, c_int> {
        let handle = self.statement(id)?;
        // The placeholder is resolved as a C string, so a name with an embedded NUL matches nothing.
        let Ok(placeholder) = CString::new([b":", name].concat()) else {
            return Ok(0);
        };
        Ok(unsafe { sqlite::sqlite3_bind_parameter_index(handle, placeholder.as_ptr()) })
    }

    pub fn parameter_name(&self, id: usize, index: c_int) -> Result<*const c_char, c_int> {
        let handle = self.statement(id)?;
        Ok(unsafe { sqlite::sqlite3_bind_parameter_name(handle, index) })
    }

    // Returns the 1-based index of the first placeholder that has not been bound, or 0 when all are bound.
    pub fn first_unbound_parameter(&self, id: usize) -> Result<c_int, c_int> {
        let statement = self.statements.get(id).ok_or(sqlite::SQLITE_MISUSE)?;
        let index = statement.bound.iter().position(|bound| !bound);
        Ok(index.map_or(0, |index| c_int::try_from(index + 1).unwrap_or(c_int::MAX)))
    }

    // Runs `bind` for placeholder `index` (1-based). The placeholder counts as bound only if SQLite accepts it.
    pub fn bind_with(
        &mut self,
        id: usize,
        index: c_int,
        bind: impl FnOnce(*mut Statement, c_int) -> c_int,
    ) -> Result<(), c_int> {
        let statement = self.statements.get_mut(id).ok_or(sqlite::SQLITE_MISUSE)?;
        let slot = usize::try_from(index)
            .ok()
            .and_then(|index| index.checked_sub(1))
            .filter(|slot| *slot < statement.bound.len())
            .ok_or(sqlite::SQLITE_RANGE)?;

        let code = bind(statement.handle, index);
        if code != sqlite::SQLITE_OK {
            return Err(code);
        }
        statement.bound[slot] = true;
        Ok(())
    }

    pub fn bind_null(&mut self, id: usize, index: c_int) -> Result<(), c_int> {
        self.bind_with(id, index, |statement, index| unsafe {
            sqlite::sqlite3_bind_null(statement, index)
        })
    }

    pub fn bind_i64(&mut self, id: usize, index: c_int, value: i64) -> Result<(), c_int> {
        self.bind_with(id, index, |statement, index| unsafe {
            sqlite::sqlite3_bind_int64(statement, index, value)
        })
    }

    pub fn bind_f64(&mut self, id: usize, index: c_int, value: f64) -> Result<(), c_int> {
        self.bind_with(id, index, |statement, index| unsafe {
            sqlite::sqlite3_bind_double(statement, index, value)
        })
    }

    pub fn bind_text(&mut self, id: usize, index: c_int, text: &[u8]) -> Result<(), c_int> {
        let data = if text.is_empty() {
            EMPTY_PAYLOAD.as_ptr()
        } else {
            text.as_ptr()
        };
        let length = text.len() as u64;
        self.bind_with(id, index, |statement, index| unsafe {
            sqlite::sqlite3_bind_text64(
                statement,
                index,
                data.cast::<c_char>(),
                length,
                sqlite::TRANSIENT,
                sqlite::SQLITE_UTF8,
            )
        })
    }

    pub fn bind_blob(&mut self, id: usize, index: c_int, blob: &[u8]) -> Result<(), c_int> {
        let data = if blob.is_empty() {
            EMPTY_PAYLOAD.as_ptr()
        } else {
            blob.as_ptr()
        };
        let length = blob.len() as u64;
        self.bind_with(id, index, |statement, index| unsafe {
            sqlite::sqlite3_bind_blob64(statement, index, data.cast(), length, sqlite::TRANSIENT)
        })
    }

    // Returns the SQLite result code. Also forgets every binding, so the statement can be bound again.
    pub fn clear_bindings(&mut self, id: usize) -> Result<c_int, c_int> {
        let statement = self.statements.get_mut(id).ok_or(sqlite::SQLITE_MISUSE)?;
        let code = unsafe { sqlite::sqlite3_clear_bindings(statement.handle) };
        statement.bound.fill(false);
        Ok(code)
    }
}

impl Drop for RustDatabase {
    fn drop(&mut self) {
        for statement in &self.statements {
            unsafe { sqlite::sqlite3_finalize(statement.handle) };
        }
        unsafe { sqlite::sqlite3_close(self.connection) };
    }
}

// Lets the FFI layer return SQLite result codes for lookups that can fail with a code of their own.
pub fn code_of(result: Result<c_int, c_int>) -> c_int {
    result.unwrap_or_else(|code| code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_memory() -> RustDatabase {
        RustDatabase::open(c":memory:").expect("open in-memory database")
    }

    #[test]
    fn bind_step_and_read_back() {
        let mut database = open_memory();
        database
            .exec(b"CREATE TABLE Items (name TEXT, size INTEGER, data BLOB);")
            .unwrap();

        let insert = database
            .prepare(b"INSERT INTO Items (name, size, data) VALUES (:name, :size, :data);")
            .unwrap();
        assert_eq!(database.parameter_count(insert).unwrap(), 3);
        assert_eq!(database.first_unbound_parameter(insert).unwrap(), 1);

        let name = database.parameter_index(insert, b"name").unwrap();
        let size = database.parameter_index(insert, b"size").unwrap();
        let data = database.parameter_index(insert, b"data").unwrap();
        assert_eq!(database.parameter_index(insert, b"missing").unwrap(), 0);

        database.bind_text(insert, name, b"alpha").unwrap();
        database.bind_i64(insert, size, 42).unwrap();
        database.bind_blob(insert, data, &[]).unwrap();
        assert_eq!(database.first_unbound_parameter(insert).unwrap(), 0);

        assert_eq!(
            unsafe { sqlite::sqlite3_step(database.statement(insert).unwrap()) },
            101
        );
        assert_eq!(
            unsafe { sqlite::sqlite3_reset(database.statement(insert).unwrap()) },
            sqlite::SQLITE_OK
        );
        database.clear_bindings(insert).unwrap();
        assert_eq!(database.first_unbound_parameter(insert).unwrap(), 1);
    }

    #[test]
    fn out_of_range_and_unknown_ids_are_errors() {
        let mut database = open_memory();
        assert_eq!(database.bind_i64(7, 1, 0), Err(sqlite::SQLITE_MISUSE));
        let select = database.prepare(b"SELECT 1 WHERE 0 = :zero;").unwrap();
        assert_eq!(database.bind_i64(select, 2, 0), Err(sqlite::SQLITE_RANGE));
        assert_eq!(database.bind_i64(select, 0, 0), Err(sqlite::SQLITE_RANGE));
    }

    #[test]
    fn prepare_reports_sql_errors_and_empty_sql() {
        let mut database = open_memory();
        assert!(database.prepare(b"SELEC nope;").is_err());
        assert_eq!(database.prepare(b""), Err(sqlite::SQLITE_MISUSE));
        assert!(database.exec(b"CREATE TABLE a (x); CREATE TABLE b (y);").is_ok());
        assert!(database.exec(b"NOT SQL").is_err());
        assert_eq!(database.exec(b"bad\0nul"), Err(sqlite::SQLITE_MISUSE));
    }

    #[test]
    fn unknown_parameter_name_with_nul_is_not_found() {
        let mut database = open_memory();
        let statement = database.prepare(b"SELECT :a;").unwrap();
        assert_eq!(database.parameter_index(statement, b"a\0b").unwrap(), 0);
    }
}

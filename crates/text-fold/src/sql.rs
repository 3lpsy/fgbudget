// SQLite's C interface: the one module of this crate that needs unsafe code.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_int, c_uchar};

use libsqlite3_sys as ffi;
use sea_orm::sqlx::Error;
use sea_orm::sqlx::sqlite::SqliteConnection;

use crate::fold;

/// The fold's name in SQL: `fgb_fold(text)`, NULL for NULL.
pub const FOLD_FUNCTION: &str = "fgb_fold";
const NAME: &CStr = c"fgb_fold";
const UTF8: c_uchar = ffi::SQLITE_UTF8 as c_uchar;

/// Registers `fgb_fold` on this connection. It reads nothing but its argument, so SQLite may
/// call it anywhere, a view or an index of a budget file included.
pub async fn register(connection: &mut SqliteConnection) -> Result<(), Error> {
    let mut handle = connection.lock_handle().await?;
    let db = handle.as_raw_handle().as_ptr();
    let flags = ffi::SQLITE_UTF8 | ffi::SQLITE_DETERMINISTIC | ffi::SQLITE_INNOCUOUS;
    // SAFETY: the handle is locked to this call and open; the name is a static C string, and
    // no user data is passed, so there is nothing to free.
    let code = unsafe {
        ffi::sqlite3_create_function_v2(
            db,
            NAME.as_ptr(),
            1,
            flags,
            std::ptr::null_mut(),
            Some(fold_value),
            None,
            None,
            None,
        )
    };
    if code == ffi::SQLITE_OK {
        Ok(())
    } else {
        Err(Error::Protocol(format!(
            "SQLite refused {FOLD_FUNCTION} with code {code}"
        )))
    }
}

/// `fgb_fold(value)`: SQLite calls it with the one argument it was registered for.
unsafe extern "C" fn fold_value(
    context: *mut ffi::sqlite3_context,
    _count: c_int,
    values: *mut *mut ffi::sqlite3_value,
) {
    // SAFETY: SQLite passes one valid value, as registered, for the length of the call.
    let value = unsafe { *values };
    // SAFETY: the context and value are SQLite's, valid for the length of the call.
    if unsafe { ffi::sqlite3_value_type(value) } == ffi::SQLITE_NULL {
        unsafe { ffi::sqlite3_result_null(context) };
        return;
    }
    // SAFETY: text before bytes, as SQLite asks; the text stays valid while nothing else
    // touches the value, and nothing does before the copy below.
    let (start, len) = unsafe {
        let start = ffi::sqlite3_value_text(value);
        (start, ffi::sqlite3_value_bytes(value))
    };
    if start.is_null() {
        // SAFETY: the context is SQLite's; a NULL text of a value that is not NULL is OOM.
        unsafe { ffi::sqlite3_result_error_nomem(context) };
        return;
    }
    // SAFETY: SQLite says `len` bytes start at `start`.
    let bytes = unsafe { std::slice::from_raw_parts(start, usize::try_from(len).unwrap_or(0)) };
    let text = String::from_utf8_lossy(bytes);
    let folded = fold(&text);
    let size = u64::try_from(folded.len()).unwrap_or(u64::MAX);
    // SAFETY: SQLITE_TRANSIENT has SQLite copy the text before this returns.
    unsafe {
        ffi::sqlite3_result_text64(
            context,
            folded.as_ptr().cast(),
            size,
            ffi::SQLITE_TRANSIENT(),
            UTF8,
        );
    }
}

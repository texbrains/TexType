//! The install's registration for the program (Windows): `--register` and `--unregister` (the installer runs them)
//! and the add-ins' state for the main window's add-ins page.

use super::c_string;
use std::ffi::{c_char, CStr};
use std::path::PathBuf;

/// The program's folder.
fn program_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .expect("the program has a folder")
}

fn answer(result: Result<(), String>, error: *mut *mut c_char) -> bool {
    match result {
        Ok(()) => true,
        Err(message) => {
            if !error.is_null() {
                // SAFETY: a writable pointer (the caller's promise)
                unsafe { *error = c_string(&message).into_raw() };
            }
            false
        }
    }
}

/// Registers the add-ins of the program's folder, the fonts and the login entry; false with `*error` (free with
/// `tt_string_free`) when a step failed.
///
/// # Safety
/// `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_install_register(error: *mut *mut c_char) -> bool {
    answer(crate::install::register(&program_dir()), error)
}

/// Registers one host's add-in again (`host`: "Word", "PowerPoint", "WpsWriter" or "WpsPresentation") with the fonts
/// and the login entry; false with `*error` (free with `tt_string_free`) when a step failed.
///
/// # Safety
/// `host` is a NUL-terminated UTF-8 string; `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_install_repair(host: *const c_char, error: *mut *mut c_char) -> bool {
    // SAFETY: a NUL-terminated string (the caller's promise)
    let host = unsafe { CStr::from_ptr(host) }.to_string_lossy();
    answer(crate::install::repair(&program_dir(), &host), error)
}

/// Removes the registration, the fonts, the login entry and the recognition models (the settings stay); false with
/// `*error` (free with `tt_string_free`) when a step failed.
///
/// # Safety
/// `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_install_unregister(error: *mut *mut c_char) -> bool {
    answer(crate::install::unregister(&program_dir()), error)
}

/// The add-ins' state (UTF-8 JSON array: host, bits, registered, loads, file); free with `tt_string_free`.
#[no_mangle]
pub extern "C" fn tt_install_state() -> *mut c_char {
    c_string(&serde_json::to_string(&crate::install::state()).expect("a state serializes"))
        .into_raw()
}

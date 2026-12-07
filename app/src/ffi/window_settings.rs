//! The settings the windows keep through the app (core/settings): each window's layout, in the settings file.

use super::c_string;
use std::ffi::{c_char, CStr};
use std::path::{Path, PathBuf};

/// Whether the windows show Chinese: the language setting, the system's when it follows the system (also when the
/// settings file cannot be read: the windows still open, and the add-ins report the file).
#[no_mangle]
pub extern "C" fn tt_windows_chinese() -> bool {
    let settings = crate::sessions::read_settings().unwrap_or_default();
    crate::sessions::language(&settings) == settings::TextLanguage::Zh
}

/// The settings file the app uses (UTF-8; free with `tt_string_free`).
#[no_mangle]
pub extern "C" fn tt_settings_path() -> *mut c_char {
    c_string(&crate::sessions::settings_path().to_string_lossy()).into_raw()
}

/// A path from C.
///
/// # Safety
/// `path` is a NUL-terminated string.
unsafe fn path_of(path: *const c_char) -> PathBuf {
    // SAFETY: NUL-terminated (above)
    PathBuf::from(
        unsafe { CStr::from_ptr(path) }
            .to_string_lossy()
            .into_owned(),
    )
}

/// A window's layout (its name, "editor") from the settings file at `path`, as JSON (free with `tt_string_free`);
/// null while it has its default layout or the file cannot be read.
///
/// # Safety
/// `path` and `window` are NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tt_layout_read(path: *const c_char, window: *const c_char) -> *mut c_char {
    // SAFETY: NUL-terminated (above)
    let (path, window) = unsafe { (path_of(path), CStr::from_ptr(window).to_string_lossy()) };
    match settings::read(&path) {
        Ok(mut s) => s
            .layouts
            .remove(window.as_ref())
            .map_or(std::ptr::null_mut(), |layout| {
                c_string(&serde_json::to_string(&layout).expect("a layout serializes")).into_raw()
            }),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Keeps a window's layout (JSON, null: the default layout) in the settings file at `path`; false when the layout is
/// no layout or the file cannot be read or written.
///
/// # Safety
/// `path` and `window` are NUL-terminated strings; `layout` is null or one.
#[no_mangle]
pub unsafe extern "C" fn tt_layout_write(
    path: *const c_char,
    window: *const c_char,
    layout: *const c_char,
) -> bool {
    // SAFETY: NUL-terminated or null (above)
    let (path, window) = unsafe {
        (
            path_of(path),
            CStr::from_ptr(window).to_string_lossy().into_owned(),
        )
    };
    let layout = if layout.is_null() {
        None
    } else {
        // SAFETY: NUL-terminated (above)
        match serde_json::from_str::<settings::WindowLayout>(
            &unsafe { CStr::from_ptr(layout) }.to_string_lossy(),
        ) {
            Ok(layout) => Some(layout),
            Err(_) => return false,
        }
    };
    write_layout(&path, window, layout).is_ok()
}

fn write_layout(
    path: &Path,
    window: String,
    layout: Option<settings::WindowLayout>,
) -> Result<(), settings::Error> {
    let mut s = settings::read(path)?;
    match layout {
        Some(layout) => {
            s.layouts.insert(window, layout);
        }
        None => {
            s.layouts.remove(&window);
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| settings::Error::Io(error.to_string()))?;
    }
    settings::write(path, &s)
}

/// The settings (UTF-8 JSON as the settings file holds them, defaults filled in); null with `*error` (free both with
/// `tt_string_free`) when the file cannot be read.
///
/// # Safety
/// `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_settings_read(error: *mut *mut c_char) -> *mut c_char {
    match crate::sessions::read_settings() {
        Ok(settings) => {
            c_string(&serde_json::to_string(&settings).expect("settings serialize")).into_raw()
        }
        Err(message) => {
            if !error.is_null() {
                // SAFETY: a writable pointer (above)
                unsafe { *error = c_string(&message).into_raw() };
            }
            std::ptr::null_mut()
        }
    }
}

/// Writes the settings (UTF-8 JSON in the settings file's form, as `tt_settings_read` gives them); false with
/// `*error` (free with `tt_string_free`) when they are not valid or cannot be written.
///
/// # Safety
/// `json` is a NUL-terminated string; `error` is null or points to a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn tt_settings_write(json: *const c_char, error: *mut *mut c_char) -> bool {
    // SAFETY: NUL-terminated (above)
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    let result = serde_json::from_str::<settings::UserSettings>(&json)
        .map_err(|e| format!("the settings are not readable: {e}"))
        .and_then(|next| crate::sessions::update_settings(|settings| *settings = next).map(drop));
    match result {
        Ok(()) => true,
        Err(message) => {
            if !error.is_null() {
                // SAFETY: a writable pointer (above)
                unsafe { *error = c_string(&message).into_raw() };
            }
            false
        }
    }
}

//! The settings the windows keep through the app (core/settings): each window's layout, in the settings file.

use super::c_string;
use std::ffi::{c_char, CStr};
use std::path::{Path, PathBuf};

/// The settings file the app uses (the app's configuration folder, as the system names it).
fn settings_path() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("APPDATA").expect("Windows sets APPDATA"));
    #[cfg(not(windows))]
    let base = PathBuf::from(std::env::var_os("HOME").expect("the system sets HOME"))
        .join("Library/Application Support");
    base.join(protocol::product::IDENTIFIER)
        .join("settings.json")
}

/// The settings file the app uses (UTF-8; free with `tt_string_free`).
#[no_mangle]
pub extern "C" fn tt_settings_path() -> *mut c_char {
    c_string(&settings_path().to_string_lossy()).into_raw()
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

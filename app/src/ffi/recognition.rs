//! Recognition for the program's main window: the models' state, their download (with progress) and install from a
//! pack file or removal, recognising an image into rows, and the device after a settings change. Answers that take
//! time come back through the functions the program hands over, on the app's threads.

use super::c_string;
use super::program::runtime;
use super::rows::text_of;
use crate::recognition;
use mathcraft::service::{DownloadCancel, ServiceError};
use std::ffi::{c_char, c_void};
use std::ptr;
use std::sync::{Arc, Mutex};

/// Where a recognition or download answers. Called on the app's threads (the program moves them to its own);
/// `context` is handed back to each.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TtOcrCalls {
    pub context: *mut c_void,
    /// Download progress: the model (0 to 3) and its bytes so far of its total.
    pub progress: extern "C" fn(context: *mut c_void, model: usize, downloaded: u64, total: u64),
    /// Done: the result (UTF-8 JSON; a recognition's rows `{"version":1,"lines":[...]}`, a download's install) or the
    /// error (`{"code": .., "message": ..}`); the other is null.
    pub done: extern "C" fn(context: *mut c_void, result: *const c_char, error: *const c_char),
}

struct Calls(TtOcrCalls);

// SAFETY: the program's functions may be called from any thread (above); the context is only handed back to them
unsafe impl Send for Calls {}
// SAFETY: as above
unsafe impl Sync for Calls {}

impl Calls {
    fn done(&self, result: Result<String, ServiceError>) {
        match result {
            Ok(json) => (self.0.done)(self.0.context, c_string(&json).as_ptr(), ptr::null()),
            Err(error) => {
                let json = serde_json::to_string(&error).expect("an error serializes");
                (self.0.done)(self.0.context, ptr::null(), c_string(&json).as_ptr());
            }
        }
    }
}

fn cancel() -> &'static Mutex<Option<Arc<DownloadCancel>>> {
    static CANCEL: Mutex<Option<Arc<DownloadCancel>>> = Mutex::new(None);
    &CANCEL
}

/// The installed models, checked file by file (UTF-8 JSON: root, installed, ready, missing, corrupt); free with
/// `tt_string_free`.
#[no_mangle]
pub extern "C" fn tt_ocr_status() -> *mut c_char {
    c_string(&serde_json::to_string(&recognition::status()).expect("a status serializes"))
        .into_raw()
}

/// Downloads and installs the models; progress and the end come through `calls`.
#[no_mangle]
pub extern "C" fn tt_ocr_download(calls: TtOcrCalls) {
    let calls = Arc::new(Calls(calls));
    let stop = Arc::new(DownloadCancel::new());
    *cancel().lock().expect("download lock") = Some(stop.clone());
    runtime().spawn(async move {
        let reporting = calls.clone();
        let result = recognition::download(
            |model, p| {
                (reporting.0.progress)(
                    reporting.0.context,
                    model,
                    p.downloaded_bytes,
                    p.total_bytes,
                )
            },
            &stop,
        )
        .await
        .map(|info| serde_json::to_string(&info).expect("an install serializes"));
        cancel().lock().expect("download lock").take();
        calls.done(result);
    });
}

/// Cancels the running download (what it fetched stays for the next try).
#[no_mangle]
pub extern "C" fn tt_ocr_cancel_download() {
    if let Some(stop) = cancel().lock().expect("download lock").as_ref() {
        stop.cancel();
    }
}

/// Installs a model pack file (UTF-8 path): null, or the error (UTF-8 JSON) to free with `tt_string_free`.
///
/// # Safety
/// `path` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_ocr_install(path: *const c_char) -> *mut c_char {
    // SAFETY: NUL-terminated (above)
    let path = unsafe { text_of(path) }.unwrap_or_default();
    match recognition::install_file(path.as_ref()) {
        Ok(_) => ptr::null_mut(),
        Err(error) => {
            c_string(&serde_json::to_string(&error).expect("an error serializes")).into_raw()
        }
    }
}

/// Removes the installed models: null, or the error (UTF-8 JSON) to free with `tt_string_free`.
#[no_mangle]
pub extern "C" fn tt_ocr_remove() -> *mut c_char {
    match recognition::remove() {
        Ok(_) => ptr::null_mut(),
        Err(error) => {
            c_string(&serde_json::to_string(&error).expect("an error serializes")).into_raw()
        }
    }
}

/// Recognises an image (encoded bytes; `extension` like "png"); the rows come through `calls`.
///
/// # Safety
/// `bytes` points to `length` readable bytes; `extension` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tt_ocr_recognize(
    bytes: *const u8,
    length: usize,
    extension: *const c_char,
    calls: TtOcrCalls,
) {
    // SAFETY: readable bytes; NUL-terminated (above)
    let (bytes, extension) = unsafe {
        (
            std::slice::from_raw_parts(bytes, length).to_vec(),
            text_of(extension).unwrap_or_default(),
        )
    };
    let calls = Calls(calls);
    runtime().spawn_blocking(move || {
        let result = recognition::recognize(bytes, &extension)
            .map(|output| serde_json::json!({"version": 1, "lines": output.formulas}).to_string());
        calls.done(result);
    });
}

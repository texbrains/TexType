//! Recognition: formulas and text read from images by the MathCraft engine (core/mathcraft, on ONNX Runtime): one
//! engine for the program on its own thread, on the CPU, and its models (downloaded from MathCraft's releases or
//! installed from a pack file).
//!
//! Owns: where the models live, ONNX Runtime loaded from beside the program.
//! Limits: no capture and no window code (the program's); the engine is `mathcraft`.

use mathcraft::service::{
    self, DownloadCancel, DownloadProgress, LocalOcr, LocalOcrOptions, OcrOutput, PackStatus,
    ServiceResult,
};
use std::path::PathBuf;
use std::sync::OnceLock;

/// `<local app data>/<identifier>/ocr-models`: the models (about 61 MB) and their downloads, outside the roaming
/// settings.
pub fn models_parent() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Windows sets LOCALAPPDATA"));
    #[cfg(not(windows))]
    let base = PathBuf::from(std::env::var_os("HOME").expect("the system sets HOME"))
        .join("Library/Application Support");
    base.join(protocol::product::IDENTIFIER).join("ocr-models")
}

/// The installed models: `ocr-models/mathcraft-int8`.
pub fn models_root() -> PathBuf {
    models_parent().join(service::PACK_INSTALL_DIR)
}

/// The engine (created on first use, on the CPU). On Windows ONNX Runtime is loaded from beside the program first.
pub fn engine() -> &'static LocalOcr {
    static ENGINE: OnceLock<LocalOcr> = OnceLock::new();
    ENGINE.get_or_init(|| {
        #[cfg(windows)]
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(PathBuf::from))
        {
            // a failure shows in the first recognition's error (the engine cannot start)
            if let Err(error) = service::load_onnxruntime(&dir.join("onnxruntime.dll")) {
                eprintln!("{error}");
            }
        }
        LocalOcr::new(models_root(), LocalOcrOptions::default())
    })
}

/// The installed models, checked file by file.
pub fn status() -> PackStatus {
    service::verify(&models_root())
}

/// Recognises an image (its encoded bytes; `extension` like "png"): the rows of formulas and text, as the formula
/// entry inserts them. Blocks; call it off the program's thread.
pub fn recognize(bytes: Vec<u8>, extension: &str) -> ServiceResult<OcrOutput> {
    let keep_numbers = crate::sessions::read_settings()
        .unwrap_or_default()
        .ocr
        .keep_equation_numbers;
    engine().recognize(bytes, extension, keep_numbers, |_| {})
}

/// Downloads and installs the models (the engine is unloaded first so its files can be replaced).
pub async fn download(
    progress: impl FnMut(usize, &DownloadProgress),
    cancel: &DownloadCancel,
) -> ServiceResult<service::PackInfo> {
    engine().unload()?;
    service::download_models(
        &models_parent().join("downloads"),
        &models_root(),
        progress,
        cancel,
    )
    .await
}

/// Installs a model pack file.
pub fn install_file(path: &std::path::Path) -> ServiceResult<service::PackInfo> {
    engine().unload()?;
    service::install_pack(path, &models_root())
}

/// Removes the installed models.
pub fn remove() -> ServiceResult<bool> {
    engine().unload()?;
    service::remove(&models_root())
}

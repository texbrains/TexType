//! Where the user put each window's modules, kept in the settings file for the window's next start.
//!
//! Owns: the two commands a window's page reads and writes its layout with.
//! Limits: the module ids and the default layouts belong to the page (ui/editor's module layer); this keeps what the
//! page sends. Windows and macOS only (Tauri).

use settings::WindowLayout;
use tauri::AppHandle;

/// The window's layout ("editor"), or none while it has its default layout.
#[tauri::command]
pub fn layout_read(app: AppHandle, window: String) -> Result<Option<WindowLayout>, String> {
    Ok(crate::sessions::read_settings(&app)?
        .layouts
        .remove(&window))
}

/// Keeps the window's layout; none returns the window to its default layout.
#[tauri::command]
pub fn layout_write(
    app: AppHandle,
    window: String,
    layout: Option<WindowLayout>,
) -> Result<(), String> {
    crate::sessions::update_settings(&app, |settings| match layout {
        Some(layout) => {
            settings.layouts.insert(window, layout);
        }
        None => {
            settings.layouts.remove(&window);
        }
    })
    .map(|_| ())
}

//! The visible application: main window, tray icon, global shortcuts, staying in the background.
//!
//! Owns: window and tray lifetime, the single-instance rule, the app's start.
//! Limits: no feature logic; it opens windows and forwards to the other modules.
//! Windows and macOS only (Tauri). The interface shown in the window is ui/app-ui.

use anyhow::anyhow;
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// Opens the main window and runs until the user quits.
pub fn run() -> anyhow::Result<()> {
    tauri::Builder::default()
        .manage(crate::editor_window::Editor::default())
        .invoke_handler(tauri::generate_handler![
            crate::editor_window::editor_input,
            crate::editor_window::editor_done,
            crate::layouts::layout_read,
            crate::layouts::layout_write
        ])
        .setup(|app| {
            crate::editor_window::create(app.handle())?;
            #[cfg(windows)]
            crate::sessions::start(app.handle())?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(protocol::product::NAME)
                .inner_size(900.0, 600.0)
                .build()?;
            Ok(())
        })
        .run(context())
        .map_err(|error| anyhow!("the window could not start: {error}"))
}

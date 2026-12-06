//! The parts of the app the program (ui/window, C++ on Qt) links: the C interface (`ffi`), the add-ins' requests
//! (`sessions`) with the editor window they open (`editor_window`), and the formula drawing (`render`). The command
//! line (main.rs) uses `render` and `sessions` from here too.

#[cfg(any(windows, target_os = "macos"))]
pub mod editor_window;
#[cfg(any(windows, target_os = "macos"))]
pub mod ffi;
#[cfg(any(windows, target_os = "macos"))]
pub mod render;
#[cfg(any(windows, target_os = "macos"))]
pub mod sessions;

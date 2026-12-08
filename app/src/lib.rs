//! The parts of the app the program (ui/window, C++ on Qt) links: the C interface (`ffi`), the add-ins' requests
//! (`sessions`) with the formula panel they share (`panel`), the formula drawing (`render`), recognition
//! (`recognition`) and the install's registration (`install`). The command line (main.rs) uses them from here too.

#[cfg(any(windows, target_os = "macos"))]
pub mod ffi;
#[cfg(windows)]
pub mod install;
#[cfg(any(windows, target_os = "macos"))]
pub mod panel;
#[cfg(any(windows, target_os = "macos"))]
pub mod recognition;
#[cfg(any(windows, target_os = "macos"))]
pub mod render;
#[cfg(any(windows, target_os = "macos"))]
pub mod sessions;

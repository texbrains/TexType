//! The parts of the app the windows (ui/window, C++ on Qt) link: the C interface (`ffi`) and the formula drawing it
//! uses (`render`). The program itself is main.rs, which uses `render` from here too.

#[cfg(any(windows, target_os = "macos"))]
pub mod ffi;
#[cfg(any(windows, target_os = "macos"))]
pub mod render;

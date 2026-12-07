//! The app's command line over its modules. The program with the windows and the
//! service behind the add-ins is ui/window (Qt), which links this crate's library.
//!
//! Each module below owns one job. A module talks to the core crates and to
//! `platform`; modules do not reach into each other's internals.

mod automation;
#[cfg(feature = "legacy-import")]
mod legacy;
#[cfg(any(windows, target_os = "macos"))]
mod ocr;
mod platform;
#[cfg(any(windows, target_os = "macos"))]
use app::{render, sessions};

use anyhow::{bail, Result};

const USAGE: &str = "usage:
  app version
  app models status | app models download | app models install <pack.zip>   (Windows and macOS)
  app ocr <image>   (Windows and macOS)
  app render <latex> [--display] [--times] [--emf <file>] [--png <file>]   (Windows and macOS)
  app equation <latex> [--display] [--math-font <name>]   (Windows and macOS)";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("version") {
        println!(
            "{} {} (protocol {})",
            protocol::product::NAME,
            env!("CARGO_PKG_VERSION"),
            protocol::PROTOCOL_VERSION
        );
        return Ok(());
    }
    #[cfg(any(windows, target_os = "macos"))]
    if ocr::command(&args)? {
        return Ok(());
    }
    #[cfg(any(windows, target_os = "macos"))]
    if render::command(&args)? {
        return Ok(());
    }
    #[cfg(any(windows, target_os = "macos"))]
    if sessions::command(&args)? {
        return Ok(());
    }
    bail!("{USAGE}")
}

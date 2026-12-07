//! The recognition commands of the command line: the models' state, their download or install from a pack file,
//! and recognising an image (Windows and macOS: the engine loads ONNX Runtime at run time; set `ORT_DYLIB_PATH`
//! where it is not beside the program).

use anyhow::{anyhow, Result};
use app::recognition;
use mathcraft::service::DownloadCancel;

const USAGE: &str = "usage: app models status | app models download | app models install <pack.zip> | app ocr <image>";

/// The recognition commands. Returns false for any other command.
pub fn command(args: &[String]) -> Result<bool> {
    match (
        args.first().map(String::as_str),
        args.get(1).map(String::as_str),
    ) {
        (Some("models"), Some("status")) => {
            let status = recognition::status();
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
        (Some("models"), Some("download")) => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let mut last = (usize::MAX, u64::MAX);
            let info = runtime
                .block_on(recognition::download(
                    |model, progress| {
                        let step = (model, progress.downloaded_bytes / (8 * 1024 * 1024));
                        if step != last {
                            last = step;
                            eprintln!(
                                "model {}/4: {} MB",
                                model + 1,
                                progress.downloaded_bytes / (1024 * 1024)
                            );
                        }
                    },
                    &DownloadCancel::new(),
                ))
                .map_err(|e| anyhow!("{e}"))?;
            println!("installed {} files in {}", info.files, info.root.display());
        }
        (Some("models"), Some("install")) => {
            let zip = args.get(2).ok_or_else(|| anyhow!(USAGE))?;
            let info = recognition::install_file(zip.as_ref()).map_err(|e| anyhow!("{e}"))?;
            println!("installed {} files in {}", info.files, info.root.display());
        }
        (Some("ocr"), Some(image)) => {
            let bytes = std::fs::read(image).map_err(|e| anyhow!("{image}: {e}"))?;
            let extension = std::path::Path::new(image)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            let output = recognition::recognize(bytes, extension).map_err(|e| anyhow!("{e}"))?;
            for row in output.formulas {
                println!("{row}");
            }
        }
        (Some("models" | "ocr"), _) => return Err(anyhow!(USAGE)),
        _ => return Ok(false),
    }
    Ok(true)
}

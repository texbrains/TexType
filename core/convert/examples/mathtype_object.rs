//! The streams of MathType objects (OLE compound files, e.g. a document's word/embeddings/*.bin), for working on
//! `convert::mathtype::object`.
//!   cargo run -p convert --example mathtype_object -- <file.bin | folder> [--hex]

use std::io::{Cursor, Read};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = PathBuf::from(
        args.next()
            .expect("usage: mathtype_object <file | folder> [--hex]"),
    );
    let hex = args.next().as_deref() == Some("--hex");
    let files: Vec<PathBuf> = if path.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(&path)
            .expect("folder")
            .map(|entry| entry.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|e| e == "bin"))
            .collect();
        files.sort();
        files
    } else {
        vec![path]
    };
    for file in files {
        let bytes = std::fs::read(&file).expect("readable");
        let mut storage = match cfb::CompoundFile::open(Cursor::new(bytes.as_slice())) {
            Ok(storage) => storage,
            Err(error) => {
                println!("{}: not a compound file: {error}", file.display());
                continue;
            }
        };
        let root = storage.root_entry();
        println!(
            "{} ({} bytes, {:?}) class {}",
            file.display(),
            bytes.len(),
            storage.version(),
            root.clsid()
        );
        let entries: Vec<_> = storage
            .walk()
            .filter(|e| e.is_stream())
            .map(|e| e.path().to_path_buf())
            .collect();
        for entry in entries {
            let mut data = Vec::new();
            storage
                .open_stream(&entry)
                .expect("stream")
                .read_to_end(&mut data)
                .expect("read");
            let name = entry
                .to_string_lossy()
                .replace(['\u{1}', '\u{2}', '\u{3}'], "^");
            let shown = if hex || data.len() <= 128 && !name.ends_with("Native") {
                data.iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                String::new()
            };
            let text: String = data
                .iter()
                .map(|&b| {
                    if (0x20..0x7f).contains(&b) {
                        char::from(b)
                    } else {
                        '.'
                    }
                })
                .collect();
            println!("  {name} {} bytes {shown}", data.len());
            if !shown.is_empty() {
                println!("    {text}");
            }
        }
    }
}

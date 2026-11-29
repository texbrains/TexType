//! The object Word embeds for a MathType equation (class Equation.DSMT4): an OLE compound file whose
//! `Equation Native` stream holds the equation data. A new object has the four streams MathType 6.9 and 7 write
//! (`\1Ole`, `\1CompObj`, `\3ObjInfo`, `Equation Native`), byte for byte as theirs apart from the equation; an
//! edited object keeps every stream of the original but the equation data, and loses the pictures a host cached
//! inside it (they show the old equation).

use cfb::{CompoundFile, Version};
use std::io::{Cursor, Read, Write};
use uuid::Uuid;

/// MathType's class (`Equation.DSMT4`).
pub const CLSID: Uuid = Uuid::from_u128(0x0002_CE03_0000_0000_C000_0000_0000_0046);
pub const PROG_ID: &str = "Equation.DSMT4";

const EQUATION_NATIVE: &str = "/Equation Native";
const COMP_OBJ: &str = "/\u{1}CompObj";
const OLE: &str = "/\u{1}Ole";
const OBJ_INFO: &str = "/\u{3}ObjInfo";
/// Pictures a host caches inside the object (`\2OlePres000` ...).
const CACHED_PICTURE: &str = "\u{2}OlePres";

/// Far more than any equation's storage (genuine ones are 3 to 4 KB): a document is untrusted input.
pub const MAX_OBJECT_BYTES: usize = 8 << 20;

/// `\1Ole` as MathType writes it: version 0x02000001, flags 8, no moniker.
const OLE_STREAM: [u8; 20] = [1, 0, 0, 2, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// `\3ObjInfo` as MathType writes it: a metafile presentation stored as WMF.
const OBJ_INFO_STREAM: [u8; 6] = [0, 0, 3, 0, 4, 0];

/// The equation data (the Equation Native stream) of a MathType object.
pub fn equation_native(object: &[u8]) -> Result<Vec<u8>, String> {
    let mut storage = open(object)?;
    if !storage.is_stream(EQUATION_NATIVE) {
        return Err("The object has no MathType equation (no Equation Native stream).".into());
    }
    read_stream(&mut storage, EQUATION_NATIVE)
}

/// A new MathType object holding `native` (an Equation Native stream).
pub fn new_object(native: &[u8]) -> Vec<u8> {
    let mut storage = CompoundFile::create_with_version(Version::V3, Cursor::new(Vec::new()))
        .expect("an in-memory compound file can be created");
    storage
        .set_storage_clsid("/", CLSID)
        .expect("the root storage takes a class");
    for (name, data) in [
        (OLE, &OLE_STREAM[..]),
        (COMP_OBJ, &comp_obj()),
        (OBJ_INFO, &OBJ_INFO_STREAM[..]),
        (EQUATION_NATIVE, native),
    ] {
        write_stream(&mut storage, name, data).expect("an in-memory stream can be written");
    }
    storage
        .flush()
        .expect("an in-memory compound file can be flushed");
    storage.into_inner().into_inner()
}

/// `object` with `native` as its equation data: every other stream and storage kept, cached pictures dropped.
pub fn replace_equation_native(object: &[u8], native: &[u8]) -> Result<Vec<u8>, String> {
    let mut storage = open(object)?;
    if !storage.is_stream(EQUATION_NATIVE) {
        return Err("The object has no MathType equation (no Equation Native stream).".into());
    }
    let cached: Vec<_> = storage
        .read_root_storage()
        .filter(|entry| entry.is_stream() && entry.name().starts_with(CACHED_PICTURE))
        .map(|entry| entry.path().to_path_buf())
        .collect();
    for path in cached {
        storage
            .remove_stream(&path)
            .map_err(|error| format!("The object's cached picture cannot be removed: {error}"))?;
    }
    write_stream(&mut storage, EQUATION_NATIVE, native)
        .map_err(|error| format!("The object's equation cannot be written: {error}"))?;
    storage
        .flush()
        .map_err(|error| format!("The object cannot be written: {error}"))?;
    Ok(storage.into_inner().into_inner())
}

/// `\1CompObj` as MathType 7 writes it: its class, user type, clipboard format and ProgID.
fn comp_obj() -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&0xFFFE_0001u32.to_le_bytes());
    data.extend_from_slice(&0x0000_0A03u32.to_le_bytes());
    data.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    data.extend_from_slice(&CLSID.to_bytes_le());
    for text in ["MathType 7.0 Equation", "MathType EF", PROG_ID] {
        data.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        data.extend_from_slice(text.as_bytes());
        data.push(0);
    }
    data.extend_from_slice(&0x71B2_39F4u32.to_le_bytes());
    data.extend_from_slice(&[0; 12]);
    data
}

fn open(object: &[u8]) -> Result<CompoundFile<Cursor<Vec<u8>>>, String> {
    if object.len() > MAX_OBJECT_BYTES {
        return Err(format!(
            "The object is {} bytes; a MathType equation is far smaller.",
            object.len()
        ));
    }
    CompoundFile::open(Cursor::new(object.to_vec()))
        .map_err(|error| format!("The object is not an OLE compound file: {error}"))
}

fn read_stream(storage: &mut CompoundFile<Cursor<Vec<u8>>>, path: &str) -> Result<Vec<u8>, String> {
    let mut stream = storage
        .open_stream(path)
        .map_err(|error| format!("The object's {path} stream cannot be opened: {error}"))?;
    // the length is the file's claim: no stream of an object within MAX_OBJECT_BYTES is longer
    let length = usize::try_from(stream.len()).unwrap_or(usize::MAX);
    if length > MAX_OBJECT_BYTES {
        return Err(format!("The object's {path} stream claims {length} bytes."));
    }
    let mut data = Vec::with_capacity(length);
    stream
        .read_to_end(&mut data)
        .map_err(|error| format!("The object's {path} stream cannot be read: {error}"))?;
    Ok(data)
}

fn write_stream(
    storage: &mut CompoundFile<Cursor<Vec<u8>>>,
    path: &str,
    data: &[u8],
) -> std::io::Result<()> {
    let mut stream = storage.create_stream(path)?;
    stream.write_all(data)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_object_has_mathtypes_four_streams_and_gives_its_equation_back() {
        let native = b"\x1c\x00 not checked here".to_vec();
        let object = new_object(&native);
        assert_eq!(equation_native(&object).unwrap(), native);
        let mut storage = open(&object).unwrap();
        assert_eq!(*storage.root_entry().clsid(), CLSID);
        let mut names: Vec<String> = storage
            .read_root_storage()
            .map(|entry| entry.name().to_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "\u{1}CompObj",
                "\u{1}Ole",
                "\u{3}ObjInfo",
                "Equation Native"
            ]
        );
        // the stream of objects MathType 7.9 wrote (its import of the corpus formulas into Word)
        let genuine = "01 00 fe ff 03 0a 00 00 ff ff ff ff 03 ce 02 00 00 00 00 00 c0 00 00 00 00 00 00 46 16 00 00 \
            00 4d 61 74 68 54 79 70 65 20 37 2e 30 20 45 71 75 61 74 69 6f 6e 00 0c 00 00 00 4d 61 74 68 54 79 70 65 \
            20 45 46 00 0f 00 00 00 45 71 75 61 74 69 6f 6e 2e 44 53 4d 54 34 00 f4 39 b2 71 00 00 00 00 00 00 00 00 \
            00 00 00 00";
        let genuine: Vec<u8> = genuine
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect();
        assert_eq!(read_stream(&mut storage, COMP_OBJ).unwrap(), genuine);
        assert_eq!(read_stream(&mut storage, OLE).unwrap(), OLE_STREAM);
    }

    #[test]
    fn a_replaced_equation_keeps_the_other_streams_and_drops_cached_pictures() {
        let mut storage = open(&new_object(b"old")).unwrap();
        write_stream(&mut storage, "/\u{2}OlePres000", b"picture").unwrap();
        write_stream(&mut storage, "/Extra", b"kept").unwrap();
        storage.flush().unwrap();
        let object = storage.into_inner().into_inner();

        let replaced = replace_equation_native(&object, b"new equation").unwrap();
        assert_eq!(equation_native(&replaced).unwrap(), b"new equation");
        let mut storage = open(&replaced).unwrap();
        assert!(!storage.exists("/\u{2}OlePres000"));
        assert_eq!(read_stream(&mut storage, "/Extra").unwrap(), b"kept");
        assert_eq!(
            read_stream(&mut storage, OBJ_INFO).unwrap(),
            OBJ_INFO_STREAM
        );
    }

    #[test]
    fn what_is_not_a_mathtype_object_is_refused() {
        assert!(equation_native(b"not a compound file").is_err());
        let mut storage =
            CompoundFile::create_with_version(Version::V3, Cursor::new(Vec::new())).unwrap();
        write_stream(&mut storage, "/Other", b"x").unwrap();
        storage.flush().unwrap();
        let other = storage.into_inner().into_inner();
        assert!(equation_native(&other).is_err());
        assert!(replace_equation_native(&other, b"x").is_err());
    }
}

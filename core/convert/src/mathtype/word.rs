//! A MathType object in Word's export of a range (its WordOpenXML, a flat package): the embedded object the range's
//! one `o:OLEObject` points to.

use super::object::MAX_OBJECT_BYTES;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;
use quick_xml::XmlVersion;

const PACKAGE: &[u8] = b"http://schemas.microsoft.com/office/2006/xmlPackage";
const OFFICE: &[u8] = b"urn:schemas-microsoft-com:office:office";
const RELATIONSHIPS_OF_PART: &[u8] =
    b"http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELATIONSHIPS: &[u8] = b"http://schemas.openxmlformats.org/package/2006/relationships";
const DOCUMENT: &str = "/word/document.xml";
const DOCUMENT_RELATIONSHIPS: &str = "/word/_rels/document.xml.rels";

/// The exported object: its ProgID and its bytes (the compound file).
#[derive(Debug, Clone, PartialEq)]
pub struct ExportedObject {
    pub prog_id: String,
    pub bytes: Vec<u8>,
}

/// The one OLE object of `word_open_xml`, a range's export.
pub fn exported_object(word_open_xml: &str) -> Result<ExportedObject, String> {
    let parts = Parts::read(word_open_xml)?;
    let (prog_id, relationship) = match parts.objects.as_slice() {
        [one] => one.clone(),
        [] => return Err("The exported range holds no embedded object.".into()),
        more => {
            return Err(format!(
                "The exported range holds {} embedded objects, not one.",
                more.len()
            ))
        }
    };
    let target = parts
        .relationships
        .iter()
        .find(|(id, _)| *id == relationship)
        .map(|(_, target)| target)
        .ok_or_else(|| format!("The object's relationship {relationship} is not in the export."))?;
    let name = part_name(target);
    let encoded = parts
        .binaries
        .iter()
        .find(|(part, _)| part.eq_ignore_ascii_case(&name))
        .map(|(_, data)| data)
        .ok_or_else(|| format!("The object's part {name} is not in the export."))?;
    // base64 is 4 characters for 3 bytes
    if encoded.len() / 4 * 3 > MAX_OBJECT_BYTES {
        return Err("The exported object is far larger than a MathType equation.".into());
    }
    let bytes = crate::base64::decode(encoded)
        .map_err(|error| format!("The object's part {name} is not base64: {error}"))?;
    Ok(ExportedObject { prog_id, bytes })
}

/// Whether a ProgID names a MathType equation (Equation.DSMT4, and the older Equation.DSMT3 ...).
pub fn is_mathtype(prog_id: &str) -> bool {
    prog_id
        .get(..13)
        .is_some_and(|start| start.eq_ignore_ascii_case("Equation.DSMT"))
}

/// A relationship target of the document part as a part name: `embeddings/oleObject1.bin` -> `/word/embeddings/...`.
fn part_name(target: &str) -> String {
    match target.strip_prefix('/') {
        Some(absolute) => format!("/{absolute}"),
        None => format!("/word/{}", target.trim_start_matches("./")),
    }
}

#[derive(Default)]
struct Parts {
    /// per o:OLEObject in the document part: its ProgID and relationship id
    objects: Vec<(String, String)>,
    /// the document part's relationships: id and target
    relationships: Vec<(String, String)>,
    /// binary parts: name and base64 text
    binaries: Vec<(String, String)>,
}

impl Parts {
    fn read(xml: &str) -> Result<Parts, String> {
        if xml.contains("<!DOCTYPE") || xml.contains("<!ENTITY") {
            return Err("The export must not contain a document type declaration.".into());
        }
        let mut reader = NsReader::from_str(xml);
        let mut parts = Parts::default();
        // the part being read and, inside its pkg:binaryData, the text so far
        let mut part = String::new();
        let mut binary: Option<String> = None;
        loop {
            let (namespace, event) = reader
                .read_resolved_event()
                .map_err(|error| format!("The export is not XML: {error}"))?;
            let bound =
                |ns: &[u8]| matches!(namespace, ResolveResult::Bound(n) if n.as_ref() == ns);
            match event {
                Event::Start(ref e) | Event::Empty(ref e) => {
                    let name = e.local_name();
                    if bound(PACKAGE) && name.as_ref() == b"part" {
                        part = attribute(&reader, e, PACKAGE, b"name")?.unwrap_or_default();
                    } else if bound(PACKAGE) && name.as_ref() == b"binaryData" {
                        if matches!(event, Event::Start(_)) {
                            binary = Some(String::new());
                        }
                    } else if bound(OFFICE) && name.as_ref() == b"OLEObject" && part == DOCUMENT {
                        let prog_id = attribute(&reader, e, b"", b"ProgID")?.unwrap_or_default();
                        let id = attribute(&reader, e, RELATIONSHIPS_OF_PART, b"id")?
                            .ok_or("The embedded object has no relationship.")?;
                        parts.objects.push((prog_id, id));
                    } else if bound(RELATIONSHIPS)
                        && name.as_ref() == b"Relationship"
                        && part == DOCUMENT_RELATIONSHIPS
                    {
                        let id = attribute(&reader, e, b"", b"Id")?.unwrap_or_default();
                        let target = attribute(&reader, e, b"", b"Target")?.unwrap_or_default();
                        parts.relationships.push((id, target));
                    }
                }
                Event::Text(text) => {
                    if let Some(data) = binary.as_mut() {
                        data.push_str(&text.decode().map_err(|error| error.to_string())?);
                    }
                }
                Event::End(ref e) => {
                    if bound(PACKAGE) && e.local_name().as_ref() == b"binaryData" {
                        if let Some(data) = binary.take() {
                            parts.binaries.push((part.clone(), data));
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(parts)
    }
}

/// An attribute's value by namespace (empty: no namespace) and local name.
fn attribute(
    reader: &NsReader<&[u8]>,
    element: &BytesStart,
    namespace: &[u8],
    local: &[u8],
) -> Result<Option<String>, String> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| format!("The export is not XML: {error}"))?;
        let (resolved, name) = reader.resolver().resolve_attribute(attribute.key);
        let matches = match resolved {
            ResolveResult::Bound(n) => n.as_ref() == namespace,
            ResolveResult::Unbound => namespace.is_empty(),
            ResolveResult::Unknown(_) => false,
        };
        if matches && name.as_ref() == local {
            let value = attribute
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|error| format!("The export is not XML: {error}"))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(prog_id: &str, data: &[u8]) -> String {
        format!(
            r#"<?xml version="1.0" standalone="yes"?><pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage"><pkg:part pkg:name="/word/_rels/document.xml.rels"><pkg:xmlData><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId5" Type="x" Target="media/image1.wmf"/><Relationship Id="rId6" Type="y" Target="embeddings/oleObject1.bin"/></Relationships></pkg:xmlData></pkg:part><pkg:part pkg:name="/word/document.xml"><pkg:xmlData><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:object><o:OLEObject Type="Embed" ProgID="{prog_id}" ShapeID="_x0000_i1025" DrawAspect="Content" ObjectID="_1" r:id="rId6"/></w:object></w:r></w:p></w:body></w:document></pkg:xmlData></pkg:part><pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject" pkg:compression="store"><pkg:binaryData>{}</pkg:binaryData></pkg:part></pkg:package>"#,
            crate::base64::encode(data)
        )
    }

    #[test]
    fn the_object_of_an_export_is_found_through_its_relationship() {
        let object = exported_object(&export("Equation.DSMT4", b"object bytes")).unwrap();
        assert_eq!(object.prog_id, "Equation.DSMT4");
        assert_eq!(object.bytes, b"object bytes");
        assert!(is_mathtype(&object.prog_id));
        assert!(is_mathtype("Equation.DSMT6"));
        assert!(!is_mathtype("Equation.3"));
        assert!(!is_mathtype("Excel.Sheet.12"));
    }

    #[test]
    fn an_export_without_one_object_is_refused() {
        let none = export("Equation.DSMT4", b"x").replace("o:OLEObject", "o:Other");
        assert!(exported_object(&none).is_err());
        let broken = export("Equation.DSMT4", b"x")
            .replace("embeddings/oleObject1.bin\"/>", "missing.bin\"/>");
        assert!(exported_object(&broken).is_err());
    }
}

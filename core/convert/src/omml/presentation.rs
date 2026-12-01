//! A Word equation in PowerPoint's form: the same m:oMath, with each run's (and control property's) Word run
//! properties `w:rPr` written as DrawingML run properties `a:rPr`, as PowerPoint stores an equation in a text box
//! (inside `a14:m`) and as its clipboard importer reads it. Bold, italic, colour and the run fonts carry over; every
//! run gets the size. On/off properties are written in PowerPoint's own form (`on` / `off`): its importer drops their
//! numeric values (a radical's degree, an operator's empty limit and a matrix's placeholders reappear;
//! measured with the earlier add-in, docs/SOURCES.md). The run language is the add-in's: it comes from the text where the equation goes.
//! An aligned block (a matrix whose columns are right, left, right, left ...) is written as an equation array with an
//! alignment mark at each column after the first: PowerPoint's importer drops a matrix's column justification (the
//! columns came out centred, measured), and an equation array is how its own aligned equations are kept.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// OMML properties of on/off type (ST_OnOff).
const ON_OFF: &[&str] = &[
    "m:aln",
    "m:alnScr",
    "m:degHide",
    "m:diff",
    "m:dispDef",
    "m:grow",
    "m:hideBot",
    "m:hideLeft",
    "m:hideRight",
    "m:hideTop",
    "m:lit",
    "m:maxDist",
    "m:noBreak",
    "m:nor",
    "m:objDist",
    "m:opEmu",
    "m:plcHide",
    "m:show",
    "m:smallFrac",
    "m:strikeBLTR",
    "m:strikeH",
    "m:strikeTLBR",
    "m:strikeV",
    "m:subHide",
    "m:supHide",
    "m:transp",
    "m:wrapRight",
    "m:zeroAsc",
    "m:zeroDesc",
    "m:zeroWid",
];

struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find_map(|node| match node {
            Node::Element(element) if element.name == name => Some(element),
            _ => None,
        })
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// `omml` (one m:oMath, as `insertion_omml` writes it) in PowerPoint's form at `size_pt`.
pub fn presentation_omml(omml: &str, size_pt: f64) -> Result<String, String> {
    if !(1.0..=512.0).contains(&size_pt) {
        return Err(format!("A PowerPoint equation cannot be {size_pt} pt."));
    }
    let size = (size_pt * 100.0).round() as i64;
    let mut root = parse(omml)?;
    if root.name != "m:oMath" || root.attribute("xmlns:m") != Some(MATH) {
        return Err("A PowerPoint equation needs one m:oMath in the math namespace.".into());
    }
    aligned_to_arrays(&mut root);
    let mut out = String::new();
    write(&root, size, true, &mut out)?;
    Ok(out)
}

// Every aligned block (m:m with right / left columns) as an m:eqArr: one m:e per row, its cells one after another,
// each cell after the first opened by a run with an alignment mark (m:aln).
fn aligned_to_arrays(element: &mut Element) {
    for node in &mut element.children {
        if let Node::Element(child) = node {
            aligned_to_arrays(child);
            if child.name == "m:m" && is_aligned(child) {
                *child = equation_array(child);
            }
        }
    }
}

fn is_aligned(matrix: &Element) -> bool {
    let Some(columns) = matrix
        .child("m:mPr")
        .and_then(|properties| properties.child("m:mcs"))
    else {
        return false;
    };
    let mut justification = Vec::new();
    for column in elements(columns).filter(|column| column.name == "m:mc") {
        let Some(properties) = column.child("m:mcPr") else {
            return false;
        };
        let count = properties
            .child("m:count")
            .and_then(|count| count.attribute("m:val"))
            .and_then(|count| count.parse::<usize>().ok())
            .unwrap_or(1);
        let side = properties
            .child("m:mcJc")
            .and_then(|jc| jc.attribute("m:val"))
            .unwrap_or("center");
        justification.extend(std::iter::repeat_n(side, count));
    }
    justification.len() >= 2
        && justification
            .iter()
            .enumerate()
            .all(|(index, side)| *side == if index % 2 == 0 { "right" } else { "left" })
}

fn equation_array(matrix: &Element) -> Element {
    let mut array = Element {
        name: "m:eqArr".into(),
        attributes: Vec::new(),
        children: Vec::new(),
    };
    for row in elements(matrix).filter(|row| row.name == "m:mr") {
        let mut line = Element {
            name: "m:e".into(),
            attributes: Vec::new(),
            children: Vec::new(),
        };
        for (index, cell) in elements(row).filter(|cell| cell.name == "m:e").enumerate() {
            let mut children: Vec<Node> = cell.children.iter().map(copy).collect();
            // the mark on the cell's first run with text (PowerPoint drops an empty run, mark and all, measured)
            if index > 0 && !mark_first_run(&mut children) {
                line.children.push(Node::Element(alignment_mark()));
            }
            line.children.extend(children);
        }
        array.children.push(Node::Element(line));
    }
    array
}

// The alignment mark put into the first run of `nodes` that has text (its math properties made if it has none); false
// when there is no such run.
fn mark_first_run(nodes: &mut [Node]) -> bool {
    for node in nodes.iter_mut() {
        let Node::Element(run) = node else { continue };
        let has_text = run.name == "m:r"
            && run.child("m:t").is_some_and(|text| {
                text.children
                    .iter()
                    .any(|node| matches!(node, Node::Text(text) if !text.is_empty()))
            });
        if !has_text {
            continue;
        }
        let mark = Node::Element(Element {
            name: "m:aln".into(),
            attributes: Vec::new(),
            children: Vec::new(),
        });
        match run.children.iter_mut().find_map(|node| match node {
            Node::Element(properties) if properties.name == "m:rPr" => Some(properties),
            _ => None,
        }) {
            Some(properties) => properties.children.insert(0, mark),
            None => run.children.insert(
                0,
                Node::Element(Element {
                    name: "m:rPr".into(),
                    attributes: Vec::new(),
                    children: vec![mark],
                }),
            ),
        }
        return true;
    }
    false
}

// An empty run carrying the alignment mark.
fn alignment_mark() -> Element {
    let empty = |name: &str, attributes: Vec<(String, String)>, children: Vec<Node>| Element {
        name: name.into(),
        attributes,
        children,
    };
    empty(
        "m:r",
        Vec::new(),
        vec![
            Node::Element(empty(
                "m:rPr",
                Vec::new(),
                vec![Node::Element(empty("m:aln", Vec::new(), Vec::new()))],
            )),
            Node::Element(empty("m:t", Vec::new(), Vec::new())),
        ],
    )
}

fn elements(element: &Element) -> impl Iterator<Item = &Element> {
    element.children.iter().filter_map(|node| match node {
        Node::Element(element) => Some(element),
        Node::Text(_) => None,
    })
}

fn copy(node: &Node) -> Node {
    match node {
        Node::Text(text) => Node::Text(text.clone()),
        Node::Element(element) => Node::Element(Element {
            name: element.name.clone(),
            attributes: element.attributes.clone(),
            children: element.children.iter().map(copy).collect(),
        }),
    }
}

fn write(element: &Element, size: i64, root: bool, out: &mut String) -> Result<(), String> {
    if element.name == "w:rPr" {
        run_properties(Some(element), size, out);
        return Ok(());
    }
    if !element.name.starts_with("m:") {
        return Err(format!(
            "A PowerPoint equation cannot hold {}.",
            element.name
        ));
    }
    out.push('<');
    out.push_str(&element.name);
    for (key, value) in &element.attributes {
        // Word's namespace goes with its run properties; no element uses MathML's
        if key == "xmlns:w" || key == "xmlns:mml" {
            continue;
        }
        let value = if key == "m:val" && ON_OFF.contains(&element.name.as_str()) {
            match value.as_str() {
                "1" | "true" => "on",
                "0" | "false" => "off",
                other => other,
            }
        } else {
            value.as_str()
        };
        push_attribute(out, key, value);
    }
    if root {
        push_attribute(out, "xmlns:a", DRAWING);
    }
    if element.children.is_empty() && element.name != "m:r" {
        out.push_str("/>");
        return Ok(());
    }
    out.push('>');
    // a run without Word run properties still gets its size, before its text
    let mut sized = element.child("w:rPr").is_some();
    for child in &element.children {
        match child {
            Node::Text(text) => escape(text, out),
            Node::Element(child) => {
                if element.name == "m:r" && !sized && child.name != "m:rPr" {
                    run_properties(None, size, out);
                    sized = true;
                }
                write(child, size, false, out)?;
            }
        }
    }
    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
    Ok(())
}

/// `a:rPr` for Word's `w:rPr` (none: the size and the math font only).
fn run_properties(word: Option<&Element>, size: i64, out: &mut String) {
    out.push_str("<a:rPr sz=\"");
    out.push_str(&size.to_string());
    out.push('"');
    for (property, flag) in [("w:b", "b"), ("w:i", "i")] {
        if let Some(element) = word.and_then(|word| word.child(property)) {
            let on = !matches!(element.attribute("w:val"), Some("0" | "false" | "off"));
            push_attribute(out, flag, if on { "1" } else { "0" });
        }
    }
    out.push('>');
    let property = |name: &str, key: &str| {
        word.and_then(|word| word.child(name))
            .and_then(|element| element.attribute(key))
    };
    if let Some(color) = property("w:color", "w:val")
        .filter(|color| color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit()))
    {
        out.push_str("<a:solidFill><a:srgbClr val=\"");
        out.push_str(color);
        out.push_str("\"/></a:solidFill>");
    }
    for (key, tag, fallback) in [
        ("w:ascii", "a:latin", Some("Cambria Math")),
        ("w:eastAsia", "a:ea", None),
        ("w:cs", "a:cs", None),
    ] {
        if let Some(font) = property("w:rFonts", key).or(fallback) {
            out.push('<');
            out.push_str(tag);
            push_attribute(out, "typeface", font);
            out.push_str("/>");
        }
    }
    out.push_str("</a:rPr>");
}

fn push_attribute(out: &mut String, key: &str, value: &str) {
    out.push(' ');
    out.push_str(key);
    out.push_str("=\"");
    escape(value, out);
    out.push('"');
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// The one root element, names and attribute keys as written (with their prefixes).
fn parse(xml: &str) -> Result<Element, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Element {
        name: String::new(),
        attributes: Vec::new(),
        children: Vec::new(),
    }];
    loop {
        match reader
            .read_event()
            .map_err(|error| format!("OMML: {error}"))?
        {
            Event::Start(start) => stack.push(element(&start, &reader)?),
            Event::Empty(start) => {
                let element = element(&start, &reader)?;
                last(&mut stack).children.push(Node::Element(element));
            }
            Event::End(_) => {
                let element = stack.pop().ok_or("OMML: unbalanced end tag")?;
                stack
                    .last_mut()
                    .ok_or("OMML: unbalanced end tag")?
                    .children
                    .push(Node::Element(element));
            }
            Event::Text(text) => {
                let text = text
                    .decode()
                    .map_err(|error| format!("OMML: {error}"))?
                    .into_owned();
                last(&mut stack).children.push(Node::Text(text));
            }
            Event::GeneralRef(reference) => {
                let text = match reference
                    .resolve_char_ref()
                    .map_err(|error| format!("OMML: {error}"))?
                {
                    Some(c) => c.to_string(),
                    None => match reference
                        .decode()
                        .map_err(|error| format!("OMML: {error}"))?
                        .as_ref()
                    {
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "amp" => "&".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        other => return Err(format!("OMML: unknown entity &{other};")),
                    },
                };
                last(&mut stack).children.push(Node::Text(text));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut document = stack
        .pop()
        .filter(|_| stack.is_empty())
        .ok_or("OMML: unclosed element")?;
    document
        .children
        .retain(|node| matches!(node, Node::Element(_)));
    match (document.children.pop(), document.children.is_empty()) {
        (Some(Node::Element(root)), true) => Ok(root),
        _ => Err("OMML: not one root element".into()),
    }
}

fn last(stack: &mut [Element]) -> &mut Element {
    stack
        .last_mut()
        .expect("the document holder stays at the bottom")
}

fn element(start: &BytesStart, reader: &Reader<&[u8]>) -> Result<Element, String> {
    let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| format!("OMML: {error}"))?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| format!("OMML: {error}"))?
            .into_owned();
        attributes.push((key, value));
    }
    Ok(Element {
        name,
        attributes,
        children: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::presentation_omml;

    const M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

    fn math(body: &str) -> String {
        format!("<m:oMath xmlns:m=\"{M}\" xmlns:w=\"{W}\">{body}</m:oMath>")
    }

    #[test]
    fn word_run_properties_become_drawing_ones() {
        let omml = math(
            "<m:r><w:rPr><w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/><w:b/><w:color w:val=\"FF0000\"/></w:rPr><m:t>x</m:t></m:r>",
        );
        let out = presentation_omml(&omml, 20.0).unwrap();
        assert_eq!(
            out,
            format!(
                "<m:oMath xmlns:m=\"{M}\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><m:r><a:rPr sz=\"2000\" b=\"1\"><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr><m:t>x</m:t></m:r></m:oMath>"
            )
        );
    }

    #[test]
    fn a_run_without_properties_gets_the_size_after_its_math_properties() {
        let omml = math("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r>");
        let out = presentation_omml(&omml, 18.0).unwrap();
        assert!(
            out.contains("<m:rPr><m:sty m:val=\"p\"/></m:rPr><a:rPr sz=\"1800\"><a:latin typeface=\"Cambria Math\"/></a:rPr><m:t>sin</m:t>"),
            "{out}"
        );
    }

    #[test]
    fn on_off_values_are_written_as_on_and_off() {
        let omml = math("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e><m:r><m:t>2</m:t></m:r></m:e></m:rad>");
        let out = presentation_omml(&omml, 18.0).unwrap();
        assert!(out.contains("<m:degHide m:val=\"on\"/>"), "{out}");
    }

    #[test]
    fn text_is_escaped_again() {
        let omml = math("<m:r><m:t>a&lt;b</m:t></m:r>");
        let out = presentation_omml(&omml, 18.0).unwrap();
        assert!(out.contains("<m:t>a&lt;b</m:t>"), "{out}");
    }

    #[test]
    fn an_aligned_block_becomes_an_equation_array() {
        let cell = |text: &str| format!("<m:e><m:r><m:t>{text}</m:t></m:r></m:e>");
        let omml = math(&format!(
            "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"1\"/><m:mcJc m:val=\"right\"/></m:mcPr></m:mc><m:mc><m:mcPr><m:count m:val=\"1\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc></m:mcs></m:mPr><m:mr>{}{}</m:mr><m:mr>{}{}</m:mr></m:m>",
            cell("a"), cell("=b"), cell("c"), cell("=d")
        ));
        let out = presentation_omml(&omml, 18.0).unwrap();
        assert!(out.contains("<m:eqArr><m:e><m:r><a:rPr"), "{out}");
        assert!(!out.contains("<m:m>"), "{out}");
        // on the run of the second cell
        assert!(out.contains("<m:r><m:rPr><m:aln/></m:rPr><a:rPr sz=\"1800\"><a:latin typeface=\"Cambria Math\"/></a:rPr><m:t>=b</m:t>"), "{out}");
        assert_eq!(out.matches("<m:aln/>").count(), 2, "{out}");
    }

    #[test]
    fn a_centred_matrix_stays_a_matrix() {
        let omml = math("<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"2\"/><m:mcJc m:val=\"center\"/></m:mcPr></m:mc></m:mcs></m:mPr><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr></m:m>");
        let out = presentation_omml(&omml, 18.0).unwrap();
        assert!(out.contains("<m:m>") && !out.contains("eqArr"), "{out}");
    }

    #[test]
    fn other_word_content_is_refused() {
        let omml = math("<m:r><w:fldChar w:fldCharType=\"begin\"/></m:r>");
        assert!(presentation_omml(&omml, 18.0).is_err());
    }
}

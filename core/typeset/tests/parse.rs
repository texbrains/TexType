//! The parser against the TypeScript parser's: every formula of target/typeset-compare/parse.jsonl (written by
//! tools/typeset-compare/parse.ts; skipped when absent) read by parse_for_layout must give the TypeScript root
//! atom's toJson(). Formulas that need command definitions not registered yet are counted apart; only the others
//! must match, unless TYPESET_PARSE_STRICT=1, when all must. Only while the engine moves to Rust.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::Value;
use typeset::parse::types::{Dimension, Glue, LatexValue, ValueKind};
use typeset::parse::{parse_for_layout, registry, DefaultMode, ParseOptions, RegisterValue};

fn dimension(v: &Value) -> Option<Dimension> {
    Some(Dimension::new(
        v.get("dimension")?.as_f64()?,
        v.get("unit").and_then(Value::as_str),
    ))
}

fn latex_value(v: &Value) -> Option<LatexValue> {
    let kind = if let Some(s) = v.get("string").and_then(Value::as_str) {
        ValueKind::String(s.into())
    } else if let Some(g) = v.get("glue") {
        ValueKind::Glue(Glue {
            glue: dimension(g)?,
            grow: v.get("grow").and_then(dimension),
            shrink: v.get("shrink").and_then(dimension),
        })
    } else if v.get("dimension").is_some() {
        ValueKind::Dimension(dimension(v)?)
    } else if let Some(n) = v.get("number").and_then(Value::as_f64) {
        ValueKind::Number {
            number: n,
            base: None,
        }
    } else {
        ValueKind::Register {
            register: v.get("register")?.as_str()?.into(),
            factor: v.get("factor").and_then(Value::as_f64),
            global: v.get("global").and_then(Value::as_bool),
        }
    };
    Some(LatexValue::new(kind))
}

fn options(line: &Value) -> ParseOptions {
    let mut o = ParseOptions {
        default_mode: DefaultMode::parse(line["mode"].as_str().unwrap_or("math"))
            .unwrap_or_default(),
        ..Default::default()
    };
    if let Some(opts) = line.get("options") {
        o.letter_shape_style = opts
            .get("letterShapeStyle")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(m) = opts.get("macros").and_then(Value::as_object) {
            o.macros = Some(
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect(),
            );
        }
        if let Some(r) = opts.get("registers").and_then(Value::as_object) {
            let regs: HashMap<String, RegisterValue> = r
                .iter()
                .filter_map(|(k, v)| {
                    let value = match v {
                        Value::Number(n) => RegisterValue::Number(n.as_f64()?),
                        Value::String(s) => RegisterValue::String(s.clone()),
                        other => RegisterValue::Value(latex_value(other)?),
                    };
                    Some((k.clone(), value))
                })
                .collect();
            o.registers = Some(regs);
        }
    }
    o
}

/// The first definition the formula needs that is not registered, if any.
fn missing_definition(line: &Value) -> Option<String> {
    let r = registry();
    for u in line["used"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let (kind, name) = u.split_once(':').unwrap_or(("", u));
        let known = match kind {
            "cmd" => r.functions.contains_key(name),
            "env" => r.environments.contains_key(name),
            "sym" => r.symbols.contains_key(name),
            "pkg" => r.package_scanner.is_some(),
            _ => true,
        };
        if !known {
            return Some(u.to_string());
        }
    }
    None
}

/// The path of the first difference between two JSON values.
fn first_difference(got: &Value, want: &Value, path: &str) -> Option<String> {
    match (got, want) {
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                match (a.get(k), b.get(k)) {
                    (Some(x), Some(y)) => {
                        if let Some(d) = first_difference(x, y, &format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    (Some(_), None) => return Some(format!("{path}.{k} (extra)")),
                    (None, Some(_)) => return Some(format!("{path}.{k} (missing)")),
                    (None, None) => {}
                }
            }
            None
        }
        (Value::Array(a), Value::Array(b)) => {
            for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                if let Some(d) = first_difference(x, y, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            if a.len() != b.len() {
                return Some(format!("{path} (length {} vs {})", a.len(), b.len()));
            }
            None
        }
        _ if got == want => None,
        _ => Some(format!("{path} ({got} vs {want})")),
    }
}

/// The path without indices and values, to group differences.
fn path_kind(path: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in path.chars() {
        match c {
            '[' => skip = true,
            ']' => skip = false,
            ' ' => break,
            _ if !skip => out.push(c),
            _ => {}
        }
    }
    out
}

/// The names of the registered definitions, as tools/typeset-compare/parse.ts reads them.
fn registry_names() -> Value {
    let r = registry();
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    serde_json::json!({
        "functions": sorted(r.functions.keys().cloned().collect()),
        "symbols": sorted(r.symbols.keys().cloned().collect()),
        "environments": sorted(r.environments.keys().cloned().collect()),
    })
}

fn compare(line: &Value) -> Option<String> {
    let want = line.get("json")?;
    let text = line["text"].as_str().unwrap_or("").to_string();
    let opts = options(line);
    let got = std::panic::catch_unwind(|| {
        let tree = parse_for_layout(&text, &opts);
        tree.to_json(tree.root)
    });
    match &got {
        Ok(v) => first_difference(v, want, "$"),
        Err(_) => Some("$ (panic)".into()),
    }
}

/// The parser itself: the TypeScript parser with only the definitions registered here (parse-core.jsonl, written
/// by parse.ts from parse-registry.json, which this test writes) must give the same trees for every formula.
#[test]
fn every_formula_parses_as_the_typescript_parser_with_the_same_definitions() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/typeset-compare");
    let names = registry_names();
    if dir.is_dir() {
        std::fs::write(dir.join("parse-registry.json"), names.to_string())
            .expect("parse-registry.json");
    }
    let Ok(text) = std::fs::read_to_string(dir.join("parse-core.jsonl")) else {
        eprintln!("skipped: run node tools/typeset-compare/parse.ts (after this test wrote parse-registry.json)");
        return;
    };
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Value = serde_json::from_str(lines.next().unwrap_or("{}")).expect("header");
    if header["registry"] != names {
        eprintln!("skipped: parse-core.jsonl is for other definitions; run node tools/typeset-compare/parse.ts again");
        return;
    }
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let (mut total, mut skipped) = (0, 0);
    let mut failures: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for l in lines {
        let line: Value = serde_json::from_str(l).expect("jsonl line");
        let package = line["used"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|u| u.as_str().is_some_and(|u| u.starts_with("pkg:")));
        if line.get("json").is_none() || (package && registry().package_scanner.is_none()) {
            skipped += 1;
            continue;
        }
        total += 1;
        if let Some(d) = compare(&line) {
            failures
                .entry(path_kind(&d))
                .or_default()
                .push((line["source"].as_str().unwrap_or("").into(), d));
        }
    }
    std::panic::set_hook(quiet);
    let failing: usize = failures.values().map(Vec::len).sum();
    println!("parser with the registered definitions: {total} formulas, {} passing, {failing} failing ({skipped} not compared: package commands or TypeScript errors)", total - failing);
    for (path, list) in &failures {
        println!("  {path}: {}", list.len());
        for (source, d) in list.iter().take(3) {
            println!("      {source:?}: {d}");
        }
    }
    assert_eq!(
        failing, 0,
        "the parser must give the TypeScript parser's trees"
    );
}

#[test]
fn every_formula_parses_as_the_typescript_parser_parses_it() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/typeset-compare/parse.jsonl");
    let Ok(text) = std::fs::read_to_string(&file) else {
        eprintln!("skipped: run node tools/typeset-compare/parse-build.mjs && node tools/typeset-compare/parse.ts first");
        return;
    };
    let strict = std::env::var("TYPESET_PARSE_STRICT").is_ok_and(|v| v == "1");
    let (mut total, mut passed, mut in_scope, mut in_scope_passed, mut errors) = (0, 0, 0, 0, 0);
    let mut by_missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut by_path: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut out_of_scope_passed = 0;
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        let line: Value = serde_json::from_str(l).expect("jsonl line");
        let Some(want) = line.get("json") else {
            errors += 1;
            continue;
        };
        total += 1;
        let text = line["text"].as_str().unwrap_or("").to_string();
        let opts = options(&line);
        let got = std::panic::catch_unwind(|| {
            let tree = parse_for_layout(&text, &opts);
            tree.to_json(tree.root)
        });
        let source = line["source"].as_str().unwrap_or("").to_string();
        let missing = missing_definition(&line);
        let difference = match &got {
            Ok(v) => first_difference(v, want, "$"),
            Err(_) => Some("$ (panic)".into()),
        };
        if missing.is_none() {
            in_scope += 1;
        }
        match (&difference, &missing) {
            (None, None) => {
                passed += 1;
                in_scope_passed += 1;
            }
            (None, Some(_)) => {
                passed += 1;
                out_of_scope_passed += 1;
            }
            (Some(d), None) => by_path
                .entry(path_kind(d))
                .or_default()
                .push((source, d.clone())),
            (Some(_), Some(m)) => by_missing.entry(m.clone()).or_default().push(source),
        }
    }
    std::panic::set_hook(quiet);
    println!("parse comparison: {total} formulas ({errors} TypeScript errors not compared)");
    println!("  passing {passed}, failing {}", total - passed);
    println!(
        "  with registered definitions only: {in_scope} ({in_scope_passed} passing); needing others: {} ({out_of_scope_passed} passing anyway)",
        total - in_scope
    );
    if !by_path.is_empty() {
        println!("failures with registered definitions, by first differing path:");
        for (path, list) in &by_path {
            println!("  {path}: {}", list.len());
            for (source, d) in list.iter().take(3) {
                println!("      {source:?}: {d}");
            }
        }
    }
    let mut missing: Vec<(&String, &Vec<String>)> = by_missing.iter().collect();
    missing.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    println!("failing formulas by the first definition they need that is not registered:");
    for (name, list) in missing {
        println!("  {name}: {} (e.g. {:?})", list.len(), list[0]);
    }
    if strict {
        assert_eq!(
            passed, total,
            "every formula must parse as the TypeScript parser parses it"
        );
    } else {
        assert_eq!(
            in_scope_passed, in_scope,
            "formulas with registered definitions must parse as in TypeScript"
        );
    }
}

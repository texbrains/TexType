//! The settings file: first start, writing and reading back, damaged and newer files, the sizes of a new formula,
//! the language, the recognition settings.

use settings::{
    read, write, EdgeModules, Error, Language, TextLanguage, UserSettings, WindowLayout,
};
use std::fs;
use std::path::PathBuf;

/// A fresh folder for one test.
fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("settings-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("temp folder");
    path
}

fn read_text(name: &str, text: &[u8]) -> Result<UserSettings, Error> {
    let path = folder(name).join("settings.json");
    fs::write(&path, text).expect("writes");
    read(&path)
}

#[test]
fn a_missing_file_means_all_defaults() {
    let path = folder("missing").join("settings.json");
    assert_eq!(read(&path), Ok(UserSettings::default()));
}

#[test]
fn written_settings_read_back_unchanged_and_leave_no_temporary_file() {
    let dir = folder("roundtrip");
    let path = dir.join("settings.json");
    let mut settings = UserSettings::default();
    settings.style.font_profile = "ntx".into();
    settings.style.display_size_pt = Some(14.0);
    settings.mathtype_double_click_opens_editor = false;
    write(&path, &settings).expect("writes");
    assert_eq!(read(&path), Ok(settings));
    let names: Vec<_> = fs::read_dir(&dir)
        .expect("lists")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(names, vec!["settings.json"]);
    let text = fs::read_to_string(&path).expect("reads");
    assert!(text.contains("\"schemaVersion\": 1"));
}

#[test]
fn a_setting_missing_from_the_file_has_its_default() {
    let settings = read_text(
        "partial",
        br#"{"schemaVersion":1,"mathtypeDoubleClickOpensEditor":false}"#,
    )
    .expect("reads");
    assert!(!settings.mathtype_double_click_opens_editor);
    assert_eq!(settings.style, UserSettings::default().style);
}

#[test]
fn damaged_and_newer_files_are_refused() {
    assert_eq!(
        read_text("newer", br#"{"schemaVersion":2}"#),
        Err(Error::NewerSchema(2))
    );
    assert_eq!(
        read_text("noschema", br#"{"style":{}}"#),
        Err(Error::NoSchema)
    );
    assert_eq!(
        read_text("bom", b"\xEF\xBB\xBF{\"schemaVersion\":1}"),
        Err(Error::Bom)
    );
    assert_eq!(
        read_text("utf8", b"{\"schemaVersion\":1,\"x\":\"\xFF\"}"),
        Err(Error::NotUtf8)
    );
    assert!(matches!(
        read_text("json", b"{\"schemaVersion\":"),
        Err(Error::NotJson(_))
    ));
    assert!(matches!(
        read_text(
            "type",
            br#"{"schemaVersion":1,"mathtypeDoubleClickOpensEditor":"yes"}"#
        ),
        Err(Error::Schema(_))
    ));
}

#[test]
fn invalid_values_are_refused_by_field() {
    let field = |result: Result<UserSettings, Error>| match result {
        Err(Error::Invalid { field, .. }) => field,
        other => panic!("expected an invalid field, got {other:?}"),
    };
    assert_eq!(
        field(read_text(
            "color",
            br#"{"schemaVersion":1,"style":{"color":"red"}}"#
        )),
        "style.color"
    );
    assert_eq!(
        field(read_text(
            "size",
            br#"{"schemaVersion":1,"style":{"inlineSizePt":0}}"#
        )),
        "style.inlineSizePt"
    );
    assert_eq!(
        field(read_text(
            "profile",
            br#"{"schemaVersion":1,"style":{"fontProfile":""}}"#
        )),
        "style.fontProfile"
    );
    // a number format counts the equations
    assert_eq!(
        field(read_text(
            "pattern",
            br##"{"schemaVersion":1,"numberPattern":"(#C1.#e1)"}"##
        )),
        "numberPattern"
    );
    let letters = read_text(
        "pattern-letters",
        br##"{"schemaVersion":1,"numberPattern":"#CA#Ea"}"##,
    );
    assert_eq!(letters.expect("reads").number_pattern, "#CA#Ea");
}

#[test]
fn an_invalid_setting_is_not_written() {
    let path = folder("nowrite").join("settings.json");
    let mut settings = UserSettings::default();
    settings.style.color = "red".into();
    assert!(matches!(
        write(&path, &settings),
        Err(Error::Invalid {
            field: "style.color",
            ..
        })
    ));
    assert!(!path.exists());
}

#[test]
fn a_window_layout_reads_back_and_a_partial_one_fills_in_empty_edges() {
    let dir = folder("layout");
    let path = dir.join("settings.json");
    let mut settings = UserSettings::default();
    let layout = WindowLayout {
        left: EdgeModules {
            start: vec!["format".into(), "alignment".into()],
            end: vec!["actions".into()],
        },
        removed: vec!["source".into()],
        ..WindowLayout::default()
    };
    settings.layouts.insert("editor".into(), layout.clone());
    write(&path, &settings).expect("writes");
    assert_eq!(read(&path).expect("reads").layouts["editor"], layout);

    let partial = read_text(
        "layout-partial",
        br#"{"schemaVersion":1,"layouts":{"editor":{"top":{"start":["size"]}}}}"#,
    )
    .expect("reads");
    let editor = &partial.layouts["editor"];
    assert_eq!(editor.top.start, vec!["size".to_owned()]);
    assert!(
        editor.top.end.is_empty()
            && editor.bottom == EdgeModules::default()
            && editor.removed.is_empty()
    );
}

#[test]
fn a_new_formula_follows_the_text_size_unless_a_size_is_set() {
    let mut style = UserSettings::default().style;
    assert_eq!(style.style_for(false, 10.5).size_pt, 10.5);
    style.display_size_pt = Some(14.0);
    assert_eq!(style.style_for(true, 10.5).size_pt, 14.0);
    assert_eq!(style.style_for(false, 10.5).size_pt, 10.5);
}

#[test]
fn the_language_follows_the_system_unless_set_and_is_written_only_when_set() {
    let dir = folder("language");
    let path = dir.join("settings.json");
    let mut settings = UserSettings::default();
    assert_eq!(settings.language, Language::System);
    write(&path, &settings).expect("writes");
    assert!(!fs::read_to_string(&path)
        .expect("reads")
        .contains("language"));

    settings.language = Language::En;
    write(&path, &settings).expect("writes");
    assert!(fs::read_to_string(&path)
        .expect("reads")
        .contains("\"language\": \"en\""));
    assert_eq!(read(&path).expect("reads").language, Language::En);

    let zh = read_text("language-zh", br#"{"schemaVersion":1,"language":"zh"}"#).expect("reads");
    assert_eq!(zh.language, Language::Zh);
    assert!(matches!(
        read_text("language-fr", br#"{"schemaVersion":1,"language":"fr"}"#),
        Err(Error::Schema(_))
    ));

    let unasked = || -> bool { panic!("the system is asked only when the setting follows it") };
    assert_eq!(Language::Zh.resolve(unasked), TextLanguage::Zh);
    assert_eq!(Language::En.resolve(unasked), TextLanguage::En);
    assert_eq!(Language::System.resolve(|| true), TextLanguage::Zh);
    assert_eq!(Language::System.resolve(|| false), TextLanguage::En);
}

#[test]
fn recognition_settings_are_written_only_when_changed() {
    let dir = folder("ocr");
    let path = dir.join("settings.json");
    write(&path, &UserSettings::default()).expect("writes");
    assert!(!fs::read_to_string(&path).expect("reads").contains("ocr"));
    let mut settings = UserSettings::default();
    settings.ocr.keep_equation_numbers = false;
    write(&path, &settings).expect("writes");
    assert!(fs::read_to_string(&path)
        .expect("reads")
        .contains("keepEquationNumbers"));
    let back = read(&path).expect("reads");
    assert!(!back.ocr.keep_equation_numbers);
}

#[test]
fn input_settings_default_to_scripts_kept_and_are_written_only_when_changed() {
    let input = UserSettings::default().input;
    assert!(input.escapes && input.upright && input.exit_accent && input.exit_font_command);
    assert!(!input.exit_superscript && !input.exit_subscript);
    let dir = folder("input");
    let path = dir.join("settings.json");
    write(&path, &UserSettings::default()).expect("writes");
    assert!(!fs::read_to_string(&path).expect("reads").contains("input"));
    let mut settings = UserSettings::default();
    settings.input.exit_superscript = true;
    settings.input.escapes = false;
    write(&path, &settings).expect("writes");
    assert!(fs::read_to_string(&path)
        .expect("reads")
        .contains("exitSuperscript"));
    let back = read(&path).expect("reads");
    assert!(back.input.exit_superscript && !back.input.escapes && !back.input.exit_subscript);
}

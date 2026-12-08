//! The stored messages in testing/corpus/protocol are the contract between the app and the add-ins: each one is
//! read and written back to the same JSON. The add-ins' own tests read the same files.

use protocol::{
    decode_request, encode_response, welcome, ErrorCode, Hello, Host, RequestBody, Response,
    ResponseBody, MAX_MESSAGE_BYTES, PROTOCOL_VERSION,
};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn messages(kind: &str) -> Vec<(String, Vec<u8>)> {
    let dir = corpus().join(kind);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("corpus folder")
        .map(|entry| entry.expect("entry").path())
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no messages in {}", dir.display());
    files
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            (name, fs::read(&path).expect("readable"))
        })
        .collect()
}

fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("JSON")
}

fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/protocol")
}

#[test]
fn the_stored_constants_are_the_protocol_s() {
    // the add-ins keep their own copy (Shared/Protocol.cs); tests/ProtocolCorpus compares it with the same file
    let stored = json(&fs::read(corpus().join("constants.json")).expect("constants.json"));
    assert_eq!(stored["protocol"], PROTOCOL_VERSION);
    assert_eq!(stored["maxMessageBytes"], MAX_MESSAGE_BYTES);
}

#[test]
fn every_error_code_has_a_stored_response() {
    let stored: Vec<ErrorCode> = messages("responses")
        .into_iter()
        .filter_map(|(name, bytes)| {
            let response: Response =
                serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
            match response.body {
                ResponseBody::Error { code, .. } => Some(code),
                _ => None,
            }
        })
        .collect();
    // a new code does not compile here until it is listed
    let listed = |code: ErrorCode| match code {
        ErrorCode::ProtocolMismatch
        | ErrorCode::BadRequest
        | ErrorCode::EditorFailed
        | ErrorCode::SettingsUnreadable
        | ErrorCode::ConversionFailed => code,
    };
    for code in [
        ErrorCode::ProtocolMismatch,
        ErrorCode::BadRequest,
        ErrorCode::EditorFailed,
        ErrorCode::SettingsUnreadable,
        ErrorCode::ConversionFailed,
    ] {
        assert!(
            stored.contains(&listed(code)),
            "no stored response with {code:?}"
        );
    }
}

#[test]
fn stored_requests_read_and_write_back_unchanged() {
    for (name, bytes) in messages("requests") {
        let request = decode_request(&bytes).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert_eq!(
            json(&serde_json::to_vec(&request).expect("serializes")),
            json(&bytes),
            "{name}"
        );
    }
}

#[test]
fn stored_responses_read_and_write_back_unchanged() {
    for (name, bytes) in messages("responses") {
        let response: Response =
            serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(json(&encode_response(&response)), json(&bytes), "{name}");
    }
}

fn hello(protocol: u32) -> Hello {
    Hello {
        protocol,
        host: Host::Word,
        host_version: "16.0".into(),
        addin_version: "0.0.0".into(),
    }
}

#[test]
fn a_peer_with_the_same_version_is_welcomed_and_another_is_refused() {
    assert!(matches!(
        welcome(&hello(PROTOCOL_VERSION), "0.0.0"),
        ResponseBody::Welcome {
            protocol: PROTOCOL_VERSION,
            ..
        }
    ));
    let refused = welcome(&hello(PROTOCOL_VERSION + 1), "0.0.0");
    assert!(matches!(
        refused,
        ResponseBody::Error {
            code: ErrorCode::ProtocolMismatch,
            ..
        }
    ));
    let stored: Response = serde_json::from_slice(
        &messages("responses")
            .into_iter()
            .find(|(n, _)| n == "protocol-mismatch.json")
            .expect("stored")
            .1,
    )
    .expect("reads");
    assert_eq!(
        refused, stored.body,
        "the stored refusal is what the app sends"
    );
}

#[test]
fn unknown_or_broken_requests_are_refused() {
    for bytes in [
        &b"{\"id\":1,\"body\":{\"type\":\"formatDisk\"}}"[..],
        b"{\"id\":1",
        b"{\"id\":1,\"body\":{\"type\":\"getSettings\",\"x\":\"\xFF\"}}",
    ] {
        assert!(decode_request(bytes).is_err());
    }
    assert!(matches!(
        decode_request(b"{\"id\":7,\"body\":{\"type\":\"getSettings\"}}").map(|r| r.body),
        Ok(RequestBody::GetSettings)
    ));
}

#[test]
fn another_copy_of_the_app_asks_for_the_main_window() {
    // the app's own messages: not in the add-ins' stored contract
    let request =
        decode_request(br#"{"id":1,"body":{"type":"showMainWindow"}}"#).expect("a request");
    assert_eq!(request.body, RequestBody::ShowMainWindow);
    let hello: Hello =
        serde_json::from_str(r#"{"protocol":2,"host":"app","hostVersion":"","addinVersion":""}"#)
            .expect("a hello from the app");
    assert_eq!(hello.host, Host::App);
    let shown = encode_response(&Response {
        id: 1,
        body: ResponseBody::Shown,
    });
    assert_eq!(shown, br#"{"id":1,"body":{"type":"shown"}}"#);
}

#[test]
fn the_test_door_reads_actions_and_answers_the_window_state() {
    let request = decode_request(
        br#"{"id":3,"body":{"type":"editorTest","action":"keys","keys":"a+{End}"}}"#,
    )
    .expect("a test door request");
    assert_eq!(
        request.body,
        RequestBody::EditorTest(protocol::EditorTest::Keys {
            keys: "a+{End}".into()
        })
    );
    let state = protocol::EditorState {
        visible: true,
        focused: true,
        mark: Some(protocol::PanelMark::Inline),
        writing: false,
        latex: "a+".into(),
        message: None,
        source: None,
        completions: Vec::new(),
        tabs: 9,
        templates: 45,
    };
    let answer = encode_response(&Response {
        id: 3,
        body: ResponseBody::EditorState { state },
    });
    assert!(answer.starts_with(
        br#"{"id":3,"body":{"type":"editorState","state":{"visible":true,"focused":true,"mark":"inline""#
    ));
}

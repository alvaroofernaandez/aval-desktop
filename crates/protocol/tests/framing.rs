use std::io::{BufReader, ErrorKind};

use aval_desktop_protocol::framing::{MAX_LINE, b64, read_line, write_line};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Output {
    terminal: String,
    #[serde(with = "b64")]
    data: Vec<u8>,
}

#[derive(Serialize)]
struct Blob {
    text: String,
}

fn fixture(name: &str) -> BufReader<std::fs::File> {
    let path = format!("{}/tests/fixtures/{name}.jsonl", env!("CARGO_MANIFEST_DIR"));
    BufReader::new(std::fs::File::open(path).unwrap())
}

#[test]
fn reads_base64_terminal_output_from_a_fixture() {
    let line = read_line(&mut fixture("terminal-output")).unwrap().unwrap();
    let step: serde_json::Value = serde_json::from_slice(&line).unwrap();
    let output: Output = serde_json::from_value(step["send"].clone()).unwrap();
    assert_eq!(output.terminal, "t1");
    assert_eq!(output.data, b"hello\r\n");
}

#[test]
fn end_of_stream_is_none() {
    assert_eq!(read_line(&mut &b""[..]).unwrap(), None);
}

#[test]
fn a_response_line_over_max_line_is_read_whole() {
    let mut wire = vec![b'x'; 3 * MAX_LINE];
    wire.push(b'\n');
    let line = read_line(&mut &wire[..]).unwrap().unwrap();
    assert_eq!(line.len(), 3 * MAX_LINE);
}

#[test]
fn a_request_at_max_line_is_written_with_its_newline() {
    // {"text":"..."} is 11 bytes of JSON around the text, plus the newline.
    let blob = Blob {
        text: "x".repeat(MAX_LINE - 12),
    };
    let mut wire = Vec::new();
    write_line(&mut wire, &blob).unwrap();
    assert_eq!(wire.len(), MAX_LINE);
    assert_eq!(wire.last(), Some(&b'\n'));
}

#[test]
fn a_request_over_max_line_is_refused_before_any_byte_is_written() {
    let blob = Blob {
        text: "x".repeat(MAX_LINE - 11),
    };
    let mut wire = Vec::new();
    let err = write_line(&mut wire, &blob).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidInput);
    assert!(wire.is_empty());
}

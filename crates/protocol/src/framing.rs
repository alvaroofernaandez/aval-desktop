//! JSON lines on the socket (docs/core-contract.md section 2).

use std::io::{self, BufRead, Write};

use serde::Serialize;

/// Core's `MaxLine`: the longest request line it reads, newline included.
pub const MAX_LINE: usize = 1 << 20;

/// Reads one line without its newline, with no cap: responses can exceed
/// `MAX_LINE`. `None` at the end of the stream.
pub fn read_line(r: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    if r.read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
    }
    Ok(Some(line))
}

/// Writes `msg` as one line, refused before any byte when it exceeds `MAX_LINE`:
/// core would close the connection with no reply.
pub fn write_line(w: &mut impl Write, msg: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(msg)?;
    line.push(b'\n');
    if line.len() > MAX_LINE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("request of {} bytes exceeds MaxLine", line.len()),
        ));
    }
    w.write_all(&line)?;
    w.flush()
}

/// Serde adapter for `[]byte` fields, which core sends as base64.
pub mod b64 {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(bytes))
    }

    /// Go writes a nil `[]byte` as `null`; it reads as empty.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        match Option::<String>::deserialize(d)? {
            Some(text) => STANDARD.decode(text).map_err(D::Error::custom),
            None => Ok(Vec::new()),
        }
    }
}

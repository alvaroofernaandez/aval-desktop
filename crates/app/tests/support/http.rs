//! A local HTTP server for the update tests: fixed replies by path, one
//! thread, no internet.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

/// What the server says for a path.
#[allow(dead_code)] // each test binary uses some variants
pub enum Reply {
    Ok(Vec<u8>),
    Status(u16),
    /// Accepts the connection and never answers.
    Silent,
}

/// Serves `routes` until the test process ends; returns `http://127.0.0.1:<port>`.
pub fn serve(routes: HashMap<String, Reply>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                match stream.read(&mut byte) {
                    Ok(1) => head.push(byte[0]),
                    _ => break,
                }
            }
            let text = String::from_utf8_lossy(&head).to_string();
            let path = text.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, body) = match routes.get(&path) {
                Some(Reply::Ok(body)) => (200, body.clone()),
                Some(Reply::Status(code)) => (*code, Vec::new()),
                Some(Reply::Silent) => {
                    // Hold the socket open past any test's timeout.
                    thread::spawn(move || {
                        thread::sleep(std::time::Duration::from_secs(30));
                        drop(stream);
                    });
                    continue;
                }
                None => (404, Vec::new()),
            };
            let reason = if status == 200 { "OK" } else { "Error" };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    base
}

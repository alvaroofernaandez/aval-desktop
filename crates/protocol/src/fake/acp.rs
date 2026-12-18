//! A fake ACP agent: plays a `Script` on the far end of a socket pair.

use std::os::unix::net::UnixStream;
use std::thread::{self, JoinHandle};

use crate::fake::Script;

/// The client's end of the pipe, and the agent thread: it returns the first
/// line where the client's traffic left the script (`<fixture>:<line>: <what>`).
pub fn serve(script: Script) -> (UnixStream, JoinHandle<Result<(), String>>) {
    let (client, agent) = UnixStream::pair().expect("socket pair");
    (client, thread::spawn(move || script.play(agent)))
}

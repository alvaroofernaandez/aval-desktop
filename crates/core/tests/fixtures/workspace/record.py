"""Record the workspace fixtures from a real, isolated `aval ctl serve`.

Usage: python3 record.py [aval binary]. Writes bg.jsonl, named.jsonl and
empty.jsonl next to this file. Every XDG directory points into a temp dir, so
the core the user runs is never touched.

Each line is {"ls": [...]}, {"change": {...}} or, last, {"model": {...}}: the
snapshot.json core writes on SIGTERM. Recorded with aval dev 8f7b3c5 (2026-12-07). Every terminal exits before the stop,
because the stop kills live terminals and would change the model.
"""

import json
import os
import pathlib
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent


class Conn:
    def __init__(self, path):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(str(path))
        self.file = self.sock.makefile("rb")
        self.next = 0

    def send(self, method, params):
        self.next += 1
        line = {"id": self.next, "method": method, "params": params}
        self.sock.sendall(json.dumps(line).encode() + b"\n")

    def read(self):
        return json.loads(self.file.readline())

    def call(self, method, params=None):
        self.send(method, params or {})
        while True:
            msg = self.read()
            if msg.get("id") == self.next:
                return msg


class Session:
    def __init__(self, aval, base):
        self.base = pathlib.Path(base)
        env = dict(os.environ)
        for var in ("XDG_STATE_HOME", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME"):
            env[var] = str(self.base / var.lower())
            pathlib.Path(env[var]).mkdir(mode=0o700)
        self.sock = self.base / "xdg_runtime_dir" / "aval" / "core.sock"
        self.core = subprocess.Popen(
            [aval, "ctl", "serve"],
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=open(self.base / "core.log", "wb"),
        )
        for _ in range(100):
            if self.sock.exists():
                break
            time.sleep(0.05)
        self.lines = []
        self.lock = threading.Lock()
        self.events = Conn(self.sock)
        assert "result" in self.events.call("hello", {"version": 1})
        assert "result" in self.events.call("subscribe", {"replay": True})
        threading.Thread(target=self.listen, daemon=True).start()
        self.req = Conn(self.sock)
        assert "result" in self.req.call("hello", {"version": 1})

    def listen(self):
        while True:
            try:
                msg = self.events.read()
            except (ValueError, OSError):
                return
            if msg.get("event") == "model.changed":
                self.add({"change": msg["change"]})

    def add(self, line):
        with self.lock:
            self.lines.append(line)

    def run(self, command, **extra):
        reply = self.req.call("run", {"command": command, "cwd": "/", **extra})
        return reply.get("result", {}).get("id")

    def ls(self):
        self.add({"ls": self.req.call("ls")["result"]})

    def kill(self, terminal):
        assert "result" in self.req.call("kill", {"id": terminal})

    def wait(self, terminal):
        assert "result" in self.req.call("wait", {"id": terminal, "timeout_ms": 5000})

    def save(self, name):
        time.sleep(0.3)
        self.core.send_signal(signal.SIGTERM)
        assert self.core.wait(timeout=10) == 0
        snapshot = self.base / "xdg_state_home" / "aval" / "core" / "snapshot.json"
        self.add({"model": json.loads(snapshot.read_text())})
        with open(HERE / name, "w") as out:
            for line in self.lines:
                out.write(json.dumps(line, sort_keys=True) + "\n")


def bg(s):
    three = s.run(["/bin/sh", "-c", "exit 3"])
    sleeper = s.run(["/bin/sleep", "30"])
    s.wait(three)
    s.ls()
    s.kill(sleeper)
    s.wait(sleeper)


def named(s):
    parent = s.run(["/bin/sleep", "30"], workspace="w1")
    child = s.run(["/usr/bin/true"], workspace="w1", parent=parent)
    loose = s.run(["/usr/bin/true"])
    s.wait(child)
    s.wait(loose)
    s.ls()
    late = s.run(["/usr/bin/false"], workspace="w2")
    s.wait(late)
    s.kill(parent)
    s.wait(parent)


def empty(s):
    s.ls()
    s.run(["/nonexistent/aval-fixture"])
    ok = s.run(["/usr/bin/true"])
    s.wait(ok)
    for line in list(s.lines):
        change = line.get("change", {})
        if change.get("op") == "tab" and change["terminal"]["command"][0].startswith("/nonexistent"):
            s.wait(change["terminal"]["id"])


def main():
    aval = sys.argv[1] if len(sys.argv) > 1 else "aval"
    for name, script in (("bg.jsonl", bg), ("named.jsonl", named), ("empty.jsonl", empty)):
        with tempfile.TemporaryDirectory(prefix="aval-fx-") as base:
            session = Session(aval, base)
            try:
                script(session)
                session.save(name)
            finally:
                if session.core.poll() is None:
                    session.core.kill()


if __name__ == "__main__":
    main()

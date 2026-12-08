<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.765c704d.svg">
  <img src="docs/assets/hero-light.94623b0c.svg" alt="aval desktop. A native window over aval core. Not started." width="100%">
</picture>

<br/>
<br/>

![status: not started](https://img.shields.io/badge/-status%3A%20not%20started-000000?style=flat-square)
![license: MIT](https://img.shields.io/badge/-license%3A%20MIT-000000?style=flat-square)

<br/>

[**Status**](#status) &nbsp;·&nbsp;
[**How it relates to aval**](#how-it-relates-to-aval) &nbsp;·&nbsp;
[**Next steps**](#next-steps) &nbsp;·&nbsp;
[**Contributing**](#contributing) &nbsp;·&nbsp;
[**aval →**](https://github.com/alvaroofernaandez/aval)

</div>

<br/>

## What aval desktop is

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/mark-dark.bc1ce591.svg">
  <img src="docs/assets/mark-light.217f89a7.svg" alt="The aval desktop mark: the aval prompt, a ring, a check and a cursor, lit as dots on a terminal tile" width="96" align="right">
</picture>

aval desktop is a native window over [`aval core`](https://github.com/alvaroofernaandez/aval)
with an embedded terminal: one lightweight app that is shell, multiplexer and
agent workspace at once. It is the last stage of the aval roadmap, the piece
that replaces the terminal emulator. Its mark is the aval mark redrawn as a
prompt, followed by a cursor and lit as a dot matrix, the way a terminal draws
its cells.

<br/>

## Status

**Not started.** This repository holds no code yet, and nothing here is
installable. The toolchain is decided: Rust and GPUI, in three crates
([ADR 0001](docs/adr/0001-gpui-app-in-three-crates.md)), following aval
[ADR 0011](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0011-gpui-desktop-before-the-tui.md).
The first code is spike
[#3](https://github.com/alvaroofernaandez/aval-desktop/issues/3).

<br/>

## How it relates to aval

aval desktop is a client of `aval core`. It connects to core's unix socket,
starts `aval ctl serve` when no core is running, and speaks its versioned
JSON-lines protocol ([ADR 0002](docs/adr/0002-core-over-its-unix-socket.md)).
It never imports aval's Go code.

| Question | Answer |
| :--- | :--- |
| Where does the decision live? | aval ADR 0008, [a process boundary between core, memory and desktop](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0008-process-boundary-core-memory-desktop.md), accepted on 2026-11-24. |
| Who owns the protocol? | aval. The specification and its conformance suite live in the aval repository. |
| What if desktop needs a new call? | Two pull requests, one per repository, linked by protocol version. Never a shared commit. |
| When does it ship? | Roadmap milestone [v0.5.0](https://github.com/alvaroofernaandez/aval/milestone/5), right after aval core ([v0.4.0](https://github.com/alvaroofernaandez/aval/milestone/3)). The aval TUI comes later, per aval ADR 0011. |

<br/>

## Next steps

1. **Spike: a GPUI window over one core PTY**, measured against Herdr
   ([issue #3](https://github.com/alvaroofernaandez/aval-desktop/issues/3)).
   It chooses the terminal emulation library.
2. Wait for the protocol from aval core (milestone
   [v0.4.0](https://github.com/alvaroofernaandez/aval/milestone/3)): this
   repository follows it, it does not lead it.

Every screen to build is already drawn: see [design/](design/README.md) for the
boards, the tokens and how to check that the app matches them.

<br/>

## Contributing

Open an issue first; work starts once it is labelled `status:approved`. Read
[CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
Vulnerabilities go through [SECURITY.md](SECURITY.md), never a public issue.

## License

[MIT](LICENSE)

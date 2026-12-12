# CelForge Test

An independent, minimal copy of the [CelForge Cinematics](https://github.com/Zsoltusa09/CelForge-Cinematics) Rust program at commit 84f95af. Includes the native editor, CLI, MCP adapter and a short, style-neutral skill. No artwork, tutorial catalog, sample films or drawing guides are included.

[Download the skill](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-1/celforge-test.zip) · [Linux editor and CLI](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-1/CelForge-Test-linux-x86_64.zip) · [Checksums](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-1/SHA256SUMS.txt)

## Use the skill

Extract the ZIP into a fresh project's `.agents/skills/` directory and start a new session with `$celforge-test`. For an isolated comparison, keep the other CelForge skills out of that session. The ZIP includes the Linux x86-64 CLI and a Python 3 launcher. On other platforms set `CELFORGE_TEST_BIN` to your own Test build.

## Build from source

Use stable Rust. The optional Linux editor requires X11 development libraries.

```sh
cargo build --locked --release --features editor
cargo test --locked --features editor
python3 package.py target/packages
python3 tests/portable.py target/packages/celforge-test.zip
```

Omit `--features editor` to build only the CLI. Run `target/release/celforge` for JSON lines or `target/release/celforge mcp` for MCP stdio. Open a project with `target/release/cel-editor FILE`.

The four tools are edit, inspect, view and export. Use `{"tool":"inspect","help":"cinema"}` for cinematic operations. Session metrics report bytes and elapsed time, without estimating provider tokens.

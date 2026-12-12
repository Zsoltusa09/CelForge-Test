# CelForge Test

The CelForge Test skill uses **Pixel-Art-216** as its visual target. Before starting, the agent must inspect four overview sheets covering all 256 images, then open the closest originals and relevant motion sequences. It checks the animation against them again before delivery.

The [reference collection](.agents/skills/celforge-test/references/Pixel-Art-216) contains AI-generated images and 16 ordered sequences. The supplied pack does not specify a separate artwork license. The Rust editor, CLI and MCP adapter come from [CelForge Cinematics](https://github.com/Zsoltusa09/CelForge-Cinematics) at commit 84f95af.

[Download the skill](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-2/celforge-test.zip) · [Linux editor and CLI](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-2/CelForge-Test-linux-x86_64.zip) · [Checksums](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-2/SHA256SUMS.txt)

## Use the skill

Use an agent with local image viewing. Extract the entire ZIP into a fresh project's `.agents/skills/` directory and start a new session with `$celforge-test`. For an isolated comparison, keep the other CelForge skills out of that session. The ZIP includes the Linux x86-64 CLI and a Python 3 launcher. On other platforms set `CELFORGE_TEST_BIN` to your own Test build.

For comparison, the [earlier skill without images](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/downloads-test-1/celforge-test.zip) remains available.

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

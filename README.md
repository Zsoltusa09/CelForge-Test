# CelForge Test

The CelForge Test skill uses **Pixel-Art-216** as its visual target. Before starting, the agent must inspect four overview sheets covering all 256 images, then open the closest originals and relevant motion sequences. After studying the pack, the agent uses ImageGen only to create project-specific character, location, lighting and prop studies. These become the primary visual targets. All production pixels must be created independently in CelForge.

The skill requires detailed cinematic realism, lighting and shadows across the whole scene, and dedicated work on every asset and transition. The [planning agent](.agents/skills/celforge-test/PLANNER.md) maps the original script to shots, camera moves, colors and light. A dedicated [drawing agent](.agents/skills/celforge-test/DRAWING.md) works asset by asset at high native resolution and handles every repair. Two consecutive clean reviews of the same export are required. A separate vision agent follows [the reviewer brief](.agents/skills/celforge-test/REVIEWER.md) at the first lit frame, motion, repair and final export stages. The host must provide ImageGen and support delegation or a separate review session. These are instructions for the agent. The renderer does not automatically judge visual quality.

The [reference collection](.agents/skills/celforge-test/references/Pixel-Art-216) contains AI-generated images and 16 ordered sequences. The supplied pack does not specify a separate artwork license. The Rust editor, CLI and MCP adapter come from [CelForge Cinematics](https://github.com/Zsoltusa09/CelForge-Cinematics) at commit 84f95af.

[Download the three-agent upgrade](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/three-agent-upgrade/celforge-test-upgrade.zip) · [Linux editor and CLI](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/three-agent-upgrade/CelForge-Test-linux-x86_64.zip) · [Checksums](https://raw.githubusercontent.com/Zsoltusa09/CelForge-Test/three-agent-upgrade/SHA256SUMS.txt)

## Use the skill

For an existing CelForge Test installation with Pixel-Art-216, extract the upgrade into `.agents/skills/` and replace the included files in `celforge-test/`. The upgrade installs the planner, updated guides, launcher and Linux x86-64 CLI. Keep the existing reference folder. If `CELFORGE_TEST_BIN` points to a custom build, update that build too.

For a new installation, build the full skill ZIP from source below. Use an agent with local image viewing. Extract the entire ZIP into a fresh project's `.agents/skills/` directory and start a new session with `$celforge-test`. For an isolated comparison, keep the other CelForge skills out of that session. The ZIP includes the Linux x86-64 CLI and a Python 3 launcher. On other platforms set `CELFORGE_TEST_BIN` to your own Test build.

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

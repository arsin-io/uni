# uni

A small native text workspace for Apple Silicon Macs. Add a folder as a workspace, open a UTF-8 file, or start with an untitled tab. Each workspace keeps its own navigator, documents and editing state. Edits stay in memory; Uni does not save files.

## Run

From the repository root, with Nix and flakes enabled:

```sh
nix develop
cargo run
```

The first build downloads Rune and its dependencies. The shell supplies Rust 1.99.1 and the macOS SDK.

## Develop

Run these inside `nix develop`:

```sh
cargo build --locked
cargo fmt --check
cargo clippy --locked
```

`src/main.rs` sets up the native window and menus. `src/ui.rs` draws the shell and editor; `src/app.rs` owns workspaces, documents and their editing state. Directory reads live in `src/directory.rs`.

When updating Rune in `Cargo.toml`, keep its dependency patches at the same revision and update `Cargo.lock`. See [AGENTS.md](AGENTS.md) for development principles.

## Inspect the UI

```sh
./scripts/screenshots.sh
cargo run -- --tree target/welcome.json --snap target/welcome.png
```

The script opens a standalone document and adds two temporary sample workspaces through Rune’s scripted picker, writing five PNGs to [screenshots/](screenshots/): welcome, standalone document, navigator expanded, navigator collapsed, and multiple workspaces. Headless captures reserve space for the native traffic lights. Use `cargo run` to inspect the actual window controls and pickers.

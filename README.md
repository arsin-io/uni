# uni

An experimental environment for manipulating information through text.

Uni explores how content can be navigated, understood, transformed and composed by humans and machines.

![Uni editing a workspace with the Composition inspector open](screenshots/readme.png)

## Capabilities

- Independent workspaces
- A Kakoune editing session per workspace
- File navigation and document tabs
- Language-aware code composition

Editing is a real [Kakoune](https://kakoune.org) session, not a reimplementation. Uni draws the
session's surface through Rune and forwards keys, mouse, paste and resize; Kakoune keeps the
buffers, undo history, configuration, commands and key bindings, and owns saving.

Built with Rust and Rune.

See [DESIGN.md](DESIGN.md) for the principles and experiments guiding its evolution.

## Usage

Start with **Open folder** or **Scratch buffer**. Opening a folder starts its workspace's Kakoune
session; the navigator opens files into it. Kakoune's own commands work as usual, including
`:edit` with tab completion.

Use `:w` to save. Closing a document, a workspace or Uni ends the session, which discards whatever
Kakoune has not saved, so Uni always asks first.

## Run

```sh
nix develop
cargo run
```

## Develop

```sh
cargo build --locked
cargo fmt --check
cargo clippy --locked --all-targets
cargo test --locked
```

## Inspect

```sh
./scripts/screenshots.sh
```

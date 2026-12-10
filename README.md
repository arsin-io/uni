# uni

An experimental environment for manipulating information through text.

Uni explores how content can be navigated, understood, transformed and composed by humans and machines.

![Uni editing a workspace with the Composition inspector open](screenshots/readme.png)

## Capabilities

- Independent workspaces
- File navigation and text editing
- Document tabs
- Language-aware code composition

Built with Rust and Rune.

See [DESIGN.md](DESIGN.md) for the principles and experiments guiding its evolution.

## Run

```sh
nix develop
cargo run
```

## Develop

```sh
cargo build --locked
cargo fmt --check
cargo clippy --locked
```

## Inspect

```sh
./scripts/screenshots.sh
```

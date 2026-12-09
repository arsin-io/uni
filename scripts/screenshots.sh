#!/bin/sh
# Run from the Nix development shell. The sample workspaces exist only for this capture.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked
root=$(pwd)
binary=${CARGO_TARGET_DIR:-$root/target}/debug/uni
case "$binary" in /*) ;; *) binary="$root/$binary";; esac
out="$root/screenshots"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/uni/src" "$work/uni/tests" "$work/journal/entries"
cd "$work"
cat > uni/src/main.rs <<'RS'
use rune::{App, AppSpec};

fn main() {
    let workspace = AppSpec::new("uni", (980.0, 580.0), Uni::default, view);
    App::new(workspace).run();
}
RS
printf '%s\n' '[package]' 'name = "uni"' 'version = "0.1.0"' > uni/Cargo.toml
touch uni/src/app.rs uni/src/ui.rs uni/flake.nix uni/README.md
printf '%s\n' '# Journal' '' 'Notes for later.' > journal/README.md
printf '%s\n' '# Today' '' 'A second workspace keeps its own document.' > journal/entries/today.md
cat > steps.json <<'JSON'
[
  {"t":0.30,"type":"tap","key":"open-file"},
  {"t":0.50,"type":"file-dialog","path":"uni/src/main.rs"},
  {"t":1.25,"type":"key","name":"o","cmd":true,"shift":true},
  {"t":1.45,"type":"file-dialog","path":"uni"},
  {"t":2.00,"type":"tap","key":"entry-src"},
  {"t":2.30,"type":"tap","key":"entry-Cargo.toml"},
  {"t":2.65,"type":"tap","key":"entry-src/main.rs"},
  {"t":2.90,"type":"move","x":900,"y":490},
  {"t":3.70,"type":"key","name":"b","cmd":true},
  {"t":4.75,"type":"key","name":"o","cmd":true,"shift":true},
  {"t":4.95,"type":"file-dialog","path":"journal"},
  {"t":5.35,"type":"tap","key":"entry-entries"},
  {"t":5.60,"type":"tap","key":"entry-entries/today.md"},
  {"t":5.90,"type":"move","x":900,"y":490}
]
JSON
capture() {
    "$binary" --script steps.json --at "$1" --snap "$out/$2.png" --scale 1.5 --theme light
}
capture 0.0 welcome
capture 0.95 standalone
capture 3.45 expanded
capture 4.45 collapsed
capture 6.20 workspaces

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
    let spec = AppSpec::new(
        "uni",
        (980.0, 580.0),
        Uni::default,
        view,
    );
    App::new(spec).run();
}
RS
printf '%s\n' '[package]' 'name = "uni"' 'version = "0.1.0"' > uni/Cargo.toml
touch uni/src/app.rs uni/src/ui.rs uni/src/kakoune.rs uni/flake.nix
printf '%s\n' '# Journal' '' 'Notes for later.' > journal/README.md
printf '%s\n' '# Today' '' 'A second workspace keeps its own document.' > journal/entries/today.md
cat > steps.json <<'JSON'
[
  {"t":0.30,"type":"tap","key":"open-folder"},
  {"t":0.50,"type":"file-dialog","path":"uni"},
  {"t":2.50,"type":"tap","key":"entry-src"},
  {"t":2.80,"type":"tap","key":"entry-src/main.rs"},
  {"t":3.20,"type":"type","text":":delete-buffer *scratch*","every":0.02},
  {"t":3.90,"type":"key","name":"Enter"},
  {"t":4.40,"type":"tap","key":"toggle-composition"},
  {"t":4.80,"type":"move","x":900,"y":490},
  {"t":5.60,"type":"key","name":"b","cmd":true},
  {"t":6.00,"type":"move","x":900,"y":490},
  {"t":6.80,"type":"key","name":"o","cmd":true,"shift":true},
  {"t":7.00,"type":"file-dialog","path":"journal"},
  {"t":7.80,"type":"tap","key":"entry-entries"},
  {"t":8.10,"type":"tap","key":"entry-entries/today.md"},
  {"t":8.50,"type":"type","text":":delete-buffer *scratch*","every":0.02},
  {"t":9.20,"type":"key","name":"Enter"},
  {"t":9.60,"type":"move","x":900,"y":490}
]
JSON
capture() {
    "$binary" --script steps.json --at "$1" --snap "$out/$2.png" --scale 1.5 --theme light
}
capture 0.0 welcome
capture 5.00 readme
capture 6.30 collapsed
capture 10.20 workspaces

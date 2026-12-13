//! Paint the display atoms Kakoune sent; no editable Rune text model.
use crate::{
    app::Uni,
    kakoune::{Atom, Coord, Face, Line, Session},
};
use rune::{Color, Drag, El, Key, KeyEvent, Phase, TextStyle, col, el, row, text};
use serde_json::json;
use unicode_width::UnicodeWidthStr;

use rune::color::hex;

const ROW: f32 = 20.0;

fn mono(weight: f32) -> TextStyle {
    TextStyle::new(14.0, weight).mono().lh(ROW)
}

/// Kakoune addresses text in fixed-width cells, so columns, the cursor and hit tests all depend
/// on the mono face's real advance. Measure it instead of assuming 0.6 em: this face advances
/// 0.618 em at 14 pt, and an atom box narrower than its own text makes every run split at a
/// cursor or selection restart on the grid, shifting the rest of the line.
fn cell() -> f32 {
    static CELL: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *CELL.get_or_init(|| {
        let sample = "0".repeat(64);
        rune::text::advance(&sample, mono(400.0)) / sample.len() as f32
    })
}

fn color(name: &str, default: Color) -> Color {
    let rgb = match name {
        "black" => "#222224",
        "red" => "#b14646",
        "green" => "#507446",
        "yellow" => "#926d25",
        "blue" => "#415c9d",
        "magenta" => "#864b85",
        "cyan" => "#377982",
        "white" => "#f4f4f4",
        "bright-black" => "#737373",
        "bright-red" => "#cf5353",
        "bright-green" => "#60894e",
        "bright-yellow" => "#b98b35",
        "bright-blue" => "#607bb3",
        "bright-magenta" => "#ae70a2",
        "bright-cyan" => "#498e96",
        "bright-white" => "#ffffff",
        other => other,
    };
    hex(rgb).unwrap_or(default)
}
fn colors(face: &Face, base: (Color, Color)) -> (Color, Color) {
    let fg = color(&face.fg, base.0);
    let bg = color(&face.bg, base.1);
    if face.attributes.iter().any(|a| a == "reverse") {
        (bg, fg)
    } else {
        (fg, bg)
    }
}
fn defaults() -> (Color, Color) {
    (hex("#29292b").unwrap(), Color::WHITE)
}
fn line(atoms: &[Atom], base: (Color, Color)) -> El {
    row()
        .h(ROW)
        .center_y()
        .fill(base.1)
        .children(atoms.iter().map(|atom| {
            let (mut fg, bg) = colors(&atom.face, base);
            let has = |name: &str| atom.face.attributes.iter().any(|a| a == name);
            let mut style = mono(if has("bold") { 650.0 } else { 400.0 });
            if has("italic") {
                style = style.italic();
            }
            if has("dim") {
                fg = fg.alpha(0.65);
            }
            let content = atom.contents.replace('\n', " ");
            let width = content.width() as f32 * cell();
            row()
                .w(width)
                .h(ROW)
                .fill(bg)
                .center_y()
                .child(text(content).font(style).color(fg))
                .children(
                    (has("underline") || has("double_underline") || has("curly_underline"))
                        .then(|| el().absolute(0.0, ROW - 2.0).size(width, 1.0).fill(fg)),
                )
        }))
}
pub fn literal(value: &str) -> String {
    value
        .replace('<', "<lt>")
        .replace('\n', "<ret>")
        .replace('\t', "<tab>")
}
fn key(ev: &KeyEvent, base: Option<char>) -> Option<String> {
    if ev.mods.cmd {
        return None;
    }
    let special = match &ev.key {
        Key::Text(value) if !ev.mods.ctrl && !ev.mods.alt => return Some(literal(value)),
        Key::Text(value) => base.map(|c| c.to_string()).unwrap_or_else(|| value.clone()),
        Key::Enter => "ret".into(),
        Key::Escape => "esc".into(),
        Key::Tab => "tab".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "del".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        Key::Insert => "ins".into(),
        Key::Function(n) => format!("F{n}"),
        _ => return None,
    };
    let mut mods = String::new();
    if ev.mods.ctrl {
        mods.push_str("c-");
    }
    if ev.mods.alt {
        mods.push_str("a-");
    }
    if ev.mods.shift {
        mods.push_str("s-");
    }
    Some(format!("<{mods}{special}>"))
}
fn position(anchor: Coord, style: &str, rows: usize, height: usize) -> f32 {
    let max = rows.saturating_sub(height);
    let anchor = anchor.line.max(0) as usize;
    let at = match style {
        "prompt" | "search" => max,
        "modal" => max / 2,
        "inlineAbove" => anchor.saturating_sub(height),
        _ if anchor + 1 + height > rows => anchor.saturating_sub(height),
        _ => anchor + 1,
    };
    at.min(max) as f32 * ROW
}
fn length(line: &Line) -> usize {
    line.iter().map(|a| a.contents.width()).sum()
}
pub fn view(editor: &Session, id: usize) -> El {
    let screen = &editor.screen;
    let (rows, cols) = editor.size;
    let width = cols as f32 * cell();
    let base = colors(&screen.face, defaults());
    let mut area = col()
        .key(format!("editor-{id}"))
        .label("Kakoune editor")
        .focusable(true)
        .ime_cursor()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .clip_rounded(0.0)
        .fill(base.1)
        .on_layout(move |s: &mut Uni, rect| {
            if s.active_ws == Some(id)
                && let Some(e) = s.editor_mut()
            {
                e.resize(
                    ((rect[3] / ROW).floor() as usize).max(1),
                    ((rect[2] / cell()).floor() as usize).max(1),
                );
            }
        })
        .on_key(|s: &mut Uni, ev, tx| {
            if let Some(encoded) = key(ev, tx.key_base())
                && let Some(e) = s.editor()
            {
                e.rpc("keys", json!([encoded]));
                true
            } else {
                false
            }
        })
        .on_paste(|s: &mut Uni, value, _| {
            if let Some(e) = s.editor() {
                e.rpc("paste", json!([value]));
            }
        })
        .on_drag(move |s: &mut Uni, d: &mut Drag, tx| {
            if let Some(e) = s.editor() {
                let (r, c) = ((d.y / ROW).floor() as i32, (d.x / cell()).floor() as i32);
                match d.phase {
                    Phase::Down => {
                        tx.focus(format!("editor-{id}"), false);
                        e.rpc("mouse_press", json!(["left", r, c]));
                    }
                    Phase::Move => e.rpc("mouse_move", json!([r, c])),
                    Phase::Up => e.rpc("mouse_release", json!(["left", r, c])),
                }
            }
        })
        .on_wheel(|s: &mut Uni, w, _| {
            if w.dy == 0.0 {
                return false;
            }
            if let Some(e) = s.editor() {
                let delta = (-w.dy / ROW).round();
                e.rpc(
                    "scroll",
                    json!([
                        if delta == 0.0 {
                            -w.dy.signum() as i32
                        } else {
                            delta as i32
                        },
                        (w.y / ROW) as i32,
                        (w.x / cell()) as i32
                    ]),
                );
            }
            true
        })
        .children(screen.lines.iter().take(rows).map(|l| line(l, base)));
    if screen.cursor.line >= 0 && screen.cursor.column >= 0 && screen.prompt_cursor < 0 {
        area = area.child(
            el().absolute(
                screen.cursor.column as f32 * cell(),
                screen.cursor.line as f32 * ROW,
            )
            .size(cell(), ROW)
            .border(1.0, base.0.alpha(0.65)),
        );
    }
    if let Some(menu) = &screen.menu {
        let n = menu.items.len().min(rows / 2).min(10);
        let start = (menu.selected.max(0) as usize + 1)
            .saturating_sub(n)
            .min(menu.items.len().saturating_sub(n));
        let mw = ((menu
            .items
            .iter()
            .skip(start)
            .take(n)
            .map(length)
            .max()
            .unwrap_or(1)
            + 2) as f32
            * cell())
        .min(width);
        let x = (menu.anchor.column as f32 * cell()).clamp(0.0, (width - mw).max(0.0));
        let bg = colors(&menu.face, base);
        area =
            area.child(
                col()
                    .key("kak-menu")
                    .absolute(x, position(menu.anchor, &menu.style, rows, n))
                    .w(mw)
                    .fill(bg.1)
                    .clip_rounded(3.0)
                    .border(1.0, base.0.alpha(0.18))
                    .children(menu.items.iter().enumerate().skip(start).take(n).map(
                        |(i, item)| {
                            let face = if i as i32 == menu.selected {
                                colors(&menu.selected_face, bg)
                            } else {
                                bg
                            };
                            line(item, face).key(format!("kak-menu-{i}")).on_press(
                                move |s: &mut Uni| {
                                    if let Some(e) = s.editor() {
                                        e.rpc("menu_select", json!([i]));
                                    }
                                },
                            )
                        },
                    )),
            );
    }
    if let Some(info) = &screen.info {
        let n = (info.lines.len() + 1).min(rows.max(1));
        let bg = colors(&info.face, base);
        let iw = ((info
            .lines
            .iter()
            .chain([&info.title])
            .map(length)
            .max()
            .unwrap_or(1)
            + 2) as f32
            * cell())
        .min(width);
        let x = if info.style == "menuDoc" {
            width - iw
        } else {
            (info.anchor.column as f32 * cell()).clamp(0.0, (width - iw).max(0.0))
        };
        area = area.child(
            col()
                .key("kak-info")
                .absolute(x, position(info.anchor, &info.style, rows, n))
                .w(iw)
                .fill(bg.1)
                .clip_rounded(3.0)
                .border(1.0, base.0.alpha(0.2))
                .children(
                    std::iter::once(&info.title)
                        .chain(&info.lines)
                        .take(n)
                        .map(|l| line(l, bg)),
                ),
        );
    }
    let sf = colors(&screen.status_face, base);
    // Kakoune draws the prompt and message from the left and the mode line at the right edge,
    // overwriting the message when there is no room, so keep the mode and clip the message.
    let mut status = row()
        .key("kak-status")
        .w_full()
        .h(ROW)
        .fill(sf.1)
        .clip_rounded(0.0)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(ROW)
                .clip_rounded(0.0)
                .child(line(&screen.prompt, sf))
                .child(line(&screen.content, sf)),
        )
        .child(line(&screen.mode, sf));
    if screen.prompt_cursor >= 0 {
        let x = (length(&screen.prompt) + screen.prompt_cursor as usize) as f32 * cell();
        status = status.child(el().absolute(x, 0.0).size(1.5, ROW).fill(sf.0));
    }
    col()
        .key("kak-surface")
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .px(12.0)
        .pb(6.0)
        .child(area)
        .child(status)
}

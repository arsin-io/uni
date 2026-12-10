use rune::{
    Color, Cursor, Cx, Drag, El, Icon, Phase, ScrollSource, TextStyle, Tx, col, el, icon, oklch,
    row, text,
};

use crate::app::{Document, NAV_MAX_WIDTH, NAV_MIN_WIDTH, Notice, Uni, name};
use crate::composition::{Group, Stats};
use crate::directory::Directory;
use std::path::Path;

pub const CHROME: f32 = 40.0;
const NAV_HANDLE: f32 = 6.0;
const TAB_BAR: f32 = 41.0;

fn gray(lightness: f32) -> Color {
    oklch(lightness, 0.0, 0.0)
}

macro_rules! glyph {
    ($name:ident, $path:literal) => {
        static $name: Icon = Icon { name: stringify!($name), view: 24.0,
            body: concat!(r#"<path fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" d=""#, $path, r#""/>"#) };
    };
}
glyph!(FOLDER, "M2 6h7l2 3h11v11H2z");
glyph!(FOLDER_PLUS, "M2 6h7l2 3h11v11H2z M9 15h6 M12 12v6");
glyph!(FILE, "M5 3h9l5 5v13H5z M14 3v5h5");
glyph!(NEW, "M5 3h9l5 5v13H5z M14 3v5h5 M9 14h6 M12 11v6");
glyph!(RIGHT, "M9 6l6 6-6 6");
glyph!(DOWN, "M6 9l6 6 6-6");
glyph!(CLOSE, "M6 6l12 12 M18 6L6 18");
glyph!(HOME, "M5 5h14 M4 9h16v10H4z");
glyph!(SEARCH, "M10.5 5.5a5 5 0 1 1-.001 0 M14.2 14.2l5.8 5.8");
glyph!(INSPECTOR, "M3 5h18v14H3z M15 5v14");
glyph!(REFRESH, "M19 10a7 7 0 1 0 0 5 M19 5v5h-5");
glyph!(PLUS, "M12 5v14 M5 12h14");

fn label(value: impl Into<String>, size: f32, weight: f32) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight))
        .color(gray(0.28))
}

fn button(key: &str, name: &str) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .radius(5.0)
        .hover(gray(0.95))
        .press(gray(0.91))
        .center_y()
}

fn welcome_action(
    key: &str,
    name: &str,
    glyph: &'static Icon,
    hint: &str,
    action: fn(&mut Uni, &mut Tx),
) -> El {
    button(key, name)
        .h(36.0)
        .px(11.0)
        .gap(12.0)
        .on_press(action)
        .child(icon(glyph, 19.0).color(gray(0.51)))
        .child(label(name, 14.0, 400.0).grow(1.0))
        .child(label(hint, 12.0, 400.0).color(gray(0.57)))
}

fn welcome(height: f32) -> El {
    let group = col()
        .key("welcome")
        .w_full()
        .max_w(370.0)
        .child(
            label("uni", 30.0, 650.0)
                .font(TextStyle::new(30.0, 650.0).tracking(-1.8))
                .ml(10.0)
                .mb(22.0),
        )
        .child(welcome_action(
            "add-workspace",
            "Add workspace",
            &FOLDER_PLUS,
            "⌘ ⇧ O",
            Uni::pick_workspace,
        ))
        .child(welcome_action(
            "open-file",
            "Open file",
            &FILE,
            "⌘ O",
            Uni::pick_file,
        ))
        .child(welcome_action(
            "new-file",
            "New file",
            &NEW,
            "⌘ N",
            Uni::new_file,
        ));
    col()
        .w_full()
        .h_full()
        .items_center()
        .px(16.0)
        .pt(((height - CHROME - 12.0) * 0.19).max(12.0))
        .child(group)
}

fn navigator(s: &Uni) -> El {
    let pane = col()
        .key("navigator")
        .role("navigation")
        .label("Workspace")
        .w(if s.nav { s.nav_width - NAV_HANDLE } else { 0.0 })
        .h_full()
        .clip_soft(0.0);
    if !s.nav {
        return pane;
    }
    let actions = col()
        .key("navigator-actions")
        .mb(16.0)
        .child(navigator_action(
            "nav-add-workspace",
            "Add workspace",
            &FOLDER_PLUS,
            Uni::pick_workspace,
        ));
    let inner = col()
        .w(s.nav_width - NAV_HANDLE)
        .pr(9.0)
        .pt(8.0)
        .child(actions);
    let Some(workspace) = s.workspace() else {
        return pane.child(inner);
    };
    let Some(directory) = &workspace.directory else {
        return pane.child(inner);
    };
    let mut rows = Vec::new();
    let selected = workspace
        .docs
        .iter()
        .find(|d| Some(d.id) == workspace.active)
        .and_then(|d| d.path.as_deref());
    directory_rows(directory, &directory.root, 0, selected, &mut rows);
    let path = directory.root.clone();
    let root = button("workspace-root", &name(&path))
        .h(30.0)
        .px(8.0)
        .gap(6.0)
        .child(label(name(&path), 13.0, 600.0).truncate().grow(1.0))
        .child(chevron(directory.expanded.contains_key(&path)))
        .on_press(move |s: &mut Uni| s.toggle_dir(&path));
    pane.child(
        inner.h_full().child(root).child(
            col()
                .key("tree")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .children(rows),
        ),
    )
}

fn navigator_action(
    key: &str,
    name: &str,
    glyph: &'static Icon,
    action: fn(&mut Uni, &mut Tx),
) -> El {
    button(key, name)
        .h(28.0)
        .gap(7.0)
        .px(8.0)
        .on_press(action)
        .child(icon(glyph, 15.0).color(gray(0.52)))
        .child(label(name, 12.5, 400.0))
}

fn nav_resizer() -> El {
    el().key("nav-resizer")
        .w(NAV_HANDLE)
        .h_full()
        .hit()
        .cursor(Cursor::ResizeEw)
        .on_drag(|s: &mut Uni, d: &mut Drag, tx| match d.phase {
            Phase::Down => {
                d.data = s.nav_width;
                tx.set_cursor(Some(Cursor::ResizeEw));
            }
            Phase::Move => {
                s.nav_width = (d.data + d.dx).clamp(NAV_MIN_WIDTH, NAV_MAX_WIDTH);
            }
            Phase::Up => {
                if d.cancelled() {
                    s.nav_width = d.data;
                }
                tx.set_cursor(None);
            }
        })
}

fn chevron(open: bool) -> El {
    icon(if open { &DOWN } else { &RIGHT }, 12.0).color(gray(0.55))
}

fn directory_rows(
    directory: &Directory,
    parent: &Path,
    depth: usize,
    selected: Option<&Path>,
    rows: &mut Vec<El>,
) {
    let Some(entries) = directory.expanded.get(parent) else {
        return;
    };
    for entry in entries {
        let path = entry.path.clone();
        let name = name(&path);
        let relative = path.strip_prefix(&directory.root).unwrap_or(&path);
        let key = format!(
            "entry-{}",
            relative.as_os_str().as_encoded_bytes().escape_ascii()
        );
        let open = directory.expanded.contains_key(&path);
        let dir = entry.directory;
        let selected_file = !dir && selected == Some(entry.target.as_deref().unwrap_or(&path));
        let row = button(&key, &name)
            .h(26.0)
            .pl(9.0 + depth as f32 * 13.0)
            .pr(5.0)
            .gap(6.0)
            .fill(if selected_file {
                gray(0.926)
            } else {
                Color::TRANSPARENT
            })
            .child(if dir {
                chevron(open)
            } else {
                icon(&FILE, 14.0).color(gray(0.59))
            })
            .child(label(name, 12.5, if selected_file { 550.0 } else { 400.0 }).truncate())
            .on_press(move |s: &mut Uni, tx: &mut Tx| {
                if dir {
                    s.toggle_dir(&path);
                } else {
                    s.open_file(&path, tx);
                }
            });
        rows.push(row);
        if dir && open {
            directory_rows(directory, &entry.path, depth + 1, selected, rows);
        }
    }
}

fn editor(d: &Document, height: f32) -> El {
    let id = d.id;
    let offset = d.scroll_y.clone();
    let field = rune::text_input(&d.edit, TextStyle::new(13.5, 400.0).mono().lh(21.0))
        .key(format!("editor-{id}"))
        .label(d.title.clone())
        .w_full()
        .min_h(height)
        .padding(22.0)
        .color(gray(0.29))
        .caret(gray(0.35), gray(0.82).alpha(0.65))
        .return_inserts_newline(true)
        .on_edit_opt(move |s: &mut Uni| s.edit_mut(id));
    col()
        .key(format!("page-{id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .on_scroll_offset(move |pos| {
            // Initial layout reports a zero offset before a restore lands; keep the saved one.
            if pos.source != ScrollSource::None {
                offset.set(pos.offset[1]);
            }
        })
        .child(field)
}

fn tab_row(key: String, active: bool, children: impl IntoIterator<Item = El>) -> El {
    row()
        .key(key)
        .w(136.0)
        .h(28.0)
        .center_y()
        .hover_group_pointer()
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(6.0)
                .fill(if active {
                    gray(0.94)
                } else {
                    Color::TRANSPARENT
                })
                .group_fill(gray(0.95))
                .a11y_hidden(),
        )
        .child(
            row()
                .h_full()
                .w_full()
                .center_y()
                .pl(8.0)
                .pr(2.0)
                .children(children),
        )
}

fn workspace_tabs(s: &Uni) -> El {
    let tabs = s.workspaces.iter().map(|w| {
        let id = w.id;
        let active = s.active_ws == Some(id);
        let title = w.label();
        let name = button(&format!("ws-tab-{id}"), &title)
            .hover(Color::TRANSPARENT)
            .press(Color::TRANSPARENT)
            .h_full()
            .min_w(0.0)
            .grow(1.0)
            .pl(0.0)
            .on_press(move |s: &mut Uni, tx: &mut Tx| s.select_workspace(id, tx))
            .gap(5.0)
            .child(icon(&FOLDER, 13.0).color(gray(0.53)))
            .child(label(&title, 12.5, 400.0).truncate().color(gray(0.40)));
        let close = button(&format!("ws-close-{id}"), &format!("Close {title}"))
            .hover(Color::TRANSPARENT)
            .press(Color::TRANSPARENT)
            .size(20.0, 21.0)
            .center()
            .on_press(move |s: &mut Uni, tx: &mut Tx| s.request_close_workspace(id, tx))
            .child(icon(&CLOSE, 11.0).color(gray(0.57)));
        tab_row(format!("workspace-tab-{id}"), active, [name, close])
    });
    row()
        .key("workspace-tabs")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll_x()
        .scroll_x_wheel(true)
        .child(row().h_full().center_y().gap(4.0).children(tabs))
}

fn tabs(s: &Uni) -> El {
    let active_doc = s.active_doc();
    let tabs = s.docs().iter().map(|d| {
        let id = d.id;
        let active = active_doc == Some(id);
        let name = button(&format!("tab-{id}"), &d.title)
            .hover(Color::TRANSPARENT)
            .press(Color::TRANSPARENT)
            .h_full()
            .min_w(0.0)
            .grow(1.0)
            .pl(0.0)
            .on_press(move |s: &mut Uni, tx: &mut Tx| s.activate(id, tx))
            .gap(5.0)
            .child(icon(&FILE, 13.0).color(gray(0.53)))
            .child(label(&d.title, 12.5, 400.0).truncate().color(gray(0.40)))
            .children(
                d.modified()
                    .then(|| el().size(4.5, 4.5).radius(2.25).fill(gray(0.55))),
            );
        let close = button(&format!("close-{id}"), &format!("Close {}", d.title))
            .hover(Color::TRANSPARENT)
            .press(Color::TRANSPARENT)
            .size(20.0, 21.0)
            .center()
            .on_press(move |s: &mut Uni, tx: &mut Tx| s.request_close(id, tx))
            .child(icon(&CLOSE, 11.0).color(gray(0.57)));
        tab_row(format!("document-{id}"), active, [name, close])
    });
    let new_tab = button("new-tab", "New file")
        .size(24.0, 24.0)
        .center()
        .on_press(Uni::new_file)
        .child(icon(&PLUS, 13.0).color(gray(0.53)));
    surface_header(
        "tabs",
        row()
            .h_full()
            .min_w(0.0)
            .grow(1.0)
            .scroll_x()
            .scroll_x_wheel(true)
            .children(active_doc.map(|_| {
                row()
                    .h_full()
                    .center_y()
                    .gap(4.0)
                    .children(tabs)
                    .child(new_tab)
            })),
        (!s.composition.open).then_some("toggle-composition"),
    )
}

fn surface_header(key: &'static str, contents: El, toggle: Option<&'static str>) -> El {
    col().key(key).w_full().child(
        row()
            .w_full()
            .h(TAB_BAR - 1.0)
            .center_y()
            .px(10.0)
            .child(contents)
            .children(toggle.map(|key| {
                button(key, "Toggle composition inspector")
                    .size(24.0, 24.0)
                    .center()
                    .on_press(Uni::toggle_composition)
                    .child(icon(&INSPECTOR, 15.0).color(gray(0.50)))
            })),
    )
}

fn dialog(s: &Uni, notice: &Notice) -> El {
    let message = match notice {
        Notice::Error(message) => message.clone(),
        Notice::Discard(id) => format!(
            "Discard changes to {}?",
            s.document(*id).map_or("this file", |d| &d.title)
        ),
        Notice::DiscardWorkspace(id) => format!(
            "Discard changes in {}?",
            s.workspace_label(*id)
                .unwrap_or_else(|| "this workspace".to_owned())
        ),
        Notice::Quit => "Discard all modified documents and quit?".to_owned(),
    };
    let error = matches!(notice, Notice::Error(_));
    let cancel = if error { "OK" } else { "Keep editing" };
    let buttons = row()
        .gap(8.0)
        .child(
            button("cancel", cancel)
                .default_button()
                .h(30.0)
                .px(10.0)
                .fill(gray(0.94))
                .child(label(cancel, 13.0, 500.0))
                .on_press(Uni::dismiss),
        )
        .children((!error).then(|| {
            button("discard", "Discard")
                .h(30.0)
                .px(10.0)
                .child(label("Discard", 13.0, 450.0))
                .on_press(Uni::discard)
        }));
    el().key("scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::BLACK.alpha(0.09))
        .child(
            col()
                .key("notice")
                .role("dialog")
                .label(message.clone())
                .modal_tx(true, Uni::dismiss)
                .w(332.0)
                .padding(20.0)
                .gap(16.0)
                .radius(9.0)
                .border(1.0, gray(0.88))
                .fill(Color::WHITE)
                .shadow(3.0, 12.0, Color::BLACK.alpha(0.09))
                .child(label(message, 14.0, 550.0).wrap())
                .child(buttons),
        )
}

fn surface() -> El {
    col()
        .fill(Color::WHITE)
        .radius(10.0)
        .border(1.0, gray(0.90))
        .shadow(2.0, 3.0, Color::BLACK.alpha(0.055))
        .clip_soft(10.0)
}

fn language_color(name: &str) -> Color {
    let hue = match name {
        "Rust" => 42,
        "JavaScript" => 92,
        "TypeScript" => 240,
        "HTML" => 26,
        "CSS" => 295,
        "Python" => 210,
        "TOML" => 150,
        _ => {
            name.bytes()
                .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()))
                % 360
        }
    };
    oklch(0.72, 0.065, hue as f32)
}

fn secondary(value: impl Into<String>) -> El {
    label(value, 11.5, 400.0).color(gray(0.52))
}

fn language_button(key: String, name: &str, index: usize) -> El {
    button(&key, name).on_press(move |s: &mut Uni, _: &mut Tx| s.composition.selected = Some(index))
}

// Bisect along the longer axis, balancing the line totals on either side.
fn tiles(groups: &[Group], first: usize, lines: usize, total: usize, w: f32, h: f32) -> El {
    if groups.len() == 1 {
        let g = &groups[0];
        let color = language_color(&g.name);
        let mut tile = language_button(format!("composition-tile-{first}"), &g.name, first)
            .size(w, h)
            .radius(4.0)
            .fill(color.alpha(0.18))
            .border(1.0, color.alpha(0.54))
            .hover(color.alpha(0.12))
            .clip_rounded(4.0);
        if w >= 42.0 && h >= 22.0 {
            let mut details = col().w_full().padding(5.0).gap(2.0).child(
                row()
                    .center_y()
                    .gap(4.0)
                    .child(el().size(7.0, 7.0).radius(2.0).fill(color))
                    .child(label(&g.name, 11.5, 500.0).min_w(0.0).truncate()),
            );
            if h >= 38.0 {
                let pct = format!("{:.0}%", 100.0 * lines as f64 / total as f64);
                let metric = if w >= 100.0 {
                    format!("{pct} · {lines} lines")
                } else {
                    pct
                };
                details = details.child(secondary(metric).truncate());
            }
            tile = tile.child(details);
        }
        return tile;
    }
    let mut split = 1;
    let mut left = groups[0].lines;
    while split < groups.len() - 1
        && (left + groups[split].lines).abs_diff(lines / 2) < left.abs_diff(lines / 2)
    {
        left += groups[split].lines;
        split += 1;
    }
    let horizontal = w >= h;
    let extent = if horizontal { w } else { h };
    let gap = 2.0_f32.min(extent * 0.04);
    let a = (extent - gap) * (left as f64 / lines as f64) as f32;
    let b = (extent - gap - a).max(0.0);
    let (layout, aw, ah, bw, bh) = if horizontal {
        (row(), a, h, b, h)
    } else {
        (col(), w, a, w, b)
    };
    layout
        .size(w, h)
        .gap(gap)
        .child(tiles(&groups[..split], first, left, total, aw, ah))
        .child(tiles(
            &groups[split..],
            first + split,
            lines - left,
            total,
            bw,
            bh,
        ))
}

fn table_row(
    name: &str,
    lines: usize,
    total: usize,
    color: Color,
    language: Option<usize>,
    divider: bool,
) -> El {
    let share = lines as f32 / total.max(1) as f32;
    let numeric = |text: String, width, tone| {
        row().w(width).justify_end().child(
            label(text, 11.0, 400.0)
                .font_features([(*b"tnum", 1)])
                .color(gray(tone))
                .truncate(),
        )
    };
    let base = language.map_or_else(row, |i| {
        language_button(format!("composition-group-{i}"), name, i)
    });
    col()
        .w_full()
        .children(divider.then(|| el().w_full().h(1.0).fill(gray(0.93))))
        .child(
            base.w_full()
                .h(27.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .child(if language.is_some() {
                    el().size(8.0, 8.0).radius(2.0).fill(color)
                } else {
                    icon(&FILE, 12.0).color(color)
                })
                .child(label(name, 11.5, 400.0).min_w(0.0).grow(1.0).truncate())
                .child(
                    row()
                        .w(28.0)
                        .h(3.0)
                        .radius(1.5)
                        .fill(gray(0.94))
                        .child(el().w_frac(share).h_full().radius(1.5).fill(color)),
                )
                .child(numeric(lines.to_string(), 36.0, 0.37))
                .child(numeric(format!("{:.0}%", share * 100.0), 29.0, 0.52)),
        )
}

fn composition_content(s: &Uni, stats: &Stats, width: f32) -> El {
    let groups = &stats.groups[..stats.groups.partition_point(|g| g.lines > 0)];
    let breakdown = [
        ("Code", stats.totals.code, oklch(0.70, 0.055, 240.0)),
        ("Comments", stats.totals.comments, oklch(0.78, 0.035, 160.0)),
        ("Blank", stats.totals.blanks, gray(0.86)),
    ];
    let mut body = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(4.0)
                .child(label(format!("{} lines of code", stats.totals.code), 13.0, 500.0).grow(1.0))
                .child(
                    button("refresh-composition", "Refresh composition")
                        .size(22.0, 22.0)
                        .center()
                        .on_press(Uni::refresh_composition)
                        .child(icon(&REFRESH, 13.0).color(gray(0.50))),
                ),
        )
        .child(
            row().w_full().h(5.0).gap(2.0).children(
                breakdown
                    .iter()
                    .filter(|(_, n, _)| *n > 0)
                    .map(|(_, n, color)| {
                        el().w(0.0)
                            .grow(*n as f32)
                            .h_full()
                            .radius(1.5)
                            .fill(*color)
                    }),
            ),
        );
    body = body.child(secondary(format!(
        "{} physical lines · {} files",
        stats.totals.lines(),
        stats.files
    )));
    body = body.child(secondary("Code distribution").mt(10.0)).child(
        col()
            .w_full()
            .padding(4.0)
            .border(1.0, gray(0.90))
            .radius(6.0)
            .children((!groups.is_empty()).then(|| {
                tiles(
                    groups,
                    0,
                    stats.totals.code,
                    stats.totals.code,
                    width - 10.0,
                    108.0,
                )
            }))
            .children(
                groups
                    .is_empty()
                    .then(|| secondary("No source lines to distribute")),
            ),
    );
    let table = col()
        .w_full()
        .border(1.0, gray(0.90))
        .radius(5.0)
        .clip_rounded(5.0);
    let (heading, total, table) =
        if let Some(g) = s.composition.selected.and_then(|i| stats.groups.get(i)) {
            (
                button("composition-back", "Back to languages")
                    .on_press(|s: &mut Uni, _: &mut Tx| s.composition.selected = None)
                    .child(secondary(format!("‹  {}", g.name)).truncate()),
                g.lines,
                table
                    .key("composition-files")
                    .children(g.files.iter().enumerate().map(|(j, report)| {
                        table_row(
                            &report.name.to_string_lossy(),
                            report.stats.code,
                            g.lines,
                            language_color(&g.name),
                            None,
                            j > 0,
                        )
                    })),
            )
        } else {
            (
                secondary("Languages"),
                stats.totals.code,
                table
                    .key("composition-languages")
                    .children(stats.groups.iter().enumerate().map(|(i, g)| {
                        table_row(
                            &g.name,
                            g.lines,
                            stats.totals.code,
                            language_color(&g.name),
                            Some(i),
                            i > 0,
                        )
                    }))
                    .children(
                        stats
                            .groups
                            .is_empty()
                            .then(|| secondary("No recognized source files").padding(6.0)),
                    ),
            )
        };
    body.child(
        row()
            .w_full()
            .mt(10.0)
            .center_y()
            .child(heading.min_w(0.0).grow(1.0))
            .child(secondary(format!("{total} lines"))),
    )
    .child(table)
    .child(secondary("Line breakdown").mt(10.0))
    .children(breakdown.map(|(name, count, color)| {
        row()
            .center_y()
            .gap(6.0)
            .child(el().size(7.0, 7.0).radius(2.0).fill(color))
            .child(secondary(name).grow(1.0))
            .child(secondary(count.to_string()))
    }))
}

fn composition_panel(s: &Uni, width: f32) -> El {
    let close = button("composition-close", "Close Composition")
        .size(20.0, 21.0)
        .center()
        .on_press(Uni::toggle_composition)
        .child(icon(&CLOSE, 11.0).color(gray(0.57)));
    let name = row()
        .grow(1.0)
        .center_y()
        .gap(5.0)
        .child(icon(&INSPECTOR, 13.0).color(gray(0.53)))
        .child(label("Composition", 12.5, 400.0).color(gray(0.40)));
    let tab = tab_row("composition-tab".into(), true, [name, close]);
    let content = match (s.workspace(), &s.composition.result) {
        (None, _) => secondary("Select a workspace to see its composition.").wrap(),
        (_, None) => secondary("Scanning…"),
        (_, Some(Err(message))) => secondary(message).wrap(),
        (_, Some(Ok(stats))) => composition_content(s, stats, width - 26.0),
    };
    surface()
        .key("composition")
        .w(width)
        .h_full()
        .ml(8.0)
        .child(surface_header(
            "composition-header",
            row().grow(1.0).child(tab),
            Some("collapse-composition"),
        ))
        .child(
            col()
                .w_full()
                .min_h(0.0)
                .grow(1.0)
                .scroll(rune::ScrollSpec::default())
                .child(col().w_full().padding(12.0).child(content)),
        )
}

pub fn view(s: &Uni, cx: &mut Cx<Uni>) -> El {
    let inset = cx.chrome_insets().leading + 8.0;
    let home_selected = s.active_ws.is_none();
    let controls = row()
        .key("controls")
        .pl(inset)
        .gap(2.0)
        .center_y()
        .child(
            button("home", "Home")
                .size(28.0, 28.0)
                .center()
                .fill(if home_selected {
                    gray(0.94)
                } else {
                    Color::TRANSPARENT
                })
                .on_press(Uni::home)
                .child(icon(&HOME, 16.0).color(gray(0.50))),
        )
        .child(
            button("search", "Search")
                .size(28.0, 28.0)
                .center()
                .child(icon(&SEARCH, 16.0).color(gray(0.50))),
        );
    let chrome = row()
        .key("chrome")
        .w_full()
        .h(CHROME)
        .pr(8.0)
        .center_y()
        .window_drag()
        .child(controls.pr(6.0))
        .child(workspace_tabs(s).pl(8.0));
    let active = s.active_document();
    let workspace = surface()
        .key("workspace")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(tabs(s))
        .child(match active {
            Some(d) => editor(d, (cx.window_size().1 - CHROME - 11.0 - TAB_BAR).max(0.0)),
            None => welcome(cx.window_size().1),
        });
    col()
        .key("uni")
        .w_full()
        .h_full()
        .fill(gray(0.979))
        .child(chrome)
        .child(
            row()
                .key("body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(8.0)
                .pb(9.0)
                .child(navigator(s))
                .children(s.nav.then(nav_resizer))
                .child(workspace)
                .children(s.composition.open.then(|| {
                    composition_panel(s, (cx.window_size().0 * 0.31).clamp(200.0, 348.0))
                })),
        )
        .children(s.notice.as_ref().map(|n| dialog(s, n)))
}

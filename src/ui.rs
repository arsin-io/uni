use rune::{
    Color, Cursor, Cx, Drag, El, Icon, Phase, ScrollSource, TextStyle, Tx, col, el, icon, oklch,
    row, text,
};

use crate::app::{Document, NAV_MAX_WIDTH, NAV_MIN_WIDTH, Notice, Uni, name};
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
    col()
        .key("tabs")
        .w_full()
        .child(
            row()
                .key("tab-strip")
                .w_full()
                .h(TAB_BAR - 1.0)
                .px(10.0)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .scroll_x()
                        .scroll_x_wheel(true)
                        .child(
                            row()
                                .h_full()
                                .center_y()
                                .gap(4.0)
                                .children(tabs)
                                .child(new_tab),
                        ),
                ),
        )
        .child(el().key("tabs-rule").w_full().h(1.0).fill(gray(0.94)))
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
    let workspace = col()
        .key("workspace")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(Color::WHITE)
        .radius(10.0)
        .border(1.0, gray(0.90))
        .shadow(2.0, 3.0, Color::BLACK.alpha(0.055))
        .clip_soft(10.0)
        .children(active.map(|_| tabs(s)))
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
                .child(workspace),
        )
        .children(s.notice.as_ref().map(|n| dialog(s, n)))
}

#![forbid(unsafe_code)]

mod app;
mod composition;
mod directory;
mod kak_view;
mod kakoune;
mod ui;

use app::Uni;
use rune::{
    App, AppSpec, Chord, CloseResponse, ColorScheme, MenuItem, QuitResponse, Titlebar, Tx,
    WindowOptions,
};

type Command = (
    &'static str,
    &'static str,
    &'static str,
    fn(&mut Uni, &mut Tx),
);
const COMMANDS: &[Command] = &[
    ("File", "Open Folder…", "cmd+shift+o", Uni::pick_workspace),
    ("File", "Open File…", "cmd+o", Uni::pick_file),
    ("File", "New Scratch Buffer", "cmd+n", Uni::new_file),
    ("File", "Close Document", "cmd+w", Uni::close_active),
    ("View", "Toggle Navigator", "cmd+b", Uni::toggle_nav),
];

fn main() {
    let mut spec = AppSpec::new("uni", (980.0, 580.0), Uni::default, ui::view);
    spec.poll = Some(Uni::poll);
    let mut app = App::new(spec)
        .window_options(WindowOptions::default().min_size((500.0, 300.0)))
        .titlebar(Titlebar::new(ui::CHROME))
        .color_scheme(ColorScheme::Light)
        .standard_menus()
        .on_ime(|s, event, tx| {
            if s.notice.is_none()
                && let Some(id) = s.active_ws
                && tx.focused() == Some(&format!("editor-{id}"))
                && let rune::Ime::Commit(value) = event
                && let Some(editor) = s.editor()
            {
                editor.rpc("keys", serde_json::json!([kak_view::literal(value)]));
                return true;
            }
            false
        })
        .on_key_capture(|s, ev, tx| {
            if !ev.mods.cmd {
                return false;
            }
            for &(_, _, keys, run) in COMMANDS {
                if Chord::parse(keys)
                    .expect("valid shortcut")
                    .matches_tx(ev, tx)
                {
                    if s.notice.is_none() {
                        run(s, tx);
                    }
                    return true;
                }
            }
            false
        })
        .on_close_request(|s, _| {
            if s.defer_quit() {
                CloseResponse::Defer
            } else {
                CloseResponse::Close
            }
        })
        .on_quit_request(|s, _| {
            if s.defer_quit() {
                QuitResponse::Defer
            } else {
                QuitResponse::Quit
            }
        });
    for &(menu, title, keys, run) in COMMANDS {
        app = app.menu_item(
            MenuItem::with_action(title, move |s: &mut Uni, tx| {
                if s.notice.is_none() {
                    run(s, tx);
                }
            })
            .menu(menu)
            .key_equivalent(keys.parse().expect("valid menu shortcut")),
        );
    }
    app.run();
}

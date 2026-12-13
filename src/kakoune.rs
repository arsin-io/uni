//! One Kakoune JSON client/server process per workspace. Only display data lives in Uni.
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
};

pub type Line = Vec<Atom>;

#[derive(Default, Clone, Deserialize)]
pub struct Face {
    pub fg: String,
    pub bg: String,
    pub attributes: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct Atom {
    pub contents: String,
    pub face: Face,
}

#[derive(Default, Clone, Copy, Deserialize)]
pub struct Coord {
    pub line: i32,
    pub column: i32,
}

#[derive(Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
enum Notification {
    Draw(Vec<Line>, Coord, Face, Face, usize),
    DrawStatus(Line, Line, i32, Line, Face, String),
    MenuShow(Vec<Line>, Coord, Face, Face, String),
    MenuSelect((i32,)),
    MenuHide([(); 0]),
    InfoShow(Line, Vec<Line>, Coord, Face, String),
    InfoHide([(); 0]),
    SetUiOptions((HashMap<String, String>,)),
    Refresh((bool,)),
}

pub struct Menu {
    pub items: Vec<Line>,
    pub anchor: Coord,
    pub selected_face: Face,
    pub face: Face,
    pub style: String,
    pub selected: i32,
}
pub struct Info {
    pub title: Line,
    pub lines: Vec<Line>,
    pub anchor: Coord,
    pub face: Face,
    pub style: String,
}
#[derive(Default)]
pub struct Screen {
    pub lines: Vec<Line>,
    pub cursor: Coord,
    pub face: Face,
    pub prompt: Line,
    pub content: Line,
    pub mode: Line,
    pub status_face: Face,
    pub prompt_cursor: i32,
    pub menu: Option<Menu>,
    pub info: Option<Info>,
    pub active: String,
    pub file: PathBuf,
    pub buffers: Vec<String>,
}
impl Screen {
    fn update(&mut self, msg: Notification) {
        match msg {
            Notification::Draw(lines, cursor, face, _padding, _widgets) => {
                self.lines = lines;
                self.cursor = cursor;
                self.face = face;
            }
            Notification::DrawStatus(prompt, content, cursor, mode, face, _style) => {
                self.prompt = prompt;
                self.content = content;
                self.prompt_cursor = cursor;
                self.mode = mode;
                self.status_face = face;
            }
            Notification::MenuShow(items, anchor, selected_face, face, style) => {
                self.menu = Some(Menu {
                    items,
                    anchor,
                    selected_face,
                    face,
                    style,
                    selected: -1,
                })
            }
            Notification::MenuSelect((index,)) => {
                if let Some(menu) = &mut self.menu {
                    menu.selected = index;
                }
            }
            Notification::MenuHide(_) => self.menu = None,
            Notification::InfoShow(title, lines, anchor, face, style) => {
                self.info = Some(Info {
                    title,
                    lines,
                    anchor,
                    face,
                    style,
                })
            }
            Notification::InfoHide(_) => self.info = None,
            Notification::SetUiOptions((opts,)) => {
                if let (Some(active), Some(file), Some(list)) = (
                    opts.get("uni_active"),
                    opts.get("uni_file"),
                    opts.get("uni_buffers"),
                ) {
                    self.active = active.clone();
                    self.file = file.into();
                    if let Ok(mut names) = shell_words::split(list) {
                        names.retain(|n| n != "*debug*" || n == active);
                        self.buffers = names;
                    }
                }
            }
            Notification::Refresh((_force,)) => {}
        }
    }
}

const INIT: &str = r#"
rename-client uni
define-command uni-buffers %{ set-option -add window ui_options "uni_active=%val{bufname}" "uni_file=%val{buffile}" %sh{ printf 'uni_buffers=%s' "$kak_quoted_buflist"; } }
hook global WinDisplay .* uni-buffers
hook global NormalIdle .* uni-buffers
uni-buffers
"#;

pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}
enum Input {
    Rpc(Value),
    Command(String),
}
enum Event {
    Ui(Notification),
    Error(String),
}

pub struct Session {
    child: Child,
    inputs: mpsc::Sender<Input>,
    events: mpsc::Receiver<Event>,
    pub screen: Screen,
    pub size: (usize, usize),
    pub root: PathBuf,
}
fn remote(name: &str, command: &str) -> io::Result<()> {
    let mut pipe = Command::new("kak")
        .args(["-p", name])
        .stdin(Stdio::piped())
        .spawn()?;
    let sent = writeln!(
        pipe.stdin.take().unwrap(),
        "evaluate-commands -client uni {}",
        quote(command)
    );
    let status = pipe.wait()?;
    sent?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("kak -p: {status}")))
    }
}
impl Session {
    pub fn start(id: usize, root: PathBuf) -> io::Result<Self> {
        let name = format!("uni-{}-{id}", std::process::id());
        let mut child = Command::new("kak")
            .args(["-ui", "json", "-s", &name, "-e", INIT])
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (input, rx) = mpsc::channel();
        let (output, events) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let errors = output.clone();
        thread::spawn(move || {
            let mut ready = Some(ready);
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match serde_json::from_str::<Notification>(&line) {
                    Ok(msg) => {
                        if matches!(msg, Notification::Refresh(_))
                            && let Some(tx) = ready.take()
                        {
                            let _ = tx.send(());
                        }
                        if output.send(Event::Ui(msg)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = output.send(Event::Error(format!("Kakoune UI: {e}")));
                    }
                }
            }
        });
        thread::spawn(move || {
            if started.recv().is_err() {
                return;
            }
            for msg in rx {
                let result = match msg {
                    Input::Command(cmd) => remote(&name, &cmd),
                    Input::Rpc(value) => writeln!(stdin, "{value}"),
                };
                if let Err(e) = result {
                    let _ = errors.send(Event::Error(e.to_string()));
                }
            }
        });
        Ok(Self {
            child,
            root,
            inputs: input,
            events,
            screen: Screen::default(),
            size: (0, 0),
        })
    }
    pub fn poll(&mut self) -> (bool, Option<String>, bool) {
        let mut changed = false;
        let mut error = None;
        for event in self.events.try_iter().take(512) {
            match event {
                Event::Ui(msg) => self.screen.update(msg),
                Event::Error(e) => error = Some(e),
            }
            changed = true;
        }
        let exit = self.child.try_wait().ok().flatten();
        if let Some(status) = exit
            && !status.success()
        {
            error = Some(format!("Kakoune exited: {status}"));
        }
        (changed, error, exit.is_some())
    }
    pub fn command(&self, cmd: String) {
        let _ = self.inputs.send(Input::Command(cmd));
    }
    pub fn rpc(&self, method: &str, params: Value) {
        let _ = self.inputs.send(Input::Rpc(
            json!({"jsonrpc":"2.0","method":method,"params":params}),
        ));
    }
    pub fn resize(&mut self, rows: usize, cols: usize) {
        if self.size != (rows, cols) {
            self.size = (rows, cols);
            self.rpc("resize", json!([rows, cols]));
        }
    }
    pub fn files(&self) -> Vec<PathBuf> {
        self.screen
            .buffers
            .iter()
            .filter(|s| !s.starts_with('*'))
            .map(|s| self.root.join(Path::new(s)))
            .collect()
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            // Use SIGTERM rather than SIGKILL so the server removes its control socket.
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &self.child.id().to_string()])
                .status();
            let _ = self.child.wait();
        }
    }
}

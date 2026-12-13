use crate::{
    directory::Directory,
    kakoune::{Session, quote},
};
use rune::{FileDialogOptions, FileDialogResult, Tx};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Workspace {
    pub id: usize,
    pub directory: Option<Directory>,
    pub editor: Option<Session>,
    untitled: usize,
}
impl Workspace {
    pub fn label(&self) -> String {
        self.directory
            .as_ref()
            .map_or_else(|| "Documents".to_owned(), |dir| name(&dir.root))
    }
}

pub enum Notice {
    Error(String),
    DiscardWorkspace(usize),
    Quit,
}

pub const NAV_DEFAULT_WIDTH: f32 = 206.0;
pub const NAV_MIN_WIDTH: f32 = 150.0;
pub const NAV_MAX_WIDTH: f32 = 360.0;

pub struct Uni {
    pub composition: crate::composition::Composition,
    pub nav: bool,
    pub nav_width: f32,
    pub workspaces: Vec<Workspace>,
    pub active_ws: Option<usize>,
    pub notice: Option<Notice>,
    next_ws_id: usize,
}

impl Default for Uni {
    fn default() -> Self {
        Self {
            composition: Default::default(),
            nav: false,
            nav_width: NAV_DEFAULT_WIDTH,
            workspaces: Vec::new(),
            active_ws: None,
            notice: None,
            next_ws_id: 0,
        }
    }
}

impl Uni {
    pub fn workspace(&self) -> Option<&Workspace> {
        self.active_ws
            .and_then(|id| self.workspaces.iter().find(|w| w.id == id))
    }

    fn workspace_mut(&mut self) -> Option<&mut Workspace> {
        let id = self.active_ws?;
        self.workspaces.iter_mut().find(|w| w.id == id)
    }

    pub fn editor(&self) -> Option<&Session> {
        self.workspace()?.editor.as_ref()
    }
    pub fn editor_mut(&mut self) -> Option<&mut Session> {
        self.workspace_mut()?.editor.as_mut()
    }
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = self.poll_composition(now, tx);
        for w in &mut self.workspaces {
            if let Some(editor) = &mut w.editor {
                let (dirty, error, exit) = editor.poll();
                changed |= (dirty || exit) && self.active_ws == Some(w.id);
                if let Some(error) = error {
                    self.notice = Some(Notice::Error(error));
                    changed = true;
                }
                if exit {
                    w.editor = None;
                }
            }
        }
        if self.workspaces.iter().any(|w| w.editor.is_some()) {
            tx.wake_after(Duration::from_millis(20));
        }
        changed
    }
    pub fn workspace_label(&self, id: usize) -> Option<String> {
        self.workspaces
            .iter()
            .find(|w| w.id == id)
            .map(Workspace::label)
    }

    pub fn toggle_nav(&mut self, tx: &mut Tx) {
        self.nav = !self.nav;
        tx.motion(rune::tok::motion::SNAPPY);
    }

    pub fn home(&mut self, tx: &mut Tx) {
        // Home is workspace-neutral: leave every workspace's active document intact
        // so selecting its tab resumes where it left off.
        self.active_ws = None;
        tx.blur();
    }

    pub fn select_workspace(&mut self, id: usize, tx: &mut Tx) {
        if !self.workspaces.iter().any(|w| w.id == id) {
            return;
        }
        self.active_ws = Some(id);
        tx.focus(format!("editor-{id}"), false);
        tx.scroll_into_view(format!("workspace-tab-{id}"));
    }
    fn start_editor(&mut self) -> bool {
        let Some(w) = self.workspace_mut() else {
            return false;
        };
        if w.editor.is_some() {
            return true;
        }
        let root = w
            .directory
            .as_ref()
            .map(|d| d.root.clone())
            .map_or_else(std::env::current_dir, Ok);
        match root.and_then(|p| Session::start(w.id, p)) {
            Ok(session) => {
                w.editor = Some(session);
                true
            }
            Err(e) => {
                self.notice = Some(Notice::Error(format!("Could not start Kakoune: {e}")));
                false
            }
        }
    }
    pub fn buffer(&self, name: &str) {
        if let Some(editor) = self.editor() {
            editor.command(format!("buffer {}", quote(name)));
        }
    }
    pub fn delete_buffer(&self, name: &str) {
        if let Some(editor) = self.editor() {
            editor.command(format!("delete-buffer {}", quote(name)));
        }
    }
    fn add_workspace(&mut self, directory: Option<Directory>, tx: &mut Tx) {
        let id = self.next_ws_id;
        self.next_ws_id += 1;
        self.workspaces.push(Workspace {
            id,
            directory,
            editor: None,
            untitled: 0,
        });
        self.select_workspace(id, tx);
        self.start_editor();
    }
    fn open_directory(&mut self, directory: Directory, tx: &mut Tx) {
        let root = directory.root.clone();
        let existing = self
            .workspaces
            .iter()
            .find(|w| w.directory.as_ref().is_some_and(|d| d.root == root))
            .map(|w| w.id);
        if let Some(id) = existing {
            self.select_workspace(id, tx);
        } else {
            self.add_workspace(Some(directory), tx);
        }
    }

    fn ensure_workspace(&mut self, tx: &mut Tx) {
        if self.active_ws.is_none() {
            self.add_workspace(None, tx);
        }
    }

    pub fn new_file(&mut self, tx: &mut Tx) {
        self.ensure_workspace(tx);
        if self.start_editor() {
            let w = self.workspace_mut().unwrap();
            w.untitled += 1;
            w.editor
                .as_ref()
                .unwrap()
                .command(format!("edit -scratch '*untitled-{}*'", w.untitled));
            tx.focus(format!("editor-{}", w.id), false);
        }
    }
    pub fn pick_file(&mut self, tx: &mut Tx) {
        tx.open_file(FileDialogOptions::default(), |s: &mut Uni, answer, tx| {
            if let Some(path) = s.picked(answer) {
                s.open_file(&path, tx);
            }
        });
    }

    fn picked(&mut self, answer: FileDialogResult) -> Option<PathBuf> {
        match answer {
            Ok(path) => path,
            Err(e) => {
                self.notice = Some(Notice::Error(e.to_string()));
                None
            }
        }
    }

    pub fn open_file(&mut self, path: &Path, tx: &mut Tx) {
        match fs::canonicalize(path) {
            Ok(p) if p.is_file() => {
                self.ensure_workspace(tx);
                if self.start_editor() {
                    self.editor()
                        .unwrap()
                        .command(format!("edit {}", quote(&p.to_string_lossy())));
                    tx.focus(format!("editor-{}", self.active_ws.unwrap()), false);
                }
            }
            Ok(_) => self.report(path, io::Error::other("Choose a regular file")),
            Err(e) => self.report(path, e),
        }
    }
    fn report(&mut self, path: &Path, error: io::Error) {
        self.notice = Some(Notice::Error(format!(
            "Couldn’t open {}: {error}",
            name(path)
        )));
    }

    pub fn close_active(&mut self, _: &mut Tx) {
        if let Some(editor) = self.editor() {
            editor.command("delete-buffer".into());
        }
    }
    pub fn request_close_workspace(&mut self, id: usize, tx: &mut Tx) {
        let Some(workspace) = self.workspaces.iter().find(|w| w.id == id) else {
            return;
        };
        if workspace.editor.is_some() {
            self.notice = Some(Notice::DiscardWorkspace(id));
        } else {
            self.close_workspace(id, tx);
        }
    }

    fn close_workspace(&mut self, id: usize, tx: &mut Tx) {
        let Some(index) = self.workspaces.iter().position(|w| w.id == id) else {
            return;
        };
        self.workspaces.remove(index);
        if self.active_ws == Some(id) {
            let next = self
                .workspaces
                .get(index)
                .or_else(|| self.workspaces.last())
                .map(|w| w.id);
            if let Some(next) = next {
                self.select_workspace(next, tx);
            } else {
                self.active_ws = None;
                tx.blur();
            }
        }
    }

    pub fn defer_quit(&mut self) -> bool {
        if self.workspaces.iter().any(|w| w.editor.is_some()) {
            self.notice = Some(Notice::Quit);
            true
        } else {
            false
        }
    }
    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.notice = None;
        if let Some(id) = self.active_ws {
            tx.focus(format!("editor-{id}"), false);
        }
    }
    pub fn discard(&mut self, tx: &mut Tx) {
        match self.notice.take() {
            Some(Notice::DiscardWorkspace(id)) => self.close_workspace(id, tx),
            Some(Notice::Quit) => tx.quit(),
            _ => {}
        }
    }

    pub fn toggle_dir(&mut self, path: &Path) {
        let error = self
            .workspace_mut()
            .and_then(|w| w.directory.as_mut())
            .and_then(|dir| dir.toggle(path).err());
        if let Some(error) = error {
            self.report(path, error);
        }
    }

    pub fn pick_workspace(&mut self, tx: &mut Tx) {
        tx.open_folder(FileDialogOptions::default(), |s: &mut Uni, answer, tx| {
            let Some(path) = s.picked(answer) else { return };
            let directory = match Directory::open(&path) {
                Ok(directory) => directory,
                Err(e) => {
                    s.report(&path, e);
                    return;
                }
            };
            s.open_directory(directory, tx);
            s.nav = true;
            tx.motion(rune::tok::motion::SNAPPY);
        });
    }
}

pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

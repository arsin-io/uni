use crate::project::Project;
use rune::{FileDialogOptions, FileDialogResult, TextEdit, Tx};
use std::{
    cell::Cell,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

pub struct Document {
    pub id: usize,
    pub title: String,
    pub path: Option<PathBuf>,
    original: String,
    pub edit: TextEdit,
    pub scroll_y: Rc<Cell<f32>>,
}

impl Document {
    pub fn modified(&self) -> bool {
        self.original != self.edit.text
    }
}

pub enum Notice {
    Error(String),
    Discard(usize),
    Quit,
}

pub const NAV_DEFAULT_WIDTH: f32 = 206.0;
pub const NAV_MIN_WIDTH: f32 = 150.0;
pub const NAV_MAX_WIDTH: f32 = 360.0;

pub struct Uni {
    pub nav: bool,
    pub nav_width: f32,
    pub project: Option<Project>,
    pub docs: Vec<Document>,
    // None shows Home; the documents still own their editors.
    pub active: Option<usize>,
    pub notice: Option<Notice>,
    next_id: usize,
    untitled: usize,
}

impl Default for Uni {
    fn default() -> Self {
        Self {
            nav: false,
            nav_width: NAV_DEFAULT_WIDTH,
            project: None,
            docs: Vec::new(),
            active: None,
            notice: None,
            next_id: 0,
            untitled: 0,
        }
    }
}

impl Uni {
    pub fn toggle_nav(&mut self, tx: &mut Tx) {
        self.nav = !self.nav;
        tx.motion(rune::tok::motion::SNAPPY);
    }

    pub fn home(&mut self, tx: &mut Tx) {
        self.active = None;
        tx.blur();
    }

    pub fn activate(&mut self, id: usize, tx: &mut Tx) {
        if let Some(doc) = self.docs.iter().find(|d| d.id == id) {
            self.active = Some(id);
            tx.focus(format!("editor-{id}"), false);
            tx.scroll_to_instant(format!("page-{id}"), 0.0, doc.scroll_y.get());
            tx.scroll_into_view(format!("document-{id}"));
        }
    }

    fn add(&mut self, title: String, path: Option<PathBuf>, original: String, tx: &mut Tx) {
        let id = self.next_id;
        self.next_id += 1;
        let mut edit = TextEdit::new(original.clone());
        edit.set_caret(0);
        self.docs.push(Document {
            id,
            title,
            path,
            original,
            edit,
            scroll_y: Default::default(),
        });
        self.activate(id, tx);
    }

    pub fn new_file(&mut self, tx: &mut Tx) {
        self.untitled += 1;
        let title = if self.untitled == 1 {
            "Untitled".to_owned()
        } else {
            format!("Untitled {}", self.untitled)
        };
        self.add(title, None, String::new(), tx);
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
        if let Err(e) = self.read_file(path, tx) {
            self.report(path, e);
        }
    }

    fn read_file(&mut self, path: &Path, tx: &mut Tx) -> io::Result<()> {
        let path = fs::canonicalize(path)?;
        if let Some(doc) = self.docs.iter().find(|d| d.path.as_ref() == Some(&path)) {
            self.activate(doc.id, tx);
            return Ok(());
        }
        if !fs::metadata(&path)?.is_file() {
            return Err(io::Error::other("Choose a regular text file."));
        }
        let contents = fs::read_to_string(&path)?;
        if contents.contains('\0') {
            return Err(io::Error::other("This file contains binary data."));
        }
        self.add(name(&path), Some(path), contents, tx);
        Ok(())
    }

    fn report(&mut self, path: &Path, error: io::Error) {
        self.notice = Some(Notice::Error(format!(
            "Couldn’t open {}: {error}",
            name(path)
        )));
    }

    pub fn close_active(&mut self, tx: &mut Tx) {
        if let Some(id) = self.active {
            self.request_close(id, tx);
        }
    }

    pub fn request_close(&mut self, id: usize, tx: &mut Tx) {
        if self.docs.iter().any(|d| d.id == id && d.modified()) {
            self.notice = Some(Notice::Discard(id));
        } else {
            self.remove(id, tx);
        }
    }

    fn remove(&mut self, id: usize, tx: &mut Tx) {
        let Some(index) = self.docs.iter().position(|d| d.id == id) else {
            return;
        };
        self.docs.remove(index);
        if self.active == Some(id) {
            if let Some(doc) = self.docs.get(index).or_else(|| self.docs.last()) {
                self.activate(doc.id, tx);
            } else {
                self.home(tx);
            }
        }
    }

    pub fn defer_quit(&mut self) -> bool {
        if self.docs.iter().any(Document::modified) {
            self.notice = Some(Notice::Quit);
            true
        } else {
            false
        }
    }

    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.notice = None;
        if let Some(id) = self.active {
            self.activate(id, tx);
        }
    }

    pub fn discard(&mut self, tx: &mut Tx) {
        match self.notice.take() {
            Some(Notice::Discard(id)) => self.remove(id, tx),
            Some(Notice::Quit) => tx.quit(),
            _ => {}
        }
    }

    pub fn toggle_dir(&mut self, path: &Path) {
        if let Some(project) = &mut self.project
            && let Err(e) = project.toggle(path)
        {
            self.report(path, e);
        }
    }

    pub fn pick_project(&mut self, tx: &mut Tx) {
        tx.open_folder(FileDialogOptions::default(), |s: &mut Uni, answer, tx| {
            let Some(path) = s.picked(answer) else { return };
            match Project::open(&path) {
                Ok(project) => {
                    s.project = Some(project);
                    s.nav = true;
                    tx.motion(rune::tok::motion::SNAPPY);
                }
                Err(e) => s.report(&path, e),
            }
        });
    }
}

pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    #[test]
    fn switching_documents_keeps_selection_and_undo_with_their_editor() {
        let mut rt = Runtime::new(
            Uni::default(),
            crate::ui::view,
            (980.0, 580.0),
            Env::new(false, 1.0),
        );
        rt.use_clipboard(&rune::clipboard::memory());
        rt.frame(0.0);
        let command = |rt: &mut Runtime<Uni>, key, shift| {
            rt.key(KeyEvent {
                key: Key::Command(key),
                mods: Mods {
                    cmd: true,
                    shift,
                    ..Mods::default()
                },
            });
            rt.frame(0.0);
            rt.frame(0.0);
        };

        rt.update(Uni::new_file);
        rt.frame(0.0);
        rt.paste("first\nsecond");
        command(&mut rt, 'a', false);
        command(&mut rt, 'c', false);
        rt.update(Uni::new_file);
        rt.frame(0.0);
        command(&mut rt, 'v', false);
        assert_eq!(rt.state.docs[1].edit.text, "first\nsecond");

        rt.update(Uni::home);
        rt.frame(0.0);
        rt.update(|s, tx| s.activate(0, tx));
        rt.frame(0.0);
        assert_eq!(rt.state.docs[0].edit.selected(), "first\nsecond");
        command(&mut rt, 'x', false);
        assert!(!rt.state.docs[0].modified());
        command(&mut rt, 'z', false);
        assert_eq!(rt.state.docs[0].edit.text, "first\nsecond");
        command(&mut rt, 'z', true);
        assert!(rt.state.docs[0].edit.text.is_empty());
        assert_eq!(rt.state.docs[1].edit.text, "first\nsecond");
    }
}

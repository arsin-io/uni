use crate::directory::Directory;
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

pub struct Workspace {
    pub id: usize,
    pub directory: Option<Directory>,
    pub docs: Vec<Document>,
    // None shows Home within this workspace.
    pub active: Option<usize>,
    untitled: usize,
}

impl Workspace {
    fn new(id: usize, directory: Option<Directory>) -> Self {
        Self {
            id,
            directory,
            docs: Vec::new(),
            active: None,
            untitled: 0,
        }
    }

    pub fn label(&self) -> String {
        self.directory
            .as_ref()
            .map_or_else(|| "Documents".to_owned(), |dir| name(&dir.root))
    }
}

pub enum Notice {
    Error(String),
    Discard(usize),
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
    next_doc_id: usize,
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
            next_doc_id: 0,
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

    pub fn docs(&self) -> &[Document] {
        self.workspace().map_or(&[], |w| w.docs.as_slice())
    }

    pub fn active_doc(&self) -> Option<usize> {
        self.workspace().and_then(|w| w.active)
    }

    pub fn active_document(&self) -> Option<&Document> {
        let workspace = self.workspace()?;
        workspace
            .docs
            .iter()
            .find(|d| Some(d.id) == workspace.active)
    }

    pub fn document(&self, id: usize) -> Option<&Document> {
        self.workspaces
            .iter()
            .flat_map(|w| w.docs.iter())
            .find(|d| d.id == id)
    }

    pub fn edit_mut(&mut self, id: usize) -> Option<&mut TextEdit> {
        self.workspace_mut()?
            .docs
            .iter_mut()
            .find(|d| d.id == id)
            .map(|d| &mut d.edit)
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
        let Some(workspace) = self.workspaces.iter().find(|w| w.id == id) else {
            return;
        };
        self.active_ws = Some(id);
        let active = workspace.active;
        if let Some(doc) = active {
            self.activate(doc, tx);
        } else {
            tx.blur();
        }
        tx.scroll_into_view(format!("workspace-tab-{id}"));
    }

    pub fn activate(&mut self, id: usize, tx: &mut Tx) {
        let scroll = self
            .workspace()
            .and_then(|w| w.docs.iter().find(|d| d.id == id))
            .map(|d| d.scroll_y.get());
        let Some(scroll) = scroll else { return };
        if let Some(workspace) = self.workspace_mut() {
            workspace.active = Some(id);
        }
        tx.focus(format!("editor-{id}"), false);
        tx.scroll_to_instant(format!("page-{id}"), 0.0, scroll);
        tx.scroll_into_view(format!("document-{id}"));
    }

    fn add(&mut self, title: String, path: Option<PathBuf>, original: String, tx: &mut Tx) {
        let id = self.next_doc_id;
        self.next_doc_id += 1;
        let mut edit = TextEdit::new(original.clone());
        edit.set_caret(0);
        self.workspace_mut()
            .expect("active workspace")
            .docs
            .push(Document {
                id,
                title,
                path,
                original,
                edit,
                scroll_y: Default::default(),
            });
        self.activate(id, tx);
    }

    fn add_workspace(&mut self, directory: Option<Directory>, tx: &mut Tx) {
        let id = self.next_ws_id;
        self.next_ws_id += 1;
        self.workspaces.push(Workspace::new(id, directory));
        self.select_workspace(id, tx);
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
        let workspace = self.workspace_mut().expect("active workspace");
        workspace.untitled += 1;
        let title = if workspace.untitled == 1 {
            "Untitled".to_owned()
        } else {
            format!("Untitled {}", workspace.untitled)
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
        let existing = self
            .workspace()
            .and_then(|w| w.docs.iter().find(|d| d.path.as_ref() == Some(&path)))
            .map(|d| d.id);
        if let Some(id) = existing {
            self.activate(id, tx);
            return Ok(());
        }
        if !fs::metadata(&path)?.is_file() {
            return Err(io::Error::other("Choose a regular text file."));
        }
        let contents = fs::read_to_string(&path)?;
        if contents.contains('\0') {
            return Err(io::Error::other("This file contains binary data."));
        }
        self.ensure_workspace(tx);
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
        if let Some(id) = self.active_doc() {
            self.request_close(id, tx);
        }
    }

    pub fn request_close(&mut self, id: usize, tx: &mut Tx) {
        if self.document(id).is_some_and(Document::modified) {
            self.notice = Some(Notice::Discard(id));
        } else {
            self.remove(id, tx);
        }
    }

    fn remove(&mut self, id: usize, tx: &mut Tx) {
        let target = self.workspaces.iter_mut().find_map(|workspace| {
            let index = workspace.docs.iter().position(|d| d.id == id)?;
            workspace.docs.remove(index);
            if workspace.active == Some(id) {
                workspace.active = workspace
                    .docs
                    .get(index)
                    .or_else(|| workspace.docs.last())
                    .map(|d| d.id);
            }
            Some((workspace.id, workspace.active))
        });
        let Some((ws_id, active)) = target else {
            return;
        };
        if self.active_ws == Some(ws_id) {
            if let Some(doc) = active {
                self.activate(doc, tx);
            } else {
                self.home(tx);
            }
        }
    }

    pub fn request_close_workspace(&mut self, id: usize, tx: &mut Tx) {
        let Some(workspace) = self.workspaces.iter().find(|w| w.id == id) else {
            return;
        };
        if workspace.docs.iter().any(Document::modified) {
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
        if self
            .workspaces
            .iter()
            .flat_map(|w| &w.docs)
            .any(Document::modified)
        {
            self.notice = Some(Notice::Quit);
            true
        } else {
            false
        }
    }

    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.notice = None;
        if let Some(id) = self.active_doc() {
            self.activate(id, tx);
        }
    }

    pub fn discard(&mut self, tx: &mut Tx) {
        match self.notice.take() {
            Some(Notice::Discard(id)) => self.remove(id, tx),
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

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::{
        env, process,
        sync::atomic::{AtomicUsize, Ordering},
    };

    fn runtime() -> Runtime<Uni> {
        let mut rt = Runtime::new(
            Uni::default(),
            crate::ui::view,
            (980.0, 580.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    fn open(rt: &mut Runtime<Uni>, temp: &TempDir) -> usize {
        let path = temp.0.clone();
        rt.update(move |s, tx| {
            s.open_directory(Directory::open(&path).expect("open directory"), tx);
        });
        rt.frame(0.0);
        rt.state.active_ws.expect("active workspace")
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = env::temp_dir().join(format!(
                "uni-{label}-{}-{}",
                process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("create temp directory");
            Self(path)
        }

        fn write(&self, relative: &str, contents: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().expect("file parent")).expect("create parent");
            fs::write(&path, contents).expect("write file");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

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
        assert_eq!(rt.state.workspaces[0].docs[1].edit.text, "first\nsecond");

        rt.update(|s, tx| s.activate(0, tx));
        rt.frame(0.0);
        assert_eq!(
            rt.state.workspaces[0].docs[0].edit.selected(),
            "first\nsecond"
        );
        command(&mut rt, 'x', false);
        assert!(!rt.state.workspaces[0].docs[0].modified());
        command(&mut rt, 'z', false);
        assert_eq!(rt.state.workspaces[0].docs[0].edit.text, "first\nsecond");
        command(&mut rt, 'z', true);
        assert!(rt.state.workspaces[0].docs[0].edit.text.is_empty());
        assert_eq!(rt.state.workspaces[0].docs[1].edit.text, "first\nsecond");
    }

    #[test]
    fn workspaces_keep_their_documents_and_context() {
        let alpha = TempDir::new("alpha");
        let beta = TempDir::new("beta");
        let alpha_file = alpha.write("src/note.txt", "alpha\n");
        let beta_file = beta.write("note.txt", "beta\n");
        let alpha_subdir = fs::canonicalize(alpha.0.join("src")).expect("canonical directory");

        let mut rt = runtime();
        let alpha_id = open(&mut rt, &alpha);
        rt.update(|s, tx| s.open_file(&alpha_file, tx));
        rt.frame(0.0);
        let alpha_doc = rt.state.active_doc().expect("alpha document");
        rt.state.workspace_mut().expect("alpha workspace").docs[0]
            .edit
            .text = "unsaved alpha".to_owned();
        rt.update(|s, _tx| s.toggle_dir(&alpha_subdir));
        rt.frame(0.0);
        rt.state.workspace_mut().expect("alpha workspace").docs[0]
            .scroll_y
            .set(37.5);

        let beta_id = open(&mut rt, &beta);
        rt.update(|s, tx| s.open_file(&beta_file, tx));
        rt.frame(0.0);
        let beta_doc = rt.state.active_doc().expect("beta document");
        assert_ne!(alpha_doc, beta_doc);
        assert_eq!(rt.state.docs().len(), 1);
        assert_eq!(rt.state.docs()[0].title, "note.txt");

        // Rewriting the file must not replace the in-memory document.
        fs::write(&alpha_file, "changed on disk\n").expect("rewrite file");
        rt.update(|s, tx| s.select_workspace(alpha_id, tx));
        rt.frame(0.0);
        assert_eq!(rt.state.active_ws, Some(alpha_id));
        assert_eq!(rt.state.active_doc(), Some(alpha_doc));
        assert_eq!(rt.state.docs().len(), 1);
        assert_eq!(rt.state.docs()[0].edit.text, "unsaved alpha");
        assert!(rt.state.docs()[0].modified());
        assert_eq!(rt.state.docs()[0].scroll_y.get(), 37.5);
        assert!(
            rt.state
                .workspace()
                .and_then(|w| w.directory.as_ref())
                .is_some_and(|d| d.expanded.contains_key(&alpha_subdir))
        );

        rt.update(Uni::home);
        rt.frame(0.0);
        assert_eq!(rt.state.active_ws, None);
        assert_eq!(rt.state.active_doc(), None);
        assert_eq!(rt.state.workspaces.len(), 2);

        rt.update(|s, tx| s.select_workspace(beta_id, tx));
        rt.frame(0.0);
        assert_eq!(rt.state.active_doc(), Some(beta_doc));
        assert_eq!(rt.state.docs()[0].edit.text, "beta\n");

        rt.update(|s, tx| s.select_workspace(alpha_id, tx));
        rt.frame(0.0);
        assert_eq!(rt.state.active_doc(), Some(alpha_doc));
        assert_eq!(rt.state.docs()[0].edit.text, "unsaved alpha");
        assert_eq!(rt.state.docs()[0].scroll_y.get(), 37.5);
    }

    #[test]
    fn opening_the_same_directory_activates_the_existing_workspace() {
        let alpha = TempDir::new("dedupe-alpha");
        let beta = TempDir::new("dedupe-beta");
        let mut rt = runtime();

        let alpha_id = open(&mut rt, &alpha);
        let beta_id = open(&mut rt, &beta);
        let reopened = open(&mut rt, &alpha);

        assert_eq!(reopened, alpha_id);
        assert_ne!(alpha_id, beta_id);
        assert_eq!(rt.state.workspaces.len(), 2);
        assert!(rt.state.workspaces.iter().all(|w| w.docs.is_empty()));
    }

    #[test]
    fn standalone_documents_use_a_directory_free_workspace() {
        let mut rt = runtime();
        assert!(rt.state.workspaces.is_empty());

        rt.update(Uni::new_file);
        rt.frame(0.0);
        let standalone = rt.state.active_ws.expect("standalone workspace");
        let workspace = rt.state.workspace().expect("standalone workspace");
        assert!(workspace.directory.is_none());
        assert_eq!(workspace.label(), "Documents");
        assert_eq!(workspace.docs.len(), 1);
        assert_eq!(workspace.docs[0].title, "Untitled");

        let alpha = TempDir::new("standalone-alpha");
        let alpha_id = open(&mut rt, &alpha);
        assert_ne!(alpha_id, standalone);
        assert_eq!(rt.state.workspaces.len(), 2);
        assert!(rt.state.docs().is_empty());

        rt.update(|s, tx| s.select_workspace(standalone, tx));
        rt.frame(0.0);
        assert_eq!(rt.state.docs().len(), 1);

        rt.update(Uni::new_file);
        rt.frame(0.0);
        assert_eq!(rt.state.docs().len(), 2);
        assert_eq!(rt.state.docs()[1].title, "Untitled 2");
    }

    #[test]
    fn closing_workspaces_confirms_modified_documents_and_activates_a_neighbor() {
        let alpha = TempDir::new("close-alpha");
        let beta = TempDir::new("close-beta");
        let mut rt = runtime();
        let alpha_id = open(&mut rt, &alpha);
        let beta_id = open(&mut rt, &beta);

        rt.update(Uni::new_file);
        rt.frame(0.0);
        rt.state.workspace_mut().expect("beta workspace").docs[0]
            .edit
            .text = "draft".to_owned();

        rt.update(|s, tx| s.request_close_workspace(beta_id, tx));
        rt.frame(0.0);
        assert!(matches!(
            rt.state.notice.as_ref(),
            Some(Notice::DiscardWorkspace(id)) if *id == beta_id
        ));
        assert_eq!(rt.state.workspaces.len(), 2);

        rt.update(Uni::dismiss);
        rt.frame(0.0);
        assert!(rt.state.notice.is_none());
        assert_eq!(rt.state.workspaces.len(), 2);

        rt.update(|s, tx| s.request_close_workspace(beta_id, tx));
        rt.frame(0.0);
        rt.update(Uni::discard);
        rt.frame(0.0);
        assert_eq!(rt.state.workspaces.len(), 1);
        assert_eq!(rt.state.active_ws, Some(alpha_id));

        rt.update(|s, tx| s.request_close_workspace(alpha_id, tx));
        rt.frame(0.0);
        assert!(rt.state.workspaces.is_empty());
        assert_eq!(rt.state.active_ws, None);
    }
}

use crate::app::{Uni, Workspace};
use ignore::WalkBuilder;
use rune::Tx;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, Weak, mpsc},
    time::Duration,
};

pub struct Group {
    pub name: String,
    pub lines: usize,
    pub files: Vec<(PathBuf, usize)>,
}

#[derive(Default)]
pub struct Stats {
    pub lines: usize,
    pub files: usize,
    pub groups: Vec<Group>,
}

type ScanResult = Result<Stats, String>;
type PendingScan = (Arc<()>, mpsc::Receiver<ScanResult>);

#[derive(Default)]
pub struct Composition {
    pub open: bool,
    pub selected: Option<usize>,
    pub result: Option<ScanResult>,
    workspace: Option<usize>,
    pending: Option<PendingScan>,
}

impl Uni {
    pub fn toggle_composition(&mut self, tx: &mut Tx) {
        self.composition.open = !self.composition.open;
        self.refresh_composition(tx);
    }

    pub fn refresh_composition(&mut self, tx: &mut Tx) {
        let open = self.composition.open;
        self.composition = Composition {
            open,
            workspace: self.active_ws,
            ..Default::default()
        };
        if !open {
            return;
        }
        let Some(workspace) = self.workspace() else {
            return;
        };
        let source = Source::from_workspace(workspace);
        let lifetime = Arc::new(());
        let weak = Arc::downgrade(&lifetime);
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(scan(source, weak));
        });
        self.composition.pending = Some((lifetime, receive));
        tx.wake_after(Duration::ZERO);
    }

    pub fn poll_composition(&mut self, _: f64, tx: &mut Tx) -> bool {
        if self.composition.open && self.composition.workspace != self.active_ws {
            self.refresh_composition(tx);
            return true;
        }
        let Some((_, receive)) = &self.composition.pending else {
            return false;
        };
        self.composition.result = Some(match receive.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                tx.wake_after(Duration::from_millis(40));
                return false;
            }
            Err(_) => Err("Scan interrupted".into()),
        });
        self.composition.pending = None;
        true
    }
}

enum Source {
    Folder(PathBuf),
    Documents(Vec<PathBuf>),
}

impl Source {
    fn from_workspace(w: &Workspace) -> Self {
        match &w.directory {
            Some(dir) => Self::Folder(dir.root.clone()),
            None => Self::Documents(w.docs.iter().filter_map(|d| d.path.clone()).collect()),
        }
    }
}

fn excluded(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|x| x.to_str()),
        Some(
            ".git"
                | ".hg"
                | ".svn"
                | "target"
                | "node_modules"
                | "vendor"
                | "build"
                | "dist"
                | "out"
                | ".next"
                | ".venv"
                | "venv"
                | "__pycache__"
                | ".build"
                | ".gradle"
                | ".cache"
                | "Pods"
                | "DerivedData"
                | ".tox"
        )
    )
}

fn physical_lines(path: &Path) -> Option<usize> {
    let mut file = BufReader::new(File::open(path).ok()?);
    let mut line = String::new();
    let mut lines = 0;
    loop {
        line.clear();
        if file.read_line(&mut line).ok()? == 0 {
            return Some(lines);
        }
        if line.as_bytes().contains(&0) {
            return None;
        }
        lines += 1;
    }
}

fn scan(source: Source, lifetime: Weak<()>) -> ScanResult {
    let mut groups = BTreeMap::<Option<PathBuf>, Vec<(PathBuf, usize)>>::new();
    let mut include = |group, relative, path: &Path| {
        if let Some(lines) = physical_lines(path) {
            groups.entry(group).or_default().push((relative, lines));
        }
    };
    match source {
        Source::Folder(root) => {
            fs::read_dir(&root).map_err(|e| e.to_string())?;
            let walk = WalkBuilder::new(&root)
                .hidden(false)
                .require_git(false)
                .follow_links(false)
                .filter_entry(|e| e.depth() == 0 || !excluded(e.path()))
                .build();
            for entry in walk.flatten() {
                if lifetime.strong_count() == 0 {
                    break;
                }
                if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                    continue;
                }
                let relative = entry.path().strip_prefix(&root).expect("inside workspace");
                let mut parts = relative.components();
                let first = parts.next().expect("file below root");
                let rest = parts.as_path();
                let (group, name) = if rest.as_os_str().is_empty() {
                    (None, relative)
                } else {
                    (Some(PathBuf::from(first.as_os_str())), rest)
                };
                include(group, name.to_owned(), entry.path());
            }
        }
        Source::Documents(paths) => {
            for path in paths {
                if lifetime.strong_count() == 0 {
                    break;
                }
                if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                    include(None, path.file_name().unwrap_or_default().into(), &path);
                }
            }
        }
    }
    let mut stats = Stats::default();
    for (directory, mut files) in groups {
        files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let lines = files.iter().map(|f| f.1).sum();
        stats.lines += lines;
        stats.files += files.len();
        let name = directory.map_or_else(|| "Root files".into(), |p| p.display().to_string());
        stats.groups.push(Group { name, lines, files });
    }
    stats
        .groups
        .sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.name.cmp(&b.name)));
    Ok(stats)
}

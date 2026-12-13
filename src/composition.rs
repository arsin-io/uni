use crate::app::{Uni, Workspace};
use ignore::WalkBuilder;
use rune::Tx;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Weak, mpsc},
    time::Duration,
};

use tokei::{CodeStats, Config, LanguageType, Report};

pub struct Group {
    pub name: String,
    pub lines: usize,
    pub files: Vec<Report>,
}

#[derive(Default)]
pub struct Stats {
    pub totals: CodeStats,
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
            None => Self::Documents(w.editor.as_ref().map(|e| e.files()).unwrap_or_default()),
        }
    }
}

fn excluded(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.ends_with(".lock")
        || matches!(
            name,
            "package-lock.json"
                | "npm-shrinkwrap.json"
                | "pnpm-lock.yaml"
                | "bun.lockb"
                | "packages.lock.json"
                | "Package.resolved"
                | ".git"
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
}

fn prose(language: LanguageType) -> bool {
    use LanguageType::*;
    matches!(
        language,
        Markdown
            | Mdx
            | Text
            | AsciiDoc
            | Org
            | ReStructuredText
            | UnrealDeveloperMarkdown
            | Tex
            | Typst
    )
}

// A report's own counters exclude its nested blobs. Attribute each blob to its
// language and merge repeated embeddings in the same file before listing it.
fn attribute(
    language: LanguageType,
    mut stats: CodeStats,
    parts: &mut BTreeMap<LanguageType, CodeStats>,
) {
    for (child, blob) in std::mem::take(&mut stats.blobs) {
        attribute(child, blob, parts);
    }
    *parts.entry(language).or_default() += stats;
}

fn scan(source: Source, lifetime: Weak<()>) -> ScanResult {
    let mut stats = Stats::default();
    let mut languages = BTreeMap::<LanguageType, Vec<Report>>::new();
    let config = Config::default();
    let mut include = |path: &Path, relative: &Path| {
        let Some(language) = LanguageType::from_path(path, &config) else {
            return;
        };
        if prose(language) {
            return;
        }
        // Keep the inspector's text-only policy even for a binary with a source suffix.
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        if text.as_bytes().contains(&0) {
            return;
        }
        let mut parts = BTreeMap::new();
        attribute(language, language.parse_from_str(text, &config), &mut parts);
        stats.files += 1;
        for (language, counts) in parts {
            stats.totals += &counts;
            let mut report = Report::new(relative.to_owned());
            report += counts;
            languages.entry(language).or_default().push(report);
        }
    };
    let mut walk = |root: &Path, documents: Option<&BTreeSet<PathBuf>>| {
        let mut builder = WalkBuilder::new(root);
        builder
            .hidden(false)
            .require_git(false)
            .follow_links(false)
            .add_custom_ignore_filename(".tokeignore")
            .filter_entry(|e| e.depth() == 0 || !excluded(e.path()));
        if documents.is_some() {
            builder.max_depth(Some(1));
        }
        for entry in builder.build().flatten() {
            if lifetime.strong_count() == 0 {
                break;
            }
            let path = entry.path();
            if entry.file_type().is_some_and(|kind| kind.is_file())
                && documents.is_none_or(|paths| paths.contains(path))
            {
                let relative = if documents.is_some() {
                    path
                } else {
                    path.strip_prefix(root).expect("inside workspace")
                };
                include(path, relative);
            }
        }
    };
    match source {
        Source::Folder(root) => {
            fs::read_dir(&root).map_err(|e| e.to_string())?;
            walk(&root, None);
        }
        Source::Documents(paths) => {
            let paths: BTreeSet<_> = paths
                .into_iter()
                .filter(|p| !p.ancestors().any(excluded))
                .collect();
            for parent in paths
                .iter()
                .filter_map(|p| p.parent())
                .collect::<BTreeSet<_>>()
            {
                walk(parent, Some(&paths));
            }
        }
    }
    for (language, mut files) in languages {
        files.sort_by(|a, b| {
            b.stats
                .code
                .cmp(&a.stats.code)
                .then_with(|| a.name.cmp(&b.name))
        });
        stats.groups.push(Group {
            name: language.name().into(),
            lines: files.iter().map(|f| f.stats.code).sum(),
            files,
        });
    }
    stats
        .groups
        .sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.name.cmp(&b.name)));
    Ok(stats)
}

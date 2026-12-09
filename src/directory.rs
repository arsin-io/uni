use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
    // Symlinked files use the same document identity as their targets.
    pub target: Option<PathBuf>,
}

pub struct Directory {
    pub root: PathBuf,
    // A listing exists only for a directory that has been opened. Collapsing a
    // parent leaves its open descendants here so their disclosure state survives.
    pub expanded: HashMap<PathBuf, Vec<Entry>>,
}

impl Directory {
    pub fn open(path: &Path) -> io::Result<Self> {
        let root = fs::canonicalize(path)?;
        let entries = list(&root)?;
        let expanded = HashMap::from([(root.clone(), entries)]);
        Ok(Self { root, expanded })
    }

    pub fn toggle(&mut self, path: &Path) -> io::Result<()> {
        if self.expanded.remove(path).is_none() {
            self.expanded.insert(path.to_owned(), list(path)?);
        }
        Ok(())
    }
}

fn list(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for child in fs::read_dir(dir)? {
        let child = child?;
        let kind = child.file_type()?;
        let path = child.path();
        let target = if kind.is_symlink() {
            fs::canonicalize(&path).ok()
        } else {
            None
        };
        entries.push(Entry {
            path,
            directory: kind.is_dir(),
            target,
        });
    }
    entries.sort_unstable_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(entries)
}

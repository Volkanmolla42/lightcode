use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

const IGNORED_DIRS: &[&str] = &[
    "node_modules",
    "target",
    ".next",
    ".turbo",
    ".cache",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    ".idea",
    ".vscode",
];

#[derive(Debug, Default)]
pub struct WatchBatch {
    pub changed_files: HashSet<PathBuf>,
    pub tree_changed: bool,
    pub git_changed: bool,
}

impl WatchBatch {
    pub fn is_empty(&self) -> bool {
        self.changed_files.is_empty() && !self.tree_changed && !self.git_changed
    }
}

pub struct WorkspaceWatcher {
    _watcher: Option<RecommendedWatcher>,
    rx: Option<Receiver<notify::Result<Event>>>,
}

impl WorkspaceWatcher {
    pub fn new() -> Self {
        Self {
            _watcher: None,
            rx: None,
        }
    }

    pub fn watch(&mut self, root: &Path, ctx: egui::Context) {
        self.stop();

        let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
        let mut watcher = match notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
            ctx.request_repaint();
        }) {
            Ok(w) => w,
            Err(_) => return,
        };

        if watcher.watch(root, RecursiveMode::Recursive).is_ok() {
            self._watcher = Some(watcher);
            self.rx = Some(rx);
        }
    }

    pub fn stop(&mut self) {
        self._watcher = None;
        self.rx = None;
    }

    pub fn poll(&mut self) -> WatchBatch {
        let mut batch = WatchBatch::default();
        let Some(rx) = &self.rx else {
            return batch;
        };

        while let Ok(res) = rx.try_recv() {
            let Ok(event) = res else {
                continue;
            };
            if matches!(event.kind, EventKind::Access(_)) {
                continue;
            }
            let is_structural = matches!(
                event.kind,
                EventKind::Create(_)
                    | EventKind::Remove(_)
                    | EventKind::Modify(notify::event::ModifyKind::Name(_))
            );

            for path in event.paths {
                if is_git_meta_change(&path) {
                    batch.git_changed = true;
                    continue;
                }
                if should_ignore_path(&path) {
                    continue;
                }
                batch.changed_files.insert(path);
                batch.git_changed = true;
                if is_structural {
                    batch.tree_changed = true;
                }
            }
        }

        batch
    }
}

pub fn should_ignore_path(path: &Path) -> bool {
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let name = os.to_string_lossy();
            if name == ".git" || IGNORED_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&name)) {
                return true;
            }
        }
    }
    false
}

pub fn is_git_meta_change(path: &Path) -> bool {
    let mut in_git = false;
    let mut after_git: Vec<String> = Vec::new();
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let name = os.to_string_lossy().to_string();
            if in_git {
                after_git.push(name);
            } else if name == ".git" {
                in_git = true;
            }
        }
    }
    if !in_git {
        return false;
    }
    let Some(first) = after_git.first() else {
        return false;
    };
    if after_git.last().is_some_and(|n| n.ends_with(".lock")) {
        return false;
    }
    matches!(
        first.as_str(),
        "HEAD" | "index" | "refs" | "MERGE_HEAD" | "ORIG_HEAD"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_heavy_build_and_vendor_dirs() {
        assert!(should_ignore_path(Path::new("C:/proj/node_modules/react/index.js")));
        assert!(should_ignore_path(Path::new("C:/proj/target/debug/lightcode.exe")));
        assert!(should_ignore_path(Path::new("C:/proj/.next/cache/foo.json")));
        assert!(should_ignore_path(Path::new("C:/proj/.git/objects/ab/1234")));
        assert!(!should_ignore_path(Path::new("C:/proj/src/app.rs")));
    }

    #[test]
    fn detects_meaningful_git_meta_changes() {
        assert!(is_git_meta_change(Path::new("C:/proj/.git/HEAD")));
        assert!(is_git_meta_change(Path::new("C:/proj/.git/index")));
        assert!(is_git_meta_change(Path::new("C:/proj/.git/refs/heads/main")));
        assert!(!is_git_meta_change(Path::new("C:/proj/.git/index.lock")));
        assert!(!is_git_meta_change(Path::new("C:/proj/.git/objects/ab/1234")));
        assert!(!is_git_meta_change(Path::new("C:/proj/src/main.rs")));
    }
}

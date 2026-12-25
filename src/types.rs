use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanel {
    Explorer,
    Search,
    Git,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitChangeKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Conflict,
}

impl GitChangeKind {
    pub fn badge(self) -> &'static str {
        match self {
            GitChangeKind::Modified => "M",
            GitChangeKind::Added => "A",
            GitChangeKind::Deleted => "D",
            GitChangeKind::Renamed => "R",
            GitChangeKind::Untracked => "U",
            GitChangeKind::Conflict => "!",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitFileEntry {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub kind: GitChangeKind,
    pub staged: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GitStatusSnapshot {
    pub is_repo: bool,
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<GitFileEntry>,
    pub unstaged: Vec<GitFileEntry>,
    pub untracked: Vec<GitFileEntry>,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub rel_path: String,
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub rel_path: String,
    pub line_number: usize,
    pub line_text: String,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Add,
    Remove,
    Context,
}

#[derive(Debug, Clone)]
pub enum TabContent {
    File {
        text: String,
        original: String,
        highlight_line: Option<usize>,
    },
    Diff {
        staged: bool,
        lines: Vec<DiffLine>,
    },
    BinaryOrError(String),
}

#[derive(Debug, Clone)]
pub struct OpenTab {
    pub title: String,
    pub path: PathBuf,
    pub rel_path: String,
    pub content: TabContent,
    pub scroll_to_line: Option<usize>,
}

impl OpenTab {
    pub fn is_dirty(&self) -> bool {
        match &self.content {
            TabContent::File { text, original, .. } => text != original,
            _ => false,
        }
    }

    pub fn is_diff(&self) -> bool {
        matches!(self.content, TabContent::Diff { .. })
    }
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub text: String,
    pub is_error: bool,
}

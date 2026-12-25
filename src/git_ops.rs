use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::types::{DiffLine, DiffLineKind, GitChangeKind, GitFileEntry, GitStatusSnapshot};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn git_cmd(repo_root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_root);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn run_git(repo_root: &Path, args: &[&str]) -> Result<String, String> {
    let output = git_cmd(repo_root)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run git: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if !stderr.is_empty() { stderr } else { stdout })
    }
}

pub fn get_status(repo_root: &Path) -> GitStatusSnapshot {
    let Ok(out) = run_git(
        repo_root,
        &["status", "--porcelain=v1", "--branch", "-uall"],
    ) else {
        return GitStatusSnapshot::default();
    };

    let mut snap = GitStatusSnapshot {
        is_repo: true,
        branch: "HEAD".to_string(),
        ..Default::default()
    };

    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let (branch, ahead, behind) = parse_branch_header(rest);
            snap.branch = branch;
            snap.ahead = ahead;
            snap.behind = behind;
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let bytes = line.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let raw_path = line[3..].trim();
        let rel_path = if let Some((_, new_p)) = raw_path.split_once(" -> ") {
            new_p.trim_matches('"').replace('\\', "/")
        } else {
            raw_path.trim_matches('"').replace('\\', "/")
        };
        let abs_path = repo_root.join(&rel_path);

        if x == '?' && y == '?' {
            snap.untracked.push(GitFileEntry {
                rel_path,
                abs_path,
                kind: GitChangeKind::Untracked,
                staged: false,
            });
            continue;
        }

        if x != ' ' {
            snap.staged.push(GitFileEntry {
                rel_path: rel_path.clone(),
                abs_path: abs_path.clone(),
                kind: char_to_kind(x),
                staged: true,
            });
        }
        if y != ' ' {
            snap.unstaged.push(GitFileEntry {
                rel_path,
                abs_path,
                kind: char_to_kind(y),
                staged: false,
            });
        }
    }

    snap
}

fn char_to_kind(c: char) -> GitChangeKind {
    match c {
        'M' => GitChangeKind::Modified,
        'A' => GitChangeKind::Added,
        'D' => GitChangeKind::Deleted,
        'R' | 'C' => GitChangeKind::Renamed,
        'U' => GitChangeKind::Conflict,
        _ => GitChangeKind::Modified,
    }
}

fn parse_branch_header(header: &str) -> (String, usize, usize) {
    let branch_part = header.split("...").next().unwrap_or(header).trim();
    let branch = branch_part
        .split_whitespace()
        .next()
        .unwrap_or("HEAD")
        .to_string();

    let mut ahead = 0;
    let mut behind = 0;
    if let Some(start) = header.find('[') {
        if let Some(end) = header[start..].find(']') {
            let inner = &header[start + 1..start + end];
            for part in inner.split(',') {
                let p = part.trim();
                if let Some(n) = p.strip_prefix("ahead ") {
                    ahead = n.trim().parse().unwrap_or(0);
                } else if let Some(n) = p.strip_prefix("behind ") {
                    behind = n.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    (branch, ahead, behind)
}

pub fn get_diff(repo_root: &Path, rel_path: &str, staged: bool, untracked: bool) -> Vec<DiffLine> {
    if untracked {
        let abs = repo_root.join(rel_path);
        match crate::fs_ops::read_text_file(&abs) {
            Ok(text) => {
                let mut lines = vec![
                    DiffLine {
                        kind: DiffLineKind::Header,
                        text: format!("new file: {rel_path}"),
                    },
                    DiffLine {
                        kind: DiffLineKind::Hunk,
                        text: format!("@@ -0,0 +1,{} @@", text.lines().count()),
                    },
                ];
                for l in text.lines() {
                    lines.push(DiffLine {
                        kind: DiffLineKind::Add,
                        text: format!("+{l}"),
                    });
                }
                return lines;
            }
            Err(err) => {
                return vec![DiffLine {
                    kind: DiffLineKind::Header,
                    text: err,
                }];
            }
        }
    }

    let args = if staged {
        vec!["diff", "--cached", "--no-color", "--", rel_path]
    } else {
        vec!["diff", "--no-color", "--", rel_path]
    };

    match run_git(repo_root, &args) {
        Ok(raw) => parse_diff(&raw),
        Err(err) => vec![DiffLine {
            kind: DiffLineKind::Header,
            text: format!("git diff error: {err}"),
        }],
    }
}

fn parse_diff(raw: &str) -> Vec<DiffLine> {
    if raw.trim().is_empty() {
        return vec![DiffLine {
            kind: DiffLineKind::Header,
            text: "No textual diff available.".to_string(),
        }];
    }

    raw.lines()
        .map(|line| {
            let kind = if line.starts_with("diff ")
                || line.starts_with("index ")
                || line.starts_with("--- ")
                || line.starts_with("+++ ")
                || line.starts_with("new file")
                || line.starts_with("deleted file")
            {
                DiffLineKind::Header
            } else if line.starts_with("@@") {
                DiffLineKind::Hunk
            } else if line.starts_with('+') {
                DiffLineKind::Add
            } else if line.starts_with('-') {
                DiffLineKind::Remove
            } else {
                DiffLineKind::Context
            };
            DiffLine {
                kind,
                text: line.to_string(),
            }
        })
        .collect()
}

pub fn stage_file(repo_root: &Path, rel_path: &str) -> Result<(), String> {
    run_git(repo_root, &["add", "--", rel_path]).map(|_| ())
}

pub fn stage_all(repo_root: &Path) -> Result<(), String> {
    run_git(repo_root, &["add", "-A"]).map(|_| ())
}

pub fn unstage_file(repo_root: &Path, rel_path: &str) -> Result<(), String> {
    run_git(repo_root, &["restore", "--staged", "--", rel_path]).map(|_| ())
}

pub fn unstage_all(repo_root: &Path) -> Result<(), String> {
    run_git(repo_root, &["restore", "--staged", "."]).map(|_| ())
}

pub fn discard_file(repo_root: &Path, rel_path: &str, untracked: bool) -> Result<(), String> {
    if untracked {
        let abs = repo_root.join(rel_path);
        std::fs::remove_file(&abs).map_err(|e| format!("Delete failed: {e}"))
    } else {
        run_git(repo_root, &["checkout", "--", rel_path]).map(|_| ())
    }
}

pub fn commit(repo_root: &Path, message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit message cannot be empty.".to_string());
    }
    run_git(repo_root, &["commit", "-m", msg])
}

pub fn push(repo_root: &Path) -> Result<String, String> {
    run_git(repo_root, &["push"])
}

pub fn pull(repo_root: &Path) -> Result<String, String> {
    run_git(repo_root, &["pull"])
}

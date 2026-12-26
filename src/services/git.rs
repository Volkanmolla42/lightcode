use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::model::{CommitEntry, DiffLine, DiffLineKind, GitChangeKind, GitFileEntry, GitStatusSnapshot};
use crate::services::fs as fs_svc;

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
    let Ok(out) = run_git(repo_root, &["status", "--porcelain=v1", "--branch", "-uall"]) else {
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

        if x == '?' && y == '?' {
            snap.untracked.push(GitFileEntry {
                rel_path,
                kind: GitChangeKind::Untracked,
                staged: false,
            });
            continue;
        }
        if x != ' ' {
            snap.staged.push(GitFileEntry {
                rel_path: rel_path.clone(),
                kind: char_to_kind(x),
                staged: true,
            });
        }
        if y != ' ' {
            snap.unstaged.push(GitFileEntry {
                rel_path,
                kind: char_to_kind(y),
                staged: false,
            });
        }
    }

    snap
}

pub fn get_log(repo_root: &Path, limit: usize) -> Vec<CommitEntry> {
    let limit_arg = format!("-n{limit}");
    let Ok(out) = run_git(
        repo_root,
        &[
            "log",
            &limit_arg,
            "--pretty=format:%H%x1f%h%x1f%s%x1f%an%x1f%ar%x1f%D",
        ],
    ) else {
        return Vec::new();
    };

    out.lines()
        .filter_map(|line| {
            let mut parts = line.split('\x1f');
            let hash = parts.next()?.trim().to_string();
            let short_hash = parts.next()?.trim().to_string();
            let subject = parts.next()?.trim().to_string();
            let author = parts.next()?.trim().to_string();
            let date = parts.next()?.trim().to_string();
            let refs_raw = parts.next().unwrap_or("").trim();
            let refs = if refs_raw.is_empty() {
                Vec::new()
            } else {
                refs_raw
                    .split(',')
                    .map(|r| {
                        let t = r.trim();
                        t.strip_prefix("HEAD -> ").unwrap_or(t).to_string()
                    })
                    .filter(|r| !r.is_empty())
                    .collect()
            };
            Some(CommitEntry {
                hash,
                short_hash,
                subject,
                author,
                date,
                refs,
            })
        })
        .collect()
}

pub fn get_diff(repo_root: &Path, rel_path: &str, staged: bool, untracked: bool) -> Vec<DiffLine> {
    if untracked {
        let abs = repo_root.join(rel_path);
        match fs_svc::read_text_file(&abs) {
            Ok(text) => text
                .lines()
                .map(|l| DiffLine {
                    kind: DiffLineKind::Add,
                    text: format!("+{l}"),
                })
                .collect(),
            Err(err) => vec![DiffLine {
                kind: DiffLineKind::Header,
                text: err,
            }],
        }
    } else {
        let args = if staged {
            vec!["diff", "--cached", "-U99999", "--no-color", "--", rel_path]
        } else {
            vec!["diff", "-U99999", "--no-color", "--", rel_path]
        };

        match run_git(repo_root, &args) {
            Ok(raw) => parse_diff(&raw),
            Err(err) => vec![DiffLine {
                kind: DiffLineKind::Header,
                text: format!("git diff error: {err}"),
            }],
        }
    }
}

pub fn get_commit_diff(repo_root: &Path, hash: &str) -> Vec<DiffLine> {
    match run_git(repo_root, &["show", "--no-color", "--stat", "--patch", hash]) {
        Ok(raw) => parse_diff(&raw),
        Err(err) => vec![DiffLine {
            kind: DiffLineKind::Header,
            text: format!("git show error: {err}"),
        }],
    }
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
        std::fs::remove_file(repo_root.join(rel_path)).map_err(|e| format!("Delete failed: {e}"))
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

pub fn fetch(repo_root: &Path) -> Result<String, String> {
    run_git(repo_root, &["fetch", "--all", "--prune"])
}

pub fn list_branches(repo_root: &Path) -> Vec<String> {
    let Ok(out) = run_git(repo_root, &["branch", "--list", "--format=%(refname:short)"]) else {
        return Vec::new();
    };
    out.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

pub fn checkout_branch(repo_root: &Path, branch: &str) -> Result<String, String> {
    let name = branch.trim();
    if name.is_empty() {
        return Err("Branch name cannot be empty.".to_string());
    }
    run_git(repo_root, &["checkout", name])
}

pub fn create_branch(repo_root: &Path, branch: &str) -> Result<String, String> {
    let name = branch.trim();
    if name.is_empty() {
        return Err("Branch name cannot be empty.".to_string());
    }
    run_git(repo_root, &["checkout", "-b", name])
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
            for part in header[start + 1..start + end].split(',') {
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

#[derive(Debug, Clone)]
pub struct SplitDiffRow {
    pub is_banner: bool,
    pub banner_text: String,
    pub banner_kind: DiffLineKind,
    pub left_num: Option<usize>,
    pub left_text: String,
    pub left_kind: DiffLineKind,
    pub left_hl: Option<(usize, usize)>,
    pub right_num: Option<usize>,
    pub right_text: String,
    pub right_kind: DiffLineKind,
    pub right_hl: Option<(usize, usize)>,
}

pub fn build_split_diff_rows(lines: &[DiffLine], show_banners: bool) -> Vec<SplitDiffRow> {
    let mut rows = Vec::new();
    let mut old_ln = 1usize;
    let mut new_ln = 1usize;
    let mut i = 0usize;

    while i < lines.len() {
        match lines[i].kind {
            DiffLineKind::Header => {
                if show_banners {
                    if let Some(rest) = lines[i].text.strip_prefix("diff --git ") {
                        let display = rest
                            .split_whitespace()
                            .last()
                            .map(|s| s.strip_prefix("b/").unwrap_or(s))
                            .unwrap_or(rest)
                            .to_string();
                        rows.push(SplitDiffRow {
                            is_banner: true,
                            banner_text: display,
                            banner_kind: DiffLineKind::Header,
                            left_num: None,
                            left_text: String::new(),
                            left_kind: DiffLineKind::Context,
                            left_hl: None,
                            right_num: None,
                            right_text: String::new(),
                            right_kind: DiffLineKind::Context,
                            right_hl: None,
                        });
                    }
                }
                i += 1;
            }
            DiffLineKind::Hunk => {
                if let Some((o, n)) = parse_hunk_starts(&lines[i].text) {
                    old_ln = o;
                    new_ln = n;
                }
                if show_banners {
                    rows.push(SplitDiffRow {
                        is_banner: true,
                        banner_text: lines[i].text.clone(),
                        banner_kind: DiffLineKind::Hunk,
                        left_num: None,
                        left_text: String::new(),
                        left_kind: DiffLineKind::Context,
                        left_hl: None,
                        right_num: None,
                        right_text: String::new(),
                        right_kind: DiffLineKind::Context,
                        right_hl: None,
                    });
                }
                i += 1;
            }
            DiffLineKind::Context => {
                let text = lines[i]
                    .text
                    .strip_prefix(' ')
                    .unwrap_or(&lines[i].text)
                    .to_string();
                rows.push(SplitDiffRow {
                    is_banner: false,
                    banner_text: String::new(),
                    banner_kind: DiffLineKind::Context,
                    left_num: Some(old_ln),
                    left_text: text.clone(),
                    left_kind: DiffLineKind::Context,
                    left_hl: None,
                    right_num: Some(new_ln),
                    right_text: text,
                    right_kind: DiffLineKind::Context,
                    right_hl: None,
                });
                old_ln += 1;
                new_ln += 1;
                i += 1;
            }
            DiffLineKind::Remove | DiffLineKind::Add => {
                let mut removes: Vec<(usize, String)> = Vec::new();
                let mut adds: Vec<(usize, String)> = Vec::new();
                while i < lines.len() && lines[i].kind == DiffLineKind::Remove {
                    let text = lines[i]
                        .text
                        .strip_prefix('-')
                        .unwrap_or(&lines[i].text)
                        .to_string();
                    removes.push((old_ln, text));
                    old_ln += 1;
                    i += 1;
                }
                while i < lines.len() && lines[i].kind == DiffLineKind::Add {
                    let text = lines[i]
                        .text
                        .strip_prefix('+')
                        .unwrap_or(&lines[i].text)
                        .to_string();
                    adds.push((new_ln, text));
                    new_ln += 1;
                    i += 1;
                }
                let max_len = removes.len().max(adds.len());
                for k in 0..max_len {
                    let (left_num, left_text, left_kind) = match removes.get(k) {
                        Some((n, t)) => (Some(*n), t.clone(), DiffLineKind::Remove),
                        None => (None, String::new(), DiffLineKind::Context),
                    };
                    let (right_num, right_text, right_kind) = match adds.get(k) {
                        Some((n, t)) => (Some(*n), t.clone(), DiffLineKind::Add),
                        None => (None, String::new(), DiffLineKind::Context),
                    };
                    let (left_hl, right_hl) = if left_num.is_some() && right_num.is_some() {
                        compute_inline_diff_chars(&left_text, &right_text)
                    } else {
                        (None, None)
                    };
                    rows.push(SplitDiffRow {
                        is_banner: false,
                        banner_text: String::new(),
                        banner_kind: DiffLineKind::Context,
                        left_num,
                        left_text,
                        left_kind,
                        left_hl,
                        right_num,
                        right_text,
                        right_kind,
                        right_hl,
                    });
                }
            }
        }
    }

    rows
}

/// Returns `(left_char_range, right_char_range)` for the differing middle span of two lines.
fn compute_inline_diff_chars(old: &str, new: &str) -> (Option<(usize, usize)>, Option<(usize, usize)>) {
    let a: Vec<char> = old.chars().collect();
    let b: Vec<char> = new.chars().collect();
    let mut prefix = 0usize;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix < (a.len() - prefix)
        && suffix < (b.len() - prefix)
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let a_end = a.len() - suffix;
    let b_end = b.len() - suffix;
    let l = if prefix < a_end { Some((prefix, a_end)) } else { None };
    let r = if prefix < b_end { Some((prefix, b_end)) } else { None };
    (l, r)
}

fn parse_hunk_starts(hunk: &str) -> Option<(usize, usize)> {
    // Format: @@ -12,7 +14,9 @@ optional context
    let inner = hunk.strip_prefix("@@")?.split("@@").next()?.trim();
    let mut parts = inner.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let old_start = old_part.split(',').next()?.parse().ok()?;
    let new_start = new_part.split(',').next()?.parse().ok()?;
    Some((old_start, new_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_ahead_behind() {
        assert_eq!(
            parse_branch_header("main...origin/main [ahead 2, behind 1]"),
            ("main".to_string(), 2, 1)
        );
        assert_eq!(parse_branch_header("dev"), ("dev".to_string(), 0, 0));
    }

    #[test]
    fn parses_diff_line_kinds() {
        let lines = parse_diff("diff --git a/a b/a\n@@ -1,1 +1,2 @@\n-old\n+new\n ctx");
        assert_eq!(lines[0].kind, DiffLineKind::Header);
        assert_eq!(lines[1].kind, DiffLineKind::Hunk);
        assert_eq!(lines[2].kind, DiffLineKind::Remove);
        assert_eq!(lines[3].kind, DiffLineKind::Add);
        assert_eq!(lines[4].kind, DiffLineKind::Context);
    }

    #[test]
    fn builds_side_by_side_diff_rows() {
        let lines = parse_diff("@@ -10,2 +20,3 @@\n-old1\n+new1\n+new2\n same");
        let rows = build_split_diff_rows(&lines, true);
        assert_eq!(rows.len(), 4);
        assert!(rows[0].is_banner);
        assert_eq!(rows[1].left_num, Some(10));
        assert_eq!(rows[1].left_text, "old1");
        assert_eq!(rows[1].right_num, Some(20));
        assert_eq!(rows[1].right_text, "new1");
        assert_eq!(rows[1].left_hl, Some((0, 3)));
        assert_eq!(rows[1].right_hl, Some((0, 3)));
        assert_eq!(rows[2].left_num, None);
        assert_eq!(rows[2].right_num, Some(21));
        assert_eq!(rows[2].right_text, "new2");
        assert_eq!(rows[3].left_num, Some(11));
        assert_eq!(rows[3].right_num, Some(22));
    }
}
